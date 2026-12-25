//! Two views, one interactive owner.
use loushang::apphost::*;
#[tokio::main]
async fn main() -> Result<(), Error> {
    let app = App::demo();
    let owner = app.take_control()?;
    let reader = app.observer();
    owner.send("first", "检查修改")?;
    let first = reader.view(0)?;
    if let Phase::Pending(id) = first.phase {
        println!("{}", first.preview.unwrap_or_default());
        owner.approve(id, false)?;
    }
    for line in reader.view(first.cursor)?.lines {
        println!("#{} {}", line.sequence, line.text)
    }
    app.shutdown().await
}
