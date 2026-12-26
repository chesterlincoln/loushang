//! One absolute deadline from the first stop/exit decision through final removal.
use super::*;
use std::{sync::mpsc, thread};

pub(super) struct Cleanup<'a> {
    pub debt: &'a Cancellation,
    until: Option<Instant>,
    release: Option<mpsc::Sender<()>>,
}
impl<'a> Cleanup<'a> {
    pub fn new(debt: &'a Cancellation) -> Self {
        Self {
            debt,
            until: None,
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
        let timer = thread::Builder::new()
            .name("ls-check-time".into())
            .spawn(move || {
                if matches!(
                    rx.recv_timeout(until.saturating_duration_since(Instant::now())),
                    Err(mpsc::RecvTimeoutError::Timeout)
                ) {
                    debt.cancel();
                }
            });
        if timer.is_err() {
            self.debt.cancel()
        }
        self.release = Some(tx);
    }

    pub fn remove(
        mut self,
        mut copy: tempfile::TempDir,
        result: Result<Effect, Error>,
        mut remove: impl FnMut(&Path) -> std::io::Result<()>,
    ) -> Result<Effect, Error> {
        self.begin(Instant::now()); // failures before a child was created
        loop {
            #[cfg(test)]
            trials::checkpoint(trials::Event::Remove(copy.path().to_owned()));
            let _ = remove(copy.path());
            // NotFound can refer to an entry in the subtree. Only the root
            // disappearing proves that this resource was released.
            if matches!(fs::symlink_metadata(copy.path()),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
            {
                break;
            }
            self.debt.cancel();
            thread::sleep(Duration::from_millis(100));
        }
        copy.disable_cleanup(true);
        // Never rely on the timer thread having been scheduled in time.
        if self.until.is_none_or(|until| Instant::now() >= until)
            || self.release.take().is_none_or(|tx| tx.send(()).is_err())
        {
            self.debt.cancel();
        }
        if self.debt.is_cancelled() {
            Err(Error::Unknown)
        } else {
            result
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
    let result = clock.remove(copy, Err(Error::Cancelled), |p| {
        thread::sleep(Duration::from_millis(100));
        fs::remove_dir_all(p)
    });
    assert_eq!(result, Err(Error::Unknown));
    assert!(!path.exists());
    assert!(debt.is_cancelled());
}
