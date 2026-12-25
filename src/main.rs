mod exercise;
mod launcher;
mod mcp;
mod surface;
mod terminal;
use clap::Parser;
use launcher::{Args, Mode};

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match launch(Args::parse()).await {
        Ok(true) => std::process::ExitCode::SUCCESS,
        Ok(false) => std::process::ExitCode::FAILURE,
        Err(e) => {
            eprintln!("Loushang · {}", loushang::clients::safe(&e.to_string()));
            std::process::ExitCode::from(2)
        }
    }
}

async fn launch(args: Args) -> launcher::Result<bool> {
    match args.mode {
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
    let (host, info) = launcher::open(&args)?;
    let owner = host.take_control()?;
    let result = match args.mode {
        Mode::Cli => terminal::cli(owner, &info).await,
        Mode::Tui => terminal::tui(owner, &info).await,
        Mode::Web | Mode::Gui => surface::run(owner, info, args.mode == Mode::Gui).await,
        Mode::Sample | Mode::Models => unreachable!(),
    };
    host.shutdown().await?;
    result
}
