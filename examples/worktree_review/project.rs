use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
pub const A: &str = "src/a.txt";
pub const B: &str = "src/b.txt";
pub const C: &str = "src/c.txt";
pub const NOTES: &str = "src/notes.txt";
pub const FILES: [&str; 3] = [A, B, C];

pub fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = Command::new("/usr/bin/git")
        .current_dir(root)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "user.name=Sample",
            "-c",
            "user.email=sample@example.invalid",
            "-c",
            "index.version=2",
        ])
        .args(args)
        .output()?;
    if !out.status.success() {
        return Err("临时 Git 命令失败".into());
    }
    Ok(out.stdout)
}

pub fn fixture() -> Result<tempfile::TempDir> {
    let dir = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()?;
    let root = dir.path();
    let meta = fs::symlink_metadata(root)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o777 != 0o700 {
        return Err("无法确认临时目录权限为 0700，停止建仓".into());
    }
    tracked(root)?;
    select_head(root)?;
    dirty(root)?;
    Ok(dir)
}

fn tracked(root: &Path) -> Result<()> {
    git(
        root,
        &[
            "init",
            "-q",
            "--template=",
            "--object-format=sha1",
            "--initial-branch=main",
        ],
    )?;
    fs::create_dir(root.join("src"))?;
    for f in FILES {
        fs::write(root.join(f), "price=10\n")?;
    }
    git(root, &["add", "src"])?;
    git(root, &["commit", "-qm", "initial"])?;
    Ok(())
}

fn select_head(root: &Path) -> Result<()> {
    match std::env::var("FIXTURE").as_deref() {
        Ok("detached") => {
            git(root, &["checkout", "-q", "--detach"])?;
        }
        Ok("branch") | Err(std::env::VarError::NotPresent) => {}
        _ => return Err("未知合成仓库类型".into()),
    }
    Ok(())
}

fn dirty(root: &Path) -> Result<()> {
    fs::write(root.join(A), "# 暂存\nprice=10\n")?;
    git(root, &["add", A])?;
    fs::write(root.join(A), "# 暂存\nprice=10\n# 本地\n")?;
    fs::write(root.join(NOTES), "草稿\n")?;
    Ok(())
}
