mod browse;
mod view;

use clap::Parser;
use std::{io::Write, path::PathBuf, process::ExitCode};

#[derive(Parser)]
#[command(name = "loushang")]
enum Command {
    Browse {
        #[arg(long, default_value = ".")]
        root: PathBuf,
        #[arg(long)]
        tree: String,
        #[arg(long, required = true)]
        ext: Vec<String>,
    },
}

fn main() -> ExitCode {
    let Command::Browse { root, tree, ext } = Command::parse();
    match browse::run(&root, &tree, &ext) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(std::io::stderr(), "Loushang · {e}");
            ExitCode::from(2)
        }
    }
}
