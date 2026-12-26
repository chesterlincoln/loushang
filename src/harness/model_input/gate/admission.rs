use super::Refusal;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use tokio::sync::{OwnedRwLockReadGuard, RwLock};

/// A local reference, not a credential or a persisted format.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Mount {
    pub graph: [u8; 32],
    pub runtime: [u8; 32],
    pub generation: u64,
}

/// A turn-boundary profile can differ from the one used to build the mount.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Assembly {
    pub profile: [u8; 32],
    pub mount_profile: [u8; 32],
    pub mount: Mount,
}

/// Supported invocations of the main task. Provider retries keep the purpose.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Main,
    ToolContinuation,
}

/// Read the current assembly and committed registration independently.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Evidence {
    pub purpose: Purpose,
    pub assembly: Assembly,
    pub registration: Mount,
}

/// Identity retained by the original trusted authority. A replacement pair
/// (even for identical configuration) cannot supply a lease to this source.
pub struct Source {
    readers: Arc<RwLock<()>>,
    assembly: Assembly,
}

/// Supervisor capability. Keep this separate from the original authority.
/// Closing a generation drains admitted runs without cancelling them.
pub struct Permission {
    closed: AtomicBool,
    readers: Arc<RwLock<()>>,
}

/// One run already admitted by the supervisor. Consume promptly or drop.
pub struct Lease(OwnedRwLockReadGuard<()>);

impl Source {
    /// Create a fresh local domain after checking the original session and
    /// policy. Never let a request supply either side of this pair.
    pub fn pair(assembly: Assembly) -> (Self, Permission) {
        let readers: Arc<RwLock<()>> = Arc::default();
        (
            Self {
                readers: readers.clone(),
                assembly,
            },
            Permission {
                readers,
                closed: AtomicBool::new(false),
            },
        )
    }

    pub(super) fn verify_lease(&self, lease: &Lease) -> Result<(), Refusal> {
        if !Arc::ptr_eq(&self.readers, OwnedRwLockReadGuard::rwlock(&lease.0)) {
            return Err(Refusal::Policy);
        }
        Ok(())
    }

    pub(super) fn verify_facts(&self, round: u16, facts: &Evidence) -> Result<(), Refusal> {
        let purpose = match round {
            0 => return Err(Refusal::Policy),
            1 => Purpose::Main,
            _ => Purpose::ToolContinuation,
        };
        if facts.purpose != purpose
            || facts.assembly != self.assembly
            || facts.registration != self.assembly.mount
        {
            return Err(Refusal::Policy);
        }
        Ok(())
    }
}

/// Unique nonzero sampling identity allocated by the trusted authority.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Site([u8; 32]);
impl Site {
    pub fn new(id: [u8; 32]) -> Result<Self, Refusal> {
        if id == [0; 32] {
            return Err(Refusal::Policy);
        }
        Ok(Self(id))
    }
    pub fn id(self) -> [u8; 32] {
        self.0
    }
}

impl Permission {
    /// Start holding the generation before selecting the session and bindings.
    pub fn lease(&self) -> Option<Lease> {
        let guard = self.readers.clone().try_read_owned().ok()?;
        if self.closed.load(Ordering::Acquire) {
            return None;
        }
        Some(Lease(guard))
    }

    /// On first poll, permanently refuse new admissions. Even if this wait is
    /// cancelled it is safe to wait again. Never await while holding a lease.
    pub async fn revoke(&self) {
        self.closed.store(true, Ordering::Release);
        drop(self.readers.write().await);
    }
}
