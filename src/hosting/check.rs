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
    lost: bool,
    result: oneshot::Receiver<Result<Effect, Error>>,
}

impl Drop for Pending {
    fn drop(&mut self) {
        self.handle.cancel()
    }
}

impl Pending {
    pub fn start(
        command: Command,
        inputs: BTreeMap<String, String>,
        parent: &Cancellation,
    ) -> Result<Self, Error> {
        let cancel = Arc::new(parent.child_token());
        let (tx, result) = oneshot::channel();
        let debt = Cancellation::new();
        let pending = Self {
            lost: false,
            handle: Check(cancel.clone()),
            debt: debt.clone(),
            result,
        };
        #[cfg(test)]
        let hook = trials::take();
        std::thread::Builder::new()
            .name("ls-check".into())
            .spawn(move || {
                #[cfg(test)]
                trials::install(hook);
                let result = isolation::run(&command, inputs, &cancel, &debt);
                let _ = tx.send(result);
            })
            .map_err(|_| Error::Io)?;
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
            Err(_)=>{item.lost=true;item.debt.cancel();return Err(Error::Unknown)}
        },
        _=item.debt.cancelled()=>return Err(Error::Unknown),
    };
    let unknown = item.debt.is_cancelled();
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
}
