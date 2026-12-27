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
    result: oneshot::Receiver<Result<Effect, Error>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.handle.cancel();
        if let Some(owner) = self.unclaimed.take() {
            owner.lost();
        }
    }
}

impl Pending {
    pub fn start(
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
                    #[cfg(test)]
                    trials::install(hook);
                    let result = isolation::run(&command, inputs, &cancel, &debt, owner.as_ref());
                    // Publish uncertainty to the coordinator before the reader can
                    // observe the result. The reader might never poll its slot.
                    if result == Err(Error::Unknown)
                        && let Some(binding) = &owner
                    {
                        binding.lost();
                    }
                    drop(owner);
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

pub(super) async fn collect(slot: &mut Option<Pending>, check: &Check) -> Result<Effect, Error> {
    let item = slot
        .as_mut()
        .filter(|item| Arc::ptr_eq(&item.handle.0, &check.0))
        .ok_or(Error::Conflict)?;
    if item.lost {
        return Err(Error::Unknown);
    }
    let result = tokio::select! {biased;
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
    if unknown { Err(Error::Unknown) } else { result }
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
            assert_eq!(collect(&mut slot, &check).await, Err(Error::Unknown));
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
            assert_eq!(collect(&mut slot, &check).await, Err(Error::Unknown));
            assert!(slot.is_some());
        }
        tx.send(Ok(Effect::Checked {
            status: Status::Passed,
            stdout: String::new(),
            stderr: String::new(),
            stdout_truncated: false,
            stderr_truncated: false,
        }))
        .unwrap();
        assert_eq!(collect(&mut slot, &check).await, Err(Error::Unknown));
        assert!(slot.is_none());
    }

    fn binding() -> (tempfile::TempDir, WorkspaceRoots) {
        let dir = tempfile::tempdir().unwrap();
        let project = dir.path().join("project");
        std::fs::create_dir(&project).unwrap();
        let roots = WorkspaceRoots::initialize(&project, dir.path().join("state"), &[]).unwrap();
        (dir, roots)
    }

    #[tokio::test]
    async fn unclaimed_unknown_already_outweighs_busy() {
        let (_dir, roots) = binding();
        // Same shell as the launcher. Exit 127 cannot certify which image ran.
        let command = Command {
            argv: ["/usr/bin/sh", "-c", "exit 127"].map(String::from).into(),
            timeout: Duration::from_secs(3),
        };
        let pending =
            Pending::start(command, BTreeMap::new(), &Cancellation::new(), Some(&roots)).unwrap();
        let check = pending.handle.clone();
        tokio::time::timeout(Duration::from_secs(5), async {
            while pending.result.is_empty() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
        let (before, owner) = roots.try_release().err().unwrap();
        let mut slot = Some(pending);
        assert_eq!(collect(&mut slot, &check).await, Err(Error::Unknown));
        assert!(slot.is_none());
        assert_eq!(owner.try_release().err().unwrap().0, Error::Unknown);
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
        let pending =
            Pending::start(command, BTreeMap::new(), &Cancellation::new(), Some(&roots)).unwrap();
        let check = pending.handle.clone();
        at_cleanup.recv_timeout(Duration::from_secs(5)).unwrap();
        roots.revoke();
        tokio::time::timeout(Duration::from_secs(5), pending.debt.cancelled())
            .await
            .unwrap();
        let (before, owner) = roots.try_release().err().unwrap();
        drop(hold);
        let mut slot = Some(pending);
        assert_eq!(collect(&mut slot, &check).await, Err(Error::Unknown));
        assert_eq!(before, Error::Unknown);
        assert_eq!(owner.try_release().err().unwrap().0, Error::Unknown);
    }
}
