//! Synthetic maintenance notes; a product must separately check content,
//! the destination, current permissions and the version before publishing.
//! Count-based IDs only work when the count grows. A previous-only rewrite
//! needs an independent fresh ID even when the number of actions is unchanged.
use loushang::harness::context::{Item, reduction::*};

struct Count;
enum Note {
    Earlier(usize),
    Action,
    Rule,
}
impl Reducer<Note> for Count {
    async fn reduce(&self, batch: Batch<'_, Note>) -> Result<Item<Note>, Failure> {
        let prior = match batch.previous.map(|i| &i.content) {
            Some(Note::Earlier(n)) => *n,
            None => 0,
            _ => return Err(Failure::Rejected),
        };
        if batch
            .items
            .iter()
            .any(|i| !matches!(i.content, Note::Action))
            || batch.max_output < 2
        {
            return Err(Failure::Rejected);
        }
        let count = prior
            .checked_add(batch.items.len())
            .ok_or(Failure::Rejected)?;
        Ok(Item::new(format!("count-{count}"), 2, Note::Earlier(count)))
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let old = Item::new("count-4", 2, Note::Earlier(4));
    let mut rule = Item::new("rule", 3, Note::Rule);
    rule.pinned = true;
    let items = [
        rule,
        Item::new("first", 7, Note::Action),
        Item::new("second", 5, Note::Action),
    ];
    let request = Request {
        items: &items,
        previous: Some(&old),
        target: 10,
        reason: "window",
        strategy: Strategy::Rolling { reserve: 2 },
        failure: FailurePolicy::Keep,
        overflow: OverflowPolicy::Report,
    };
    let control = Coordinator::default();
    let cancel = Cancellation::new();
    match control.run(request, &Count, &cancel).await? {
        Run::Ready(p) => {
            match p.prefix {
                Prefix::New(Item {
                    content: Note::Earlier(n),
                    ..
                }) => println!("历史操作 {n} 条，本次合并 {} 条", p.summarized.len()),
                Prefix::New(_) => return Err("摘要格式不符".into()),
                _ => println!("无需新摘要"),
            }
            println!("保留 {} 条，合计估算 {}，等待复核", p.kept.len(), p.tokens);
        }
        Run::Aborted => println!("已取消，保留原始历史"),
        Run::Kept(reason) => println!("无法合并 {reason:?}，保留原始历史"),
        Run::Overflow { required } => println!("至少需要 {required}，停止发送"),
    }
    Ok(())
}
