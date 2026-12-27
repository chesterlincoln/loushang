use loushang::harness::children::{Children, Close, Phase, Progress, Worker};
use std::{
    cell::Cell,
    io::{self, Write},
};

struct Review<'a> {
    received: &'a Cell<Option<&'static str>>,
    retained: bool,
}

impl Worker for Review<'_> {
    type Input = &'static str;
    type Error = &'static str;
    fn deliver(&mut self, request: Self::Input) -> Result<(), Self::Error> {
        self.received.set(Some(request));
        Ok(())
    }
    fn try_stop(&mut self) -> Result<Progress, Self::Error> {
        Ok(Progress::Done)
    }
    fn try_dispose(&mut self) -> Result<Progress, Self::Error> {
        if std::mem::take(&mut self.retained) {
            return Err("等待归还临时目录");
        }
        Ok(Progress::Done)
    }
}

fn simulate() -> Result<String, String> {
    let received = Cell::new(None);
    let mut team = Children::new(2, 1).map_err(|e| format!("{e:?}"))?;
    let id = team
        .attach(&team.root(), "review", || {
            Ok(Review {
                received: &received,
                retained: true,
            })
        })
        .map_err(|e| format!("{e:?}"))?;
    team.deliver(&id, "复核变更")
        .map_err(|e| format!("{e:?}"))?;
    let reason = match team.close_step(&id) {
        Close::Failed(ref who, Phase::Dispose, reason) if *who == id => reason,
        outcome => return Err(format!("未得到预期的清理失败报告 {outcome:?}")),
    };
    // Simulate a scheduler tick after confirming the directory is available.
    match team.close_step(&id) {
        Close::Released(ref who) if *who == id => {
            let request = received.get().ok_or("演练未收到任务")?;
            let path = who.path();
            Ok(format!(
                "收到 {request}\n{path} 清理失败 {reason}，名额仍占用\n已释放 {path}"
            ))
        }
        outcome => Err(format!("演练终止，实际宿主须保留控制器并核对 {outcome:?}")),
    }
}

fn main() -> Result<(), String> {
    let report = simulate()?;
    let mut out = io::stdout().lock();
    writeln!(out, "{report}")
        .and_then(|()| out.flush())
        .map_err(|e| format!("演练已释放，报告写入失败 {e}"))
}
