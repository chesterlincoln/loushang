use desk::{Clerk, Mode, Notebook, Probe, Ticket};
use loushang::{
    agent::{self, Exit, Failure, Host, Limits, Report},
    ai::{Cancellation, Context, Message},
};

struct Pair {
    log: Context,
    ticket: Ticket,
}

impl Pair {
    fn new(task: &str) -> Self {
        Self {
            log: Context::user(task),
            ticket: Ticket::new(task),
        }
    }

    async fn run(&mut self, mode: Mode, limits: Limits, expected: Report, order: &str) {
        let mut first = Probe::new(mode);
        let mut second = Probe::new(mode);
        let mut log = Notebook {
            log: &mut self.log,
            io: &mut first,
        };
        let mut clerk = Clerk {
            ticket: &mut self.ticket,
            io: &mut second,
        };
        for host in [&mut log as &mut dyn Host, &mut clerk] {
            let report = agent::run(host, limits, Cancellation::new()).await;
            assert_eq!(report, expected);
            if report.exit == Exit::Complete {
                let idle = agent::continue_after_reply(
                    host,
                    Limits { turns: 1, tools: 0 },
                    Cancellation::new(),
                )
                .await;
                assert_eq!(
                    idle,
                    Report {
                        turns: 0,
                        tools: 0,
                        exit: Exit::Complete
                    }
                );
            }
        }
        for probe in [first, second] {
            assert_eq!(probe.order.join(" "), order);
            assert_eq!(probe.sent(), usize::from(expected.turns));
            assert!(probe.released());
        }
        assert_eq!(self.log.messages, self.ticket.messages());
    }

    fn answer(&self, text: &str) {
        assert!(
            matches!(self.log.messages.last(),Some(Message::Assistant(reply)) if reply.text==text)
        );
    }
}

const TWO: Limits = Limits { turns: 2, tools: 1 };
const DONE: Report = Report {
    turns: 2,
    tools: 1,
    exit: Exit::Complete,
};
const ONE: Report = Report {
    turns: 1,
    tools: 0,
    exit: Exit::Complete,
};

#[tokio::test]
async fn direct_answer_and_empty_continuation() {
    let mut pair = Pair::new("确认值班");
    pair.run(Mode::Open, TWO, ONE, "准备 准入 提交").await;
    pair.answer("在岗");
}

#[tokio::test]
async fn both_hosts_commit_before_dispatch_and_rebuild_the_next_request() {
    let mut pair = Pair::new("查库存");
    pair.run(Mode::Open, TWO, DONE, "准备 准入 提交 工具 准备 准入 提交")
        .await;
    pair.answer("现有7件");
}

#[tokio::test]
async fn no_dispatch_on_failure_then_reconcile_and_use_the_remaining_budget() {
    let mut pair = Pair::new("查库存");
    pair.run(
        Mode::Revoked,
        TWO,
        Report {
            turns: 0,
            tools: 0,
            exit: Exit::Failed(Failure::Policy),
        },
        "准备 准入",
    )
    .await;
    pair.run(
        Mode::RejectCommit,
        TWO,
        Report {
            turns: 1,
            tools: 0,
            exit: Exit::Failed(Failure::Storage),
        },
        "准备 准入 提交",
    )
    .await;
    assert_eq!(pair.log.messages, [Message::User("查库存".into())]);
    // 已确认拒写。重新核权后分两段拨给余额，只允许首段查询库存。
    pair.run(
        Mode::Open,
        Limits { turns: 1, tools: 1 },
        Report {
            turns: 1,
            tools: 1,
            exit: Exit::Budget,
        },
        "准备 准入 提交 工具",
    )
    .await;
    assert!(
        matches!(pair.log.messages.last(),Some(Message::Tool{id,content,failed:false}) if id=="count" && content=="7")
    );
    pair.run(
        Mode::Open,
        Limits { turns: 1, tools: 0 },
        ONE,
        "准备 准入 提交",
    )
    .await;
    pair.answer("现有7件");
}
