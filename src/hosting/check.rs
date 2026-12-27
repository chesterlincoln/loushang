//! A single, cancellation-safe receipt slot per open workspace.
use super::*;
use std::sync::Arc;
use tokio::sync::oneshot;

/// Opaque stop capability for a single local verification. Keep inside the trusted host.
#[derive(Clone)]
pub struct Check(Arc<Cancellation>);

impl Check {
    /// Request a stop without cancelling the parent. Use finish_check to confirm.
    pub fn cancel(&self) {
        self.0.cancel()
    }
}

pub(super) struct Pending {
    pub handle: Check,
    debt: Cancellation,
    unclaimed: Option<WorkspaceRoots>,
    lost: bool,
    result: oneshot::Receiver<Result<CheckReceipt, Error>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.handle.cancel();
        if let Some(owner) = self.unclaimed.take() {
            owner.lost();
        }
    }
}

struct Publication(Option<WorkspaceRoots>);

impl Drop for Publication {
    fn drop(&mut self) {
        if let Some(binding) = &self.0 {
            binding.lost();
        }
    }
}

impl Pending {
    pub fn start(
        plan: Plan,
        command: Command,
        inputs: BTreeMap<String, String>,
        parent: &Cancellation,
        roots: Option<&WorkspaceRoots>,
    ) -> Result<Self, Error> {
        let cancel = Arc::new(parent.child_token());
        let (tx, result) = oneshot::channel();
        let debt = Cancellation::new();
        let mut pending = Self {
            lost: false,
            unclaimed: None,
            handle: Check(cancel.clone()),
            debt: debt.clone(),
            result,
        };

        let owner = roots.cloned();
        let token = cancel.clone();
        let start = || {
            #[cfg(test)]
            let hook = trials::take();
            std::thread::Builder::new()
                .name("ls-check".into())
                .spawn(move || {
                    let mut guard = Publication(owner);
                    #[cfg(test)]
                    trials::install(hook);
                    let Some(result) =
                        isolation::run(plan, command, inputs, &cancel, &debt, guard.0.as_ref())
                    else {
                        return;
                    };
                    if matches!(&result, Ok(r) if !matches!(r.status(), Err(Error::Unknown))) {
                        guard.0.take();
                    }
                    // Fence before sending, including on unwind with no waiter.
                    drop(guard);
                    let _ = tx.send(result);
                })
                .map_err(|_| Error::Io)?;
            Ok(())
        };
        if let Some(binding) = roots {
            binding.admit(Some((&token, &pending.debt)), start)?;
            pending.unclaimed = Some(binding.clone());
        } else {
            start()?;
        }
        Ok(pending)
    }
}

pub(super) async fn collect(
    slot: &mut Option<Pending>,
    check: &Check,
) -> Result<CheckReceipt, Error> {
    let item = slot
        .as_mut()
        .filter(|item| Arc::ptr_eq(&item.handle.0, &check.0))
        .ok_or(Error::Conflict)?;
    if item.lost {
        return Err(Error::Unknown);
    }
    let mut result = tokio::select! {biased;
        r=&mut item.result=>match r {
            Ok(r)=>r,
            // Losing the owner is not a cleanup receipt. Fence subsequent calls.
            Err(_)=>{
                item.lost=true;
                item.debt.cancel();
                if let Some(owner) = &item.unclaimed { owner.lost(); }
                return Err(Error::Unknown)
            }
        },
        _=item.debt.cancelled()=>{
            if let Some(owner) = &item.unclaimed { owner.lost(); }
            return Err(Error::Unknown)
        },
    };
    let unknown = item.debt.is_cancelled();
    if !unknown
        && !matches!(result, Err(Error::Unknown))
        && let Some(owner) = item.unclaimed.take()
    {
        owner.retire(&item.handle.0);
    }
    *slot = None;
    if unknown && let Ok(receipt) = &mut result {
        receipt.late();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lost_owner_does_not_release_the_slot() {
        let check = Check(Arc::new(Cancellation::new()));
        let (tx, result) = oneshot::channel();
        let mut slot = Some(Pending {
            handle: check.clone(),
            debt: Cancellation::new(),
            lost: false,
            unclaimed: None,
            result,
        });
        drop(tx);
        for _ in 0..2 {
            assert!(matches!(
                collect(&mut slot, &check).await,
                Err(Error::Unknown)
            ));
            assert!(slot.is_some());
        }
    }

    #[tokio::test]
    async fn late_success_after_cleanup_debt_cannot_upgrade_unknown() {
        let check = Check(Arc::new(Cancellation::new()));
        let debt = Cancellation::new();
        let (tx, result) = oneshot::channel();
        let mut slot = Some(Pending {
            handle: check.clone(),
            debt: debt.clone(),
            lost: false,
            unclaimed: None,
            result,
        });
        debt.cancel();
        for _ in 0..2 {
            assert!(matches!(
                collect(&mut slot, &check).await,
                Err(Error::Unknown)
            ));
            assert!(slot.is_some());
        }
        tx.send(Ok(CheckReceipt::new(
            plan(),
            command(),
            receipt::Observation::normal_exit(0),
            Cleanup::OnTime,
        )))
        .unwrap();
        let receipt = collect(&mut slot, &check).await.unwrap();
        assert_eq!(receipt.outcome(), CheckOutcome::Unknown);
        assert_eq!(receipt.cleanup(), Cleanup::Late);
        assert!(slot.is_none());
    }

    pub(super) fn binding() -> (tempfile::TempDir, WorkspaceRoots) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir(&project).unwrap();
        let roots = WorkspaceRoots::initialize(&project, dir.path().join("state"), &[]).unwrap();
        (dir, roots)
    }

    fn plan() -> Plan {
        Plan {
            operation: Operation::Check,
            fingerprint: String::new(),
            version: String::new(),
            preview: String::new(),
        }
    }

    fn command() -> Command {
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(3),
        }
    }

    #[tokio::test]
    async fn unclaimed_unknown_already_outweighs_busy() {
        let (_dir, roots) = binding();
        let mut command = command();
        command.argv = ["/usr/bin/sh", "-c", "kill -TERM $$"]
            .map(String::from)
            .into();
        let pending = Pending::start(
            plan(),
            command,
            BTreeMap::new(),
            &Cancellation::new(),
            Some(&roots),
        )
        .unwrap();
        let check = pending.handle.clone();
        tokio::time::timeout(Duration::from_secs(5), async {
            while pending.result.is_empty() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        let (before, owner) = roots.try_release().expect_err("lost binding");
        let mut slot = Some(pending);
        assert_eq!(
            collect(&mut slot, &check).await.unwrap().outcome(),
            CheckOutcome::Signalled(15)
        );
        assert!(slot.is_none());
        assert_eq!(
            owner.try_release().expect_err("lost binding").0,
            Error::Unknown
        );
        assert_eq!(before, Error::Unknown);
    }

    #[tokio::test]
    async fn unclaimed_deadline_outweighs_busy_after_revoke() {
        use std::sync::mpsc;
        let (_dir, roots) = binding();
        let command = Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(3),
        };
        let (hold, release) = mpsc::channel::<()>();
        let (arrive, at_cleanup) = mpsc::channel();
        trials::install(Some(Box::new(move |event| {
            if let trials::Event::Remove(_) = event {
                arrive.send(()).unwrap();
                let _ = release.recv_timeout(Duration::from_secs(8));
            }
            false
        })));
        let pending = Pending::start(
            plan(),
            command,
            BTreeMap::new(),
            &Cancellation::new(),
            Some(&roots),
        )
        .unwrap();
        let check = pending.handle.clone();
        at_cleanup.recv_timeout(Duration::from_secs(5)).unwrap();
        roots.revoke();
        tokio::time::timeout(Duration::from_secs(5), pending.debt.cancelled())
            .await
            .unwrap();
        let (before, owner) = roots.try_release().err().unwrap();
        let mut slot = Some(pending);
        assert!(matches!(
            collect(&mut slot, &check).await,
            Err(Error::Unknown)
        ));
        drop(hold);
        assert_eq!(before, Error::Unknown);
        assert_eq!(owner.try_release().err().unwrap().0, Error::Unknown);
    }
}

#[cfg(test)]
mod publication;
