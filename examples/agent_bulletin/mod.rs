//! 两个无参数公告示例共用的终端入口。
use std::process::ExitCode;

pub(super) async fn launch(
    name: &str,
    demo: impl Future<Output = Result<(), &'static str>>,
) -> ExitCode {
    if std::env::args_os().nth(1).is_some() {
        eprintln!("用法  {name}\n无需参数");
        return ExitCode::from(2);
    }
    match demo.await {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("{reason}");
            ExitCode::FAILURE
        }
    }
}
