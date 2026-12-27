//! 两个固定的只读动作。只有原设备能确认退出与回收。
use loushang::agent::Failure;
use tokio::sync::{Notify, watch};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    East,
    West,
}
pub(crate) const ZONES: [Zone; 2] = [Zone::East, Zone::West];
impl Zone {
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::East => "east",
            Self::West => "west",
        }
    }
    fn reading(self) -> u8 {
        match self {
            Self::East => 3,
            Self::West => 4,
        }
    }
    pub(crate) fn text(self, state: State) -> String {
        let label = match self {
            Self::East => "东库",
            Self::West => "西库",
        };
        match state {
            State::Read(n) => format!("{label}{n}件"),
            State::Stopped => format!("{label}已停止"),
            _ => format!("{label}已受理"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Idle,
    Running,
    Stopping,
    Read(u8),
    Stopped,
}
impl State {
    pub(crate) fn terminal(self) -> bool {
        matches!(self, Self::Read(_) | Self::Stopped)
    }
}

pub struct Device {
    pub(crate) states: watch::Sender<[State; 2]>,
    pub preparing: Notify,
    pub permit: Notify,
    pub entered: Notify,
    pub handoff: Notify,
    pub waiting: Notify,
    pub closing: Notify,
}

impl Device {
    pub(crate) fn new() -> Self {
        Self {
            states: watch::Sender::new([State::Idle; 2]),
            preparing: Notify::new(),
            permit: Notify::new(),
            entered: Notify::new(),
            handoff: Notify::new(),
            waiting: Notify::new(),
            closing: Notify::new(),
        }
    }
    pub fn snapshot(&self) -> [State; 2] {
        *self.states.borrow()
    }

    fn update(
        &self,
        zone: Zone,
        change: impl FnOnce(State) -> Result<State, Failure>,
    ) -> Result<State, Failure> {
        let mut result = Err(Failure::Policy);
        self.states.send_if_modified(|states| {
            let slot = &mut states[zone as usize];
            result = change(*slot);
            let Ok(next) = result else { return false };
            let changed = *slot != next;
            *slot = next;
            changed
        });
        result
    }
    pub(crate) fn start(&self, zone: Zone) -> Result<(), Failure> {
        self.update(zone, |s| match s {
            State::Idle => Ok(State::Running),
            _ => Err(Failure::Duplicate),
        })?;
        self.entered.notify_one();
        Ok(())
    }
    pub fn stop(&self, zone: Zone) -> Result<State, Failure> {
        self.update(zone, |s| match s {
            State::Idle => Err(Failure::Policy),
            State::Running => Ok(State::Stopping),
            _ => Ok(s),
        })
    }
    pub fn confirm(&self, zone: Zone) -> Result<State, Failure> {
        self.update(zone, |s| match s {
            State::Idle => Err(Failure::Policy),
            State::Running => Ok(State::Read(zone.reading())),
            State::Stopping => Ok(State::Stopped),
            _ => Ok(s),
        })
    }
    pub(crate) fn stop_all(&self) {
        for zone in ZONES {
            if self.snapshot()[zone as usize] == State::Running {
                let _ = self.stop(zone);
            }
        }
    }

    /// 模拟两次执行都先返回运行凭据。
    pub async fn yield_both(&self) {
        for _ in ZONES {
            self.entered.notified().await;
            self.handoff.notify_one();
        }
    }
}
