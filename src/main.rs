mod exercise;
mod launcher;
mod surface;
mod terminal;
use clap::Parser;
use launcher::{Args, Info, Mode, Result};
use loushang::apphost::{App, InteractionEnd};
use std::{io::Write, process::ExitCode, time::Duration};

#[tokio::main]
async fn main() -> ExitCode {
    match launch(Args::parse()).await {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            let _ = output(
                std::io::stderr(),
                format_args!("Loushang · {}\n", loushang::clients::safe(&e.to_string())),
            );
            ExitCode::from(2)
        }
    }
}

// Both presentations use the same work projection and sanitize the selected
// body only after extracting a diff or command output.
fn work_summary(work: &loushang::harness::work::Work) -> String {
    use loushang::harness::work::Stage;
    match work.stage {
        Stage::Verified => format!(
            "修复已验证 · 基线 #{} · 复测 #{}",
            work.baseline.unwrap_or_default(),
            work.check.unwrap_or_default()
        ),
        Stage::Stale => "文件已变，验证已失效".into(),
        Stage::Changed => "已修改，尚未验证".into(),
        Stage::Open => String::new(),
    }
}

fn line_body(line: &loushang::apphost::Line) -> String {
    use loushang::clients::safe;
    if matches!(line.kind.as_str(), "result" | "failed")
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&line.text)
    {
        if let Some(diff) = value["diff"].as_str() {
            return format!("已写入\n{}", safe(diff));
        }
        if let Some(output) = value["output"].as_str() {
            return safe(output);
        }
    }
    safe(&line.text)
}

fn output(mut sink: impl Write, text: std::fmt::Arguments<'_>) -> Result<()> {
    sink.write_fmt(text)
        .and_then(|_| sink.flush())
        .map_err(|_| "输出失败。请检查输出通道，核实原操作后再继续。".into())
}

fn combine<T>(interaction: Result<T>, cleanup: Result<()>) -> Result<T> {
    match (interaction, cleanup) {
        (Err(first), Err(last)) => Err(format!("{first} {last}").into()),
        (result, Ok(())) => result,
        (Ok(_), Err(last)) => Err(last),
    }
}

async fn launch(args: Args) -> Result<bool> {
    args.validate_mode()?;
    match args.mode {
        Mode::Browse => {
            tokio::task::block_in_place(|| args.browse())?;
            return Ok(true);
        }
        Mode::Models => {
            launcher::models()?;
            return Ok(true);
        }
        Mode::Sample => {
            exercise::create(&args.root)?;
            return Ok(true);
        }
        _ => {}
    }
    run_session(args).await
}

async fn run_session(args: Args) -> Result<bool> {
    let (host, info) = launcher::open(&args)?;
    let result = interact(&host, info, args.mode).await;
    let closed = shutdown(host.shutdown(), Duration::from_secs(2), std::io::stderr()).await;
    let end = combine(result, closed)?;
    Ok(matches!(
        end,
        InteractionEnd::Ready | InteractionEnd::Finished
    ))
}

async fn interact(host: &App, info: Info, mode: Mode) -> Result<InteractionEnd> {
    let owner = host.take_control()?;
    let cursor = match mode {
        Mode::Cli => terminal::cli(&owner, &info).await,
        Mode::Tui => terminal::tui(&owner, &info).await,
        // No browser-supplied cursor is authoritative for the trusted host.
        Mode::Web | Mode::Gui => surface::run(owner.clone(), info, mode == Mode::Gui)
            .await
            .map(|_| 0),
        Mode::Browse | Mode::Sample | Mode::Models => unreachable!(),
    }?;
    owner.interaction_end(cursor).map_err(Into::into)
}

async fn shutdown(
    closing: impl Future<Output = std::result::Result<(), loushang::apphost::Error>>,
    limit: Duration,
    report: impl Write,
) -> Result<()> {
    // A reporting timeout must never drop the only future waiting for the job.
    tokio::pin!(closing);
    let check = |r: std::result::Result<(), _>| -> Result<()> {
        r.map_err(|_| "应用关闭未确认，请核对原会话。".into())
    };
    match tokio::time::timeout(limit, &mut closing).await {
        Ok(result) => check(result),
        Err(_) => {
            let notice = output(
                report,
                format_args!("关闭仍在等待，尚未确认释放。请勿重试。\n"),
            );
            let late = Err("关闭超出报告期限，请核对原操作。".into());
            combine(combine(late, notice), check(closing.await))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use loushang::apphost::Error;
    use std::io;

    #[tokio::test]
    async fn report_failure_still_waits_for_the_original_shutdown() {
        struct Report(Option<tokio::sync::oneshot::Sender<()>>);
        impl Write for Report {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                self.0.take().unwrap().send(()).unwrap();
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        let mut finished = false;
        let closing = async {
            rx.await.unwrap();
            finished = true;
            Err(Error::Unavailable)
        };
        let result = shutdown(closing, Duration::ZERO, Report(Some(tx))).await;
        assert!(finished);
        let message = combine::<bool>(Err("交互中断".into()), result)
            .unwrap_err()
            .to_string();
        for reason in ["交互中断", "输出失败", "超出报告期限", "应用关闭未确认"]
        {
            assert!(message.contains(reason), "{message}");
        }
    }

    #[tokio::test]
    async fn shutdown_error_overrides_either_business_result() {
        for business in [true, false] {
            let failure = async { Err(Error::Unavailable) };
            let closed = shutdown(failure, Duration::from_secs(2), io::sink()).await;
            assert!(combine(Ok(business), closed).is_err());
        }
    }
}
