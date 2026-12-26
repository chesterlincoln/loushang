//! Synthetic costs. A host checks permission and estimates the final request separately.
//! Only display synthetic content here. Protect both omitted and selected items in production.
use loushang::harness::context::{Budget, Bundle, Item, Observation, Order, Outcome};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let budget = Budget::new(100, 80, 25)?;
    let mut rules = Item::new("policy", 20, "本轮只读");
    rules.pinned = true;
    let mut request = Item::new("query", 12, "查找主函数");
    let mut answer = Item::new("result", 21, "入口在 app.rs");
    request.group = Some("pair".into());
    answer.group = request.group.clone();
    let items = [
        rules,
        Item::new("background", 40, "历史说明"),
        request,
        answer,
    ];
    let history = Bundle::new(&items)?;
    let usage = history.usage(Some(Observation {
        through: "background",
        tokens: 57,
    }))?;
    println!(
        "观测和尾部估算共 {}，阈值 {}",
        usage.total, budget.threshold
    );
    match history.pack(budget.threshold, Order::Recent) {
        Outcome::Packed(s) => {
            for item in s.selected {
                println!("保留 {} {}", item.id, item.content)
            }
            for item in s.omitted {
                println!("需另行处理 {}", item.id)
            }
        }
        Outcome::Overflow { required, .. } => println!("固定内容需要 {required}，停止发送"),
    }

    // A second product keeps a claim together with its source.
    struct Citation(u32);
    let mut evidence = Item::new("source", 8, Citation(42));
    evidence.pinned = true;
    evidence.group = Some("finding".into());
    let mut claim = Item::new("claim", 6, Citation(43));
    claim.group = evidence.group.clone();
    let references = [evidence, claim];
    match Bundle::new(&references)?.pack(10, Order::Priority) {
        Outcome::Overflow { required, pinned } => {
            println!("引文不能拆分，需要 {required}，停止发送");
            for r in pinned {
                println!("受保护的条目 {}", r.content.0);
            }
        }
        Outcome::Packed(_) => return Err("错误地放行了超限引文".into()),
    }
    Ok(())
}
