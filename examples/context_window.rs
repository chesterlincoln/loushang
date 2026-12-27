use loushang::{
    ai,
    harness::context::window::{Balance, Count, Window, estimate_text},
};
use std::io::{self, Write};

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    show(&mut out, None)?;
    let catalog =
        ai::Catalog::from_json(include_str!("../data/route.json")).map_err(io::Error::other)?;
    let model = catalog.resolve("lab/editor").map_err(io::Error::other)?;
    show(&mut out, Some(model))
}

fn show(out: &mut dyn Write, model: Option<&ai::Model>) -> io::Result<()> {
    let Some(model) = model else {
        return writeln!(out, "未选模型，余量未知");
    };
    let mut context = ai::Context::user("请核对发票");
    context.system = Some("只读，不提交。".into());
    let generation = ai::Generation {
        max_output_tokens: Some(512),
        ..Default::default()
    };
    let request = ai::Request {
        model,
        context: &context,
        generation: &generation,
        streaming: false,
        schema: None,
    };
    for ceiling in [None, Some(512)] {
        write_balance(out, &request, ceiling)?;
    }
    Ok(())
}

fn write_balance(
    out: &mut dyn Write,
    request: &ai::Request<'_>,
    ceiling: Option<u64>,
) -> io::Result<()> {
    let window = Window {
        percent: 80,
        ceiling,
    };
    let room = window
        .assess(request, estimate_text)
        .map_err(|_| io::Error::other("预算不可用"))?;
    match (room.input, room.balance) {
        (Count::Estimated(n), Balance::Available(left)) => {
            writeln!(out, "估算输入{n} 预留输出{} 余量{left}", room.output)
        }
        (_, Balance::Short(_)) => writeln!(out, "缩窗后容量不足，未发送"),
        _ => Err(io::Error::other("缺少估算")),
    }
}
