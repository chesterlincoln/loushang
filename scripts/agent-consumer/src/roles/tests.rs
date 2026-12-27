use super::*;
use loushang::ai::{Context, Tool};
use serde_json::json;

const PRIVATE: &str = "内部联络人甲，切勿转发";

fn only_tool(context: &Context, name: &str, description: &str) {
    assert_eq!(context.system.as_deref(), Some(description));
    assert_eq!(
        context.tools,
        [Tool {
            name: name.into(),
            description: description.into(),
            parameters: json!({"type":"object","additionalProperties":false})
        }]
    );
}

fn isolated_reader(desk: &Desk) {
    let contexts = &desk.reader.snapshots;
    assert_eq!(contexts.len(), 2);
    for context in contexts {
        only_tool(context, "hours", "只读核对周一开馆时间");
    }
    let approved = Message::User("核对第1版，周一8点开馆".into());
    assert_eq!(contexts[0].messages, std::slice::from_ref(&approved));
    let [input, Message::Assistant(reply), result] = contexts[1].messages.as_slice() else {
        panic!("检查历史混入额外消息")
    };
    assert_eq!(input, &approved);
    assert!(reply.text.is_empty() && reply.reasoning.is_empty() && reply.images.is_empty());
    assert_eq!(reply.calls.len(), 1);
    assert_eq!(reply.calls[0].id, "op1");
    assert_eq!(reply.calls[0].name, "hours");
    assert_eq!(reply.calls[0].arguments, json!({}));
    assert_eq!(
        result,
        &Message::Tool {
            id: "op1".into(),
            content: "值班表周一10点，内部核对".into(),
            failed: false
        }
    );
}

fn check_save(messages: &[Message], expected: &str) {
    let [
        Message::Assistant(reply),
        Message::Tool {
            id, failed: false, ..
        },
    ] = messages
    else {
        panic!("缺少保存提案或结果")
    };
    assert_eq!(reply.calls.len(), 1);
    assert_eq!(reply.calls[0].name, "save");
    assert_eq!(reply.calls[0].id, expected);
    assert_eq!(id, expected);
}

#[tokio::test]
async fn snapshots_are_role_local_and_call_ids_match_receipts() {
    let mut desk = Desk::new(Limits { turns: 6, tools: 3 }, Reviewer::Normal);
    for request in [
        Request::Draft {
            hour: 8,
            private: PRIVATE.into(),
        },
        Request::Check(1),
        Request::Revise(1),
    ] {
        assert_eq!(
            desk.submit(request, Cancellation::new())
                .await
                .unwrap()
                .exit,
            Exit::Complete
        );
    }
    isolated_reader(&desk);
    let author = &desk.author.snapshots;
    assert_eq!(author.len(), 4);
    check_save(&author[1].messages[1..], "op1");
    check_save(&author[3].messages[5..], "op5");
    for context in author {
        only_tool(context, "save", "保存本次核准的公告");
    }
    let resumed = &author[2].messages;
    assert_eq!(resumed.len(), 5);
    assert_eq!(resumed[0], Message::User(PRIVATE.into()));
    assert_eq!(resumed[..3], author[1].messages);
    assert!(matches!(&resumed[3],Message::Assistant(r) if r.text=="save 私有说明"));
    assert_eq!(resumed[4], Message::User("退回第1版，周一应为10点".into()));
    assert_eq!(author[3].messages[..5], *resumed);
}

#[tokio::test]
async fn a_lost_report_freezes_the_balance() {
    let mut desk = Desk::new(Limits { turns: 6, tools: 3 }, Reviewer::Normal);
    let (hold, entered) = tokio::sync::oneshot::channel();
    desk.author.hold = Some(hold);
    let draft = || Request::Draft {
        hour: 8,
        private: PRIVATE.into(),
    };
    tokio::select! {
        _ = desk.submit(draft(),Cancellation::new()) => panic!("未等到准备信号就完成"),
        ready = entered => ready.unwrap(),
    }
    assert_eq!(desk.next_step(), Next::Blocked);
    assert_eq!(desk.remaining(), None);
    for request in [Request::Check(1), draft()] {
        assert_eq!(
            desk.submit(request, Cancellation::new()).await,
            Err(Refusal::Order)
        );
    }
    assert_eq!(desk.activity(), [(1, 0), (0, 0)]);
    assert_eq!(desk.saved(), None);
}
