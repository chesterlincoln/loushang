//! A trusted host finds old sessions without knowing their original models.
use loushang::harness::{Action, Binding, Session, SessionDirectory};
use std::os::unix::fs::PermissionsExt;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let mut writer = Session::open(
        home.path(),
        Binding {
            session: "draft".into(),
            product: "notes".into(),
            workspace: "library".into(),
            model: "offline".into(),
        },
    )?;
    writer.apply(
        "start",
        Action::Begin {
            prompt: "补充借阅须知".into(),
        },
    )?;
    let index = SessionDirectory::scan(home.path())?;
    // The caller can request the next chunk on demand. Only show the first page here.
    let Some(page) = index.ids().chunks(8).next() else {
        return Ok(());
    };
    for id in page {
        let summary = match index.summary(id) {
            Ok(v) => v,
            Err(e) => {
                println!("有一条记录暂无法核对，{e}");
                continue;
            }
        };
        let b = summary.binding();
        if b.workspace != "library" || b.product != "notes" {
            continue;
        }
        println!("{} · {} 条记录", b.session, summary.revision());
        if summary.legacy_resolution() {
            println!("含旧版人工核实记录，仅可查看历史");
        }
        let snapshot = match index.preview(&summary) {
            Ok(v) => v,
            Err(loushang::harness::Error::Stale) => {
                println!("会话已更新，请刷新列表后重新选择");
                continue;
            }
            Err(e) => {
                println!("当前无法预览，{e}");
                continue;
            }
        };
        if let Some(first) = snapshot.find("start") {
            println!("提交记录 #{} 可见，尚未接管写者", first.sequence);
        }
    }
    Ok(())
}
