//! One reporting deadline. Managed copies still present then return to their owner.
use super::*;
use std::{sync::mpsc, thread};

/// Only retry the originally pinned directory. No destructor may delete a replacement.
pub(in crate::hosting) struct Remnant {
    path: std::path::PathBuf,
    pin: Option<fs::File>,
}
impl Remnant {
    fn original(&self) -> bool {
        use std::os::unix::fs::MetadataExt;
        let Some(pin) = self.pin.as_ref() else {
            return false;
        };
        let (Ok(held), Ok(now)) = (pin.metadata(), fs::symlink_metadata(&self.path)) else {
            return false;
        };
        now.is_dir() && (held.dev(), held.ino()) == (now.dev(), now.ino())
    }
    pub(in crate::hosting) fn remove(&self) -> bool {
        if !self.original() {
            return false;
        }
        let _ = fs::remove_dir_all(&self.path);
        gone(&self.path)
    }
}
fn gone(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
}
pub(super) struct Cleanup<'a> {
    pub(super) pin: Option<fs::File>,
    pub debt: &'a Cancellation,
    pub roots: Option<&'a WorkspaceRoots>,
    pub(super) reaping: Option<process::Tree>,
    until: Option<Instant>,
    release: Option<(mpsc::Sender<()>, thread::JoinHandle<()>)>,
}
impl<'a> Cleanup<'a> {
    pub fn new(debt: &'a Cancellation) -> Self {
        Self {
            debt,
            pin: None,
            reaping: None,
            until: None,
            roots: None,
            release: None,
        }
    }

    pub fn begin(&mut self, first: Instant) {
        if self.until.is_some() {
            return;
        }
        let until = first + SETTLE;
        self.until = Some(until);
        // Only the owner touches resources. This bounded timer can wake an
        // existing waiter even when the OS is blocking that owner in cleanup.
        let (tx, rx) = mpsc::channel();
        let debt = self.debt.clone();
        let roots = self.roots.cloned();
        let timer = thread::Builder::new()
            .name("ls-check-time".into())
            .spawn(move || {
                if matches!(
                    rx.recv_timeout(until.saturating_duration_since(Instant::now())),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    debt.cancel();
                    if let Some(owner) = roots {
                        owner.lost();
                    }
                }
            });
        match timer {
            Ok(worker) => self.release = Some((tx, worker)),
            Err(_) => {
                self.debt.cancel();
                if let Some(owner) = self.roots {
                    owner.lost();
                }
            }
        }
    }

    // No data, no child and no pinned handle. A successful nonrecursive rmdir
    // is sufficient only under the trusted no-replacement condition.
    pub fn unpinned(&mut self, copy: tempfile::TempDir) -> Result<Observation, Error> {
        self.begin(Instant::now());
        let path = copy.keep();
        #[cfg(test)]
        let skip = trials::checkpoint(trials::Event::Remove(path.clone()));
        #[cfg(not(test))]
        let skip = false;
        if !skip && fs::remove_dir(&path).is_ok() && gone(&path) {
            return Ok(setup(Setup::Snapshot));
        }
        self.debt.cancel();
        if let Some(owner) = self.roots {
            owner.defer(Remnant { path, pin: None });
        }
        Err(Error::Unknown)
    }

    pub fn remove(
        &mut self,
        mut copy: tempfile::TempDir,
        mut remove: impl FnMut(&Path) -> std::io::Result<()>,
    ) -> Result<(), Error> {
        self.begin(Instant::now()); // failures before a child was created
        copy.disable_cleanup(true);
        let remnant = Remnant {
            path: copy.path().to_owned(),
            pin: self.pin.take(),
        };
        loop {
            if let Some(owner) = self.roots
                && !remnant.original()
            {
                self.debt.cancel();
                owner.defer(remnant);
                return Err(Error::Unknown);
            }
            #[cfg(test)]
            let skip = trials::checkpoint(trials::Event::Remove(copy.path().to_owned()));
            #[cfg(not(test))]
            let skip = false;
            if !skip {
                let _ = remove(copy.path());
            }
            if gone(copy.path()) {
                break;
            }
            self.debt.cancel();
            if let Some(owner) = self.roots {
                owner.lost();
                if self.until.is_none_or(|until| Instant::now() >= until) {
                    owner.defer(remnant);
                    return Err(Error::Unknown);
                }
            }
            // A delayed tree and a persistent directory failure can
            // coexist. Keep collecting waits during standalone retries.
            if let Some(tree) = &mut self.reaping {
                tree.progress();
            }
            // Standalone checks keep the HOST01 retry policy.
            thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    // Synchronize the timer before publication so no later wakeup can
    // invalidate an observation already visible to the consumer.
    pub(super) fn seal(mut self) -> super::super::Cleanup {
        if let Some((release, timer)) = self.release.take() {
            let stopped = release.send(()).is_ok();
            if timer.join().is_err() || !stopped {
                self.debt.cancel();
            }
        }
        if self.until.is_some_and(|until| Instant::now() >= until) {
            self.debt.cancel();
        }
        if self.debt.is_cancelled() {
            super::super::Cleanup::Late
        } else {
            super::super::Cleanup::OnTime
        }
    }
}

#[cfg(test)]
#[test]
fn removal_does_not_restart_the_clock_or_depend_on_timer_scheduling() {
    let debt = Cancellation::new();
    let mut clock = Cleanup::new(&debt);
    let copy = tempfile::tempdir().unwrap();
    let path = copy.path().to_owned();
    // Simulate almost the entire settlement budget spent on drains.
    clock.begin(Instant::now() - Duration::from_millis(1950));
    let result = clock.remove(copy, |p| {
        thread::sleep(Duration::from_millis(100));
        fs::remove_dir_all(p)
    });
    assert_eq!(result, Ok(()));
    assert_eq!(clock.seal(), super::super::Cleanup::Late);
    assert!(!path.exists());
    assert!(debt.is_cancelled());
}
#[test]
fn permanent_cleanup_fault_returns_the_owner_at_deadline() {
    let d = tempfile::tempdir().unwrap();
    let project = d.path().join("project");
    fs::create_dir(&project).unwrap();
    let r = WorkspaceRoots::initialize(project, d.path().join("sessions"), &[]).unwrap();
    let debt = Cancellation::new();
    let mut cleanup = Cleanup::new(&debt);
    cleanup.roots = Some(&r);
    cleanup.begin(Instant::now() - Duration::from_millis(1950));
    let copy = tempfile::tempdir_in(d.path()).unwrap();
    let path = copy.path().to_owned();
    cleanup.pin = Some(fs::File::open(&path).unwrap());
    let mut tries = 0;
    let result = cleanup.remove(copy, |_| {
        tries += 1;
        assert!(
            tries < 4,
            "worker continues despite expired cleanup deadline"
        );
        Err(std::io::ErrorKind::PermissionDenied.into())
    });
    assert_eq!(result, Err(Error::Unknown));
    assert!(path.is_dir());
    assert!(debt.is_cancelled());
    assert_eq!(r.try_release().err().unwrap().0, Error::Unknown);
}
#[cfg(test)]
#[test]
fn cleanup_does_not_remove_a_replacement() {
    let parent = tempfile::tempdir().unwrap();
    let path = parent.path().join("original");
    fs::create_dir(&path).unwrap();
    let remnant = Remnant {
        path: path.clone(),
        pin: Some(fs::File::open(&path).unwrap()),
    };
    fs::rename(&path, parent.path().join("moved")).unwrap();
    fs::create_dir(&path).unwrap();
    fs::write(path.join("other"), "untouched").unwrap();
    assert!(!remnant.remove());
    assert_eq!(fs::read_to_string(path.join("other")).unwrap(), "untouched");
}
