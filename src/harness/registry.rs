//! In-process names and open slots shared by one bounded agent tree.
//!
//! Only the trusted controller owns reservations and registrations. It limits
//! input sizes, checks authorization and orchestrates actual startup/shutdown.
//! A lookup is a snapshot, never a grant to send a message or run a task.
use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidName,
    Stale,
    Depth,
    Conflict,
    Capacity,
    Missing,
    Ambiguous,
    ChildrenRemain,
}

/// Identifies one registration. Reusing its path never revives this reference.
#[derive(Debug, Clone)]
pub struct AgentRef(Arc<str>);

impl PartialEq for AgentRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for AgentRef {}

impl AgentRef {
    pub fn path(&self) -> &str {
        &self.0
    }

    fn below(&self, parent: &Self) -> bool {
        self.path()
            .strip_prefix(parent.path())
            .is_some_and(|suffix| suffix.starts_with('/'))
    }
}

fn validate(name: &str) -> Result<(), Error> {
    if !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
    {
        Ok(())
    } else {
        Err(Error::InvalidName)
    }
}

struct Entry {
    id: AgentRef,
    open: bool,
}

// Small trees. All reads and writes share one lock, including reservation drop.
#[derive(Clone)]
struct Tree(Arc<Mutex<Vec<Entry>>>);

impl Tree {
    fn entries(&self) -> MutexGuard<'_, Vec<Entry>> {
        // Each transition is a single push, flag write or removal. No user
        // callbacks or user destructors run under this lock. A panic cannot
        // leave a partially updated secondary index or counter.
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn checked(&self, id: &AgentRef) -> Result<MutexGuard<'_, Vec<Entry>>, Error> {
        let entries = self.entries();
        if entries.iter().any(|e| e.open && e.id == *id) {
            Ok(entries)
        } else {
            Err(Error::Stale)
        }
    }
}

/// One registry per root run. Retain it until all children have closed.
pub struct Registry {
    tree: Tree,
    root: AgentRef,
    capacity: usize,
    depth: usize,
}

impl Registry {
    /// Capacity includes the root and pending reservations. Root depth is zero.
    pub fn new(capacity: usize, depth: usize) -> Result<Self, Error> {
        if capacity == 0 {
            return Err(Error::Capacity);
        }
        let root = AgentRef(Arc::from("/root"));
        let entries = vec![Entry {
            id: root.clone(),
            open: true,
        }];
        Ok(Self {
            tree: Tree(Arc::new(Mutex::new(entries))),
            root,
            capacity,
            depth,
        })
    }

    pub fn root(&self) -> AgentRef {
        self.root.clone()
    }

    /// Atomically reserve one name and slot under a still-open parent.
    pub fn reserve(&self, parent: &AgentRef, name: &str) -> Result<Reservation, Error> {
        let mut entries = self.tree.checked(parent)?;
        validate(name)?;
        // The number of separators in the parent's path is the child's depth.
        if parent.path().matches('/').count() > self.depth {
            return Err(Error::Depth);
        }
        let path = format!("{}/{name}", parent.path());
        if entries.iter().any(|e| e.id.path() == path) {
            return Err(Error::Conflict);
        }
        if entries.len() >= self.capacity {
            return Err(Error::Capacity);
        }
        let id = AgentRef(Arc::from(path));
        entries.push(Entry {
            id: id.clone(),
            open: false,
        });
        Ok(Reservation {
            tree: self.tree.clone(),
            id,
        })
    }

    /// Published descendants in path order, excluding the parent itself.
    pub fn descendants(&self, parent: &AgentRef) -> Result<Vec<AgentRef>, Error> {
        let mut items: Vec<_> = self
            .tree
            .checked(parent)?
            .iter()
            .filter(|e| e.open && e.id.below(parent))
            .map(|e| e.id.clone())
            .collect();
        items.sort_unstable_by(|a, b| a.path().cmp(b.path()));
        Ok(items)
    }

    /// Absolute paths are exact. For short names, a direct child takes
    /// precedence over a unique deeper match in the caller's own subtree.
    pub fn resolve(&self, caller: &AgentRef, target: &str) -> Result<AgentRef, Error> {
        let entries = self.tree.checked(caller)?;
        let mut open = entries.iter().filter(|e| e.open).map(|e| &e.id);
        if target.starts_with('/') {
            return open
                .find(|id| id.path() == target)
                .cloned()
                .ok_or(Error::Missing);
        }
        validate(target)?;
        let direct = format!("{}/{target}", caller.path());
        if let Some(id) = open.clone().find(|id| id.path() == direct) {
            return Ok(id.clone());
        }
        let mut candidates =
            open.filter(|id| id.below(caller) && id.path().rsplit('/').next() == Some(target));
        let first = candidates.next().ok_or(Error::Missing)?;
        if candidates.next().is_some() {
            return Err(Error::Ambiguous);
        }
        Ok(first.clone())
    }
}

/// Dropping an unpublished reservation restores its name and capacity.
#[must_use = "keep the reservation until publication or rollback"]
pub struct Reservation {
    tree: Tree,
    id: AgentRef,
}

impl Reservation {
    /// Publish only after the controller has arranged ownership and cleanup.
    pub fn commit(self) -> Registration {
        // A pending entry cannot be removed by any other owner.
        let mut entries = self.tree.entries();
        let entry = entries
            .iter_mut()
            .find(|e| e.id == self.id)
            .expect("a live reservation owns its pending entry");
        entry.open = true;
        Registration {
            tree: self.tree.clone(),
            id: self.id.clone(),
        }
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let mut entries = self.tree.entries();
        if let Some(index) = entries.iter().position(|e| !e.open && e.id == self.id) {
            entries.swap_remove(index);
        }
    }
}

/// Unique close responsibility. Dropping this handle leaves the slot occupied.
#[must_use = "retain until the task has stopped and cleanup is confirmed"]
pub struct Registration {
    tree: Tree,
    id: AgentRef,
}

impl Registration {
    pub fn agent(&self) -> AgentRef {
        self.id.clone()
    }

    /// Confirm physical cleanup. Pending and open children block closure.
    /// Returns false for a repeat confirmation, even after name reuse.
    pub fn confirm_closed(&mut self) -> Result<bool, Error> {
        let mut entries = self.tree.entries();
        let Some(index) = entries.iter().position(|e| e.id == self.id) else {
            return Ok(false);
        };
        if entries.iter().any(|e| e.id.below(&self.id)) {
            return Err(Error::ChildrenRemain);
        }
        entries.swap_remove(index);
        Ok(true)
    }
}
