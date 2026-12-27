//! cargo run --example invocation_recovery
//! 首次本地失败，SDK 重试成功。释放写者后，值班人用单独的读权核对原工作。
//! 本例只有一项离线工作。宿主登记和原型日志依靠进程内存，退出即失效。
//! 实际宿主须独立持久保存工作、来源、原目录、控制代次、阶段、写入意图和回执。
//! 这里不验证跨进程恢复、持久性或断电，不访问远端。
#[path = "invocation_recovery/host.rs"]
mod host;
#[cfg(test)]
#[path = "invocation_recovery/tests.rs"]
mod tests;

use loushang::{
    agent::{Exit, Failure},
    ai::{self, Transport},
    harness::{
        governance::Start,
        model_input::{
            Projection,
            archive::Checkpoint,
            gate::{Fault, Retired, Source, Worker},
            journal::{Error, History, Journal, Readback, Revision, Terminal, inspect_tracked},
        },
    },
};
use std::{
    fs::{File, Permissions},
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

type ResultBox<T = ()> = Result<T, Box<dyn std::error::Error>>;
const SITE: [u8; 32] = [21; 32];
const CHANGE: &str = "修复大表格滚动时标题遮挡内容的问题。";

// 一个工作只占用一个专用会话。控制代次由工作控制方分配，独立于模型挂载代次。
#[derive(Clone, Copy, PartialEq, Eq)]
struct Assignment {
    work: &'static str,
    source: [u8; 32],
    generation: u64,
    phase: &'static str,
}

const ORIGINAL: Assignment = Assignment {
    work: "release",
    source: [13; 32],
    generation: 7,
    phase: "title",
};

// 模拟交班时由控制方独立发给值班人的授权，不能从登记表或当前目录生成。
const READ_GRANT: Assignment = Assignment {
    work: "release",
    source: [13; 32],
    generation: 7,
    phase: "title",
};

fn main() -> ResultBox {
    let (sessions, data, control) = (private()?, private()?, private()?);
    if let Err(error) = demo(sessions.path(), data.path(), control.path()) {
        eprintln!("停止操作，禁止重发。模拟依据仅在本进程内有效。");
        return Err(error);
    }
    println!("准备 1、2 均指向修订 3 的同一份 SDK 成功终态。首次本地失败，重试收到离线响应。");
    println!("只读核对未重发。本地回复、业务提交、远端收件和计费仍须分别核实。");
    Ok(())
}

fn private() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
}

fn demo(sessions: &Path, data: &Path, control: &Path) -> ResultBox {
    let sends = Arc::new(AtomicUsize::new(0));
    let saved = run_once(sessions, data, control, sends.clone())?;
    let before = sends.load(Ordering::Relaxed);
    let history = saved.inspect(Some(READ_GRANT), &File::open(data)?, &File::open(control)?)?;
    let review = saved.reconcile(&history);
    if before != 2 {
        return Err("未观察到一次重试".into());
    }
    if sends.load(Ordering::Relaxed) != before {
        return Err("核对期间出现额外发送".into());
    }
    review
}

fn run_once(
    sessions: &Path,
    data: &Path,
    control: &Path,
    sends: Arc<AtomicUsize>,
) -> ResultBox<Desk> {
    let (source, policy) = Source::pair(host::APPROVED);
    let lease = policy.lease().ok_or("未获准入")?;
    let saved = Worker::run(|worker| async move {
        let (mut desk, journal) =
            Desk::register(ORIGINAL, &File::open(data)?, &File::open(control)?)?;
        let (mut task, mut gate) =
            host::Task::prepare(&worker, source, lease, sessions, journal, sends)?;
        let result = task.run(&mut gate).await;
        // 无论任务结果如何，都在原会话仍存活时等候交还，先存依据再判断。
        let retired = gate.retire().await.ok_or("未取得原写者")?;
        desk.accept(retired, result);
        Ok(desk) as ResultBox<Desk>
    })??;
    drop(policy);
    Ok(saved)
}

#[derive(PartialEq, Eq)]
struct Node {
    dev: u64,
    ino: u64,
}

fn node(root: &File) -> std::io::Result<Node> {
    let metadata = root.metadata()?;
    Ok(Node {
        dev: metadata.dev(),
        ino: metadata.ino(),
    })
}

// 由宿主独立保管。returned 为空表示已登记写入意图，尚未完成交还。
struct Desk {
    assignment: Assignment,
    data: Node,
    control: Node,
    start: Revision,
    returned: Option<Returned>,
}

struct Returned {
    end: Option<Revision>,
    gate_fault: Option<Fault>,
    closure_fault: Option<Error>,
    result: Result<Start, Failure>,
    pending: Option<Intent>,
    receipts: Vec<(Intent, Checkpoint)>,
}

impl Desk {
    fn register(assignment: Assignment, data: &File, control: &File) -> ResultBox<(Self, Journal)> {
        let original = (node(data)?, node(control)?);
        let journal = Journal::create_tracked(assignment.source, data, control)?;
        let start = journal.revision().ok_or("缺少起始修订")?;
        if start.number != 0 || start.prepared.count != 0 || start.prepared != journal.confirmed() {
            return Err("请核实新来源的空修订".into());
        }
        let desk = Self {
            assignment,
            data: original.0,
            control: original.1,
            start,
            returned: None,
        };
        Ok((desk, journal))
    }

    fn accept(&mut self, retired: Retired<host::Permit>, result: Result<Start, Failure>) {
        self.returned = Some(Returned {
            end: retired.journal.revision(),
            gate_fault: retired.failure,
            closure_fault: retired.journal.closure_error(),
            result,
            pending: retired.authority.pending,
            receipts: retired.authority.receipts,
        });
        drop(retired.journal);
    }

    fn inspect(
        &self,
        grant: Option<Assignment>,
        data: &File,
        control: &File,
    ) -> ResultBox<History> {
        if grant != Some(self.assignment) {
            return Err("未获原工作、来源、控制代次和阶段的读权".into());
        }
        if node(data)? != self.data || node(control)? != self.control {
            return Err("不是原先登记的两个目录".into());
        }
        let returned = self.returned.as_ref().ok_or("原写者尚未交还")?;
        let history = inspect_tracked(self.assignment.source, self.start, data, control)?;
        if Some(history.observed()) != returned.end {
            return Err("可见末修订与独立保存的回执不符，停止接手".into());
        }
        Ok(history)
    }

    fn reconcile(&self, history: &History) -> ResultBox {
        let returned = self.returned.as_ref().ok_or("原写者尚未交还")?;
        // 收尾故障也要允许核对实有准备，缺通知时结局保持未知。
        let evidence = returned.check_records(self.start, history);
        let complete = matches!(&returned.result, Ok(Start::Finished(report)) if report.exit == Exit::Complete);
        if !complete
            || returned.gate_fault.is_some()
            || returned.closure_fault.is_some()
            || returned.pending.is_some()
        {
            return Err(format!(
                "任务完成={complete}，门故障={:?}，收尾故障={:?}，待确认={}，核对结果={}",
                returned.gate_fault,
                returned.closure_fault,
                returned.pending.is_some(),
                evidence
                    .err()
                    .map_or_else(|| "符合预期".into(), |error| error.to_string())
            )
            .into());
        }
        evidence
    }
}

impl Returned {
    fn check_records(&self, start: Revision, history: &History) -> ResultBox {
        let records = history.preparations();
        let [(first, one), (second, two)] = self.receipts.as_slice() else {
            return Err("本例应有两笔独立确认的准备".into());
        };
        let end = history.observed();
        if records.position(0) != Some(start.prepared)
            || records.observed() != end.prepared
            || *two != end.prepared
        {
            return Err("准备历史的起点或末端不符".into());
        }
        first.verify(records, start.prepared, *one, 1)?;
        second.verify(records, *one, *two, 2)?;
        if first.call != second.call || first.logical != second.logical {
            return Err("两笔准备并非同一调用".into());
        }
        check_outcomes(history, &first.call, [*one, *two])
    }
}

fn check_outcomes(history: &History, call: &str, positions: [Checkpoint; 2]) -> ResultBox {
    for at in positions {
        let terminal = history
            .outcome(at)?
            .ok_or("缺少原终态，结局未知，禁止补发")?;
        check_terminal(terminal, history.observed(), call, positions)?;
    }
    Ok(())
}

fn check_terminal(
    terminal: &Terminal,
    end: Revision,
    call: &str,
    positions: [Checkpoint; 2],
) -> ResultBox {
    let outcome = terminal.outcome();
    if end.number != 3
        || terminal.revision() != end
        || terminal.preparations() != positions
        || terminal.attempts() != [Transport::LocalFailure, Transport::Response]
        || outcome.call_id != call
        || outcome.attempts != 2
        || outcome.result != Ok(ai::Stop::Complete)
        || outcome.usage != &host::usage()
    {
        return Err("两笔准备未能核实同一份预期终态".into());
    }
    Ok(())
}

struct Intent {
    before: Checkpoint,
    call: String,
    number: u16,
    logical: [u8; 32],
    prepared: [u8; 32],
}

impl Intent {
    fn capture(before: Checkpoint, input: &Projection) -> Self {
        Self {
            before,
            call: input.call_id().into(),
            number: input.attempt(),
            logical: input.logical_digest(),
            prepared: input.prepared_digest(),
        }
    }

    fn matches(&self, input: &Projection) -> bool {
        self.call == input.call_id()
            && self.number == input.attempt()
            && self.logical == input.logical_digest()
            && self.prepared == input.prepared_digest()
    }

    fn verify(
        &self,
        records: &Readback,
        before: Checkpoint,
        at: Checkpoint,
        number: u16,
    ) -> ResultBox {
        let record = records.read(at)?;
        if self.before != before
            || self.number != number
            || records.position(u32::from(number)) != Some(at)
            || record.site() != SITE
            || !self.matches(record.input())
            || record.input().prepared() != host::approved_body()
        {
            return Err("原准备位置、请求身份或输入不符".into());
        }
        Ok(())
    }
}
