#[path = "../examples/worktree_review/project.rs"]
mod project;
#[path = "../examples/worktree_review/review.rs"]
mod review;

use loushang::hosting::{
    Cancellation, Command, Effect, Error, Grant, Workspace,
    git::{Attribution, GitSnapshot, InspectError, Staged, Working},
};
use project::*;
use review::{Event, History, run};
use std::{fs, os::unix::fs::MetadataExt, path::Path};

#[test]
fn head_change() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path().canonicalize()?;
    let workspace = Workspace::open(
        &root,
        vec![Grant {
            path: NOTES.into(),
            writable: false,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: std::time::Duration::from_secs(1),
        },
    )?;
    let capture = || GitSnapshot::capture(&root, &workspace, &Cancellation::new());
    let before = capture()?;
    git(&root, &["branch", "also"])?;
    git(&root, &["symbolic-ref", "HEAD", "refs/heads/also"])?;
    let now = capture()?;
    assert_eq!(before.commit(), now.commit());
    assert_eq!(before.workspace_fingerprint(), now.workspace_fingerprint());
    assert!(before.compare(&now)?.head_changed);
    assert!(
        !review::unchanged(&before, &now),
        "same commit, different HEAD must stop"
    );
    Ok(())
}

#[derive(Debug, PartialEq)]
struct Baseline {
    head: Vec<u8>,
    commit: Vec<u8>,
    tree: Vec<u8>,
    index: Vec<u8>,
    staged: Vec<u8>,
    untracked: Vec<u8>,
    notes: Vec<u8>,
    mode: u32,
}

fn baseline(root: &Path) -> Result<Baseline> {
    Ok(Baseline {
        head: fs::read(root.join(".git/HEAD"))?,
        commit: git(root, &["rev-parse", "HEAD"])?,
        tree: git(root, &["ls-tree", "-r", "HEAD"])?,
        index: fs::read(root.join(".git/index"))?,
        staged: git(root, &["ls-files", "--stage"])?,
        untracked: git(root, &["ls-files", "--others"])?,
        notes: fs::read(root.join(NOTES))?,
        mode: fs::metadata(root.join(A))?.mode(),
    })
}

fn initial(root: &Path) -> Result<Baseline> {
    let b = baseline(root)?;
    assert_eq!(b.untracked, b"src/notes.txt\n");
    assert_eq!(git(root, &["show", "HEAD:src/a.txt"])?, b"price=10\n");
    assert_eq!(
        git(root, &["show", ":src/a.txt"])?,
        "# 暂存\nprice=10\n".as_bytes()
    );
    assert_eq!(
        fs::read_to_string(root.join(A))?,
        "# 暂存\nprice=10\n# 本地\n"
    );
    assert_eq!(
        git(root, &["status", "--porcelain=v1"])?,
        b"MM src/a.txt\n?? src/notes.txt\n"
    );
    Ok(b)
}

fn saved(root: &Path, b: &Baseline, second: &str, third: &str) -> Result<()> {
    assert_eq!(&baseline(root)?, b);
    assert_eq!(
        fs::read_to_string(root.join(A))?,
        "# 暂存\nprice=12\n# 本地\n"
    );
    assert_eq!(fs::read_to_string(root.join(B))?, second);
    assert_eq!(fs::read_to_string(root.join(C))?, third);
    assert_eq!(fs::read_dir(root.join("src"))?.count(), 4);
    Ok(())
}

fn first(h: &History) {
    let a = &h.steps[0];
    assert!(a.confirmed());
    assert!(matches!(a.receipt, Some(Ok(Effect::Written { .. }))));
    let row = h.initial.statuses().find(|r| r.path == A).unwrap();
    assert_eq!(
        (row.staged, row.working),
        (Staged::Modified, Working::Modified)
    );
    assert_eq!(
        h.initial.statuses().last().unwrap().working,
        Working::Untracked
    );
    let diff = a.observed.as_ref().unwrap();
    assert!(!diff.head_changed && !diff.index_bytes_changed);
    assert_eq!(diff.paths[0].attribution, Attribution::MatchesWrite);
    assert!(diff.paths.iter().skip(1).all(|r| !r.working_entry_changed));
    assert!(h.steps[2].receipt.is_none() || h.steps[1].confirmed());
}

#[tokio::test(flavor = "current_thread")]
async fn all_three() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    let b = initial(root)?;
    let mut events = vec![];
    let h = run(&dir, |file, event, _| {
        events.push((file, event));
        if event == Event::Rejected {
            assert_eq!(initial(root).unwrap(), b);
        }
    })
    .await?;
    first(&h);
    assert_eq!(events[0], (A, Event::Rejected));
    assert_eq!(events.len(), 10);
    for (step, path) in h.steps.iter().zip(FILES) {
        assert!(step.confirmed());
        let Some(Ok(Effect::Written { diff, .. })) = &step.receipt else {
            panic!()
        };
        assert!(diff.contains(&format!("--- a/{path}\n")));
        assert!(diff.contains("-price=10\n+price=12\n"));
        assert!(!diff.contains("+price=11"));
        println!("matched {path} head=false index=false 10->12");
    }
    saved(root, &b, "price=12\n", "price=12\n")?;
    assert_eq!(
        git(root, &["diff", "--name-only"])?,
        b"src/a.txt\nsrc/b.txt\nsrc/c.txt\n"
    );
    Ok(())
}

fn partial(h: &History) {
    first(h);
    assert!(!h.steps[1].confirmed());
    assert!(h.steps[2].approval.is_none());
    assert!(
        !h.steps[2].started && h.steps[2].receipt.is_none(),
        "third must stay untouched"
    );
}

#[tokio::test(flavor = "current_thread")]
async fn outside_same_location() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    let b = initial(root)?;
    let h = run(&dir, |path, event, _| {
        if (path, event) == (B, Event::Executing) {
            fs::write(root.join(B), "price=99\n").unwrap();
        }
    })
    .await?;
    partial(&h);
    assert_eq!(h.steps[1].receipt, Some(Err(Error::Conflict)));
    saved(root, &b, "price=99\n", "price=10\n")?;
    println!("a=12 b=99 conflict c=10 untouched draft=intact");
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn metadata_only() -> Result<()> {
    for branch in [false, true] {
        let dir = fixture()?;
        let root = dir.path();
        let h = run(&dir, |path, event, _| {
            if (path, event) == (B, Event::Approved) {
                if branch {
                    git(root, &["branch", "same"]).unwrap();
                    git(root, &["symbolic-ref", "HEAD", "refs/heads/same"]).unwrap();
                } else {
                    git(root, &["add", NOTES]).unwrap();
                }
            }
        })
        .await?;
        partial(&h);
        let s = &h.steps[1];
        assert_eq!(s.stop, Some(InspectError::Changed));
        assert!(s.receipt.is_none(), "metadata change must prevent execute");
        let d = s.observed.as_ref().unwrap();
        assert_eq!((d.head_changed, d.index_bytes_changed), (branch, !branch));
        assert_eq!(fs::read(root.join(B))?, b"price=10\n");
        println!(
            "same inputs head_change={branch} index_change={} executed=false",
            !branch
        );
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn same_text_editor() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    let b = initial(root)?;
    let h = run(&dir, |path, event, _| {
        if (path, event) == (B, Event::Written) {
            let original = object(root, B).unwrap();
            assert_eq!(fs::read(root.join(B)).unwrap(), b"price=12\n");
            fs::write(root.join("swap"), "price=12\n").unwrap();
            fs::rename(root.join("swap"), root.join(B)).unwrap();
            assert_ne!(object(root, B).unwrap(), original);
        }
    })
    .await?;
    partial(&h);
    let second = &h.steps[1];
    assert!(matches!(second.receipt, Some(Ok(Effect::Written { .. }))));
    assert_eq!(
        second.observed.as_ref().unwrap().paths[1].attribution,
        Attribution::Superseded
    );
    assert_eq!(second.stop, Some(InspectError::Changed));
    saved(root, &b, "price=12\n", "price=10\n")?;
    println!("second=Written same bytes Superseded third=unattempted");
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn other_changed() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    let h = run(&dir, |path, event, _| {
        if (path, event) == (B, Event::Written) {
            fs::write(root.join(A), "editor\n").unwrap();
        }
    })
    .await?;
    partial(&h);
    let d = h.steps[1].observed.as_ref().unwrap();
    assert!(d.paths[0].working_entry_changed);
    assert_eq!(d.paths[1].attribution, Attribution::MatchesWrite);
    assert_eq!(fs::read(root.join(A))?, b"editor\n");
    assert_eq!(fs::read(root.join(C))?, b"price=10\n");
    println!("second=MatchesWrite first=external third=unattempted");
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn observation_lost() -> Result<()> {
    for cancel in [false, true] {
        let dir = fixture()?;
        let root = dir.path();
        let b = initial(root)?;
        let h = run(&dir, |path, event, token| {
            if (path, event) == (B, Event::Written) {
                if cancel {
                    token.cancel()
                } else {
                    fs::write(root.join(".git/index.lock"), "").unwrap();
                }
            }
        })
        .await?;
        partial(&h);
        let s = &h.steps[1];
        assert!(matches!(s.receipt, Some(Ok(Effect::Written { .. }))));
        assert_eq!(
            s.stop,
            Some(if cancel {
                InspectError::Workspace(Error::Cancelled)
            } else {
                InspectError::Changed
            })
        );
        assert!(s.observed.is_none());
        saved(root, &b, "price=12\n", "price=10\n")?;
        println!("written=2 unobserved=1 stop={:?} third=unattempted", s.stop);
    }
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn index_after_approval() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    let h = run(&dir, |path, event, _| {
        if (path, event) == (B, Event::Executing) {
            git(root, &["add", NOTES]).unwrap();
        }
    })
    .await?;
    partial(&h);
    let s = &h.steps[1];
    let d = s.observed.as_ref().unwrap();
    assert!(s.approval.is_some() && matches!(s.receipt, Some(Ok(Effect::Written { .. }))));
    assert!(d.index_bytes_changed && d.paths[3].staged_entry_changed);
    assert_eq!(d.paths[1].attribution, Attribution::MatchesWrite);
    assert_eq!(git(root, &["show", ":src/notes.txt"])?, "草稿\n".as_bytes());
    assert_eq!(fs::read(root.join(B))?, b"price=12\n");
    assert_eq!(fs::read(root.join(C))?, b"price=10\n");
    println!("post index=true second=Written third=unattempted");
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn omissions() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    let b = initial(root)?;
    fs::write(root.join("src/.private"), "price=10\n")?;
    let result = run(&dir, |_, _, _| panic!("no approval on incomplete scope")).await;
    assert!(result.is_err());
    assert_eq!(git(root, &["ls-files", "--stage"])?, b.staged);
    assert_eq!(
        fs::read_to_string(root.join(A))?,
        "# 暂存\nprice=10\n# 本地\n"
    );
    println!("omission detected no proposals");
    Ok(())
}

// After B is written, A is a non-target. Only A's object identity changes.
fn object(root: &Path, path: &str) -> Result<(u64, u64)> {
    let m = fs::symlink_metadata(root.join(path))?;
    assert!(m.is_file() && m.nlink() == 1);
    Ok((m.dev(), m.ino()))
}

fn replace_first(root: &Path) -> Result<()> {
    let original = object(root, A)?;
    let bytes = fs::read(root.join(A))?;
    assert_eq!(bytes, "# 暂存\nprice=12\n# 本地\n".as_bytes());
    fs::write(root.join("replacement"), &bytes)?;
    let new = object(root, "replacement")?;
    assert_ne!(original, new);
    fs::rename(root.join("replacement"), root.join(A))?;
    assert_eq!(object(root, A)?, new);
    assert_eq!(fs::read(root.join(A))?, bytes);
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn prior_same_text() -> Result<()> {
    let dir = fixture()?;
    let root = dir.path();
    assert_eq!(fs::metadata(root)?.mode() & 0o777, 0o700);
    let b = initial(root)?;
    let third = object(root, C)?;
    let mut injected = 0;
    let h = run(&dir, |path, event, _| {
        if (path, event) == (B, Event::Written) {
            assert_eq!(fs::read(root.join(B)).unwrap(), b"price=12\n");
            replace_first(root).unwrap();
            injected += 1;
        }
    })
    .await?;
    assert_eq!(injected, 1);
    partial(&h);
    let [a, second, c] = &h.steps;
    assert!(a.approval.is_some() && second.approval.is_some());
    assert!(
        matches!(a.receipt.as_ref(),Some(Ok(Effect::Written{diff,..})) if diff.contains("--- a/src/a.txt\n"))
    );
    assert!(
        matches!(second.receipt.as_ref(),Some(Ok(Effect::Written{diff,..})) if diff.contains("--- a/src/b.txt\n"))
    );
    assert_eq!(second.stop, Some(InspectError::Changed));
    let d = second.observed.as_ref().unwrap();
    assert!(!d.head_changed && !d.index_bytes_changed);
    assert_eq!(
        d.paths
            .iter()
            .map(|r| (r.path.as_str(), r.working_entry_changed, r.attribution))
            .collect::<Vec<_>>(),
        [
            (A, true, Attribution::Unattributed),
            (B, true, Attribution::MatchesWrite),
            (C, false, Attribution::Unattributed),
            (NOTES, false, Attribution::Unattributed),
        ]
    );
    assert!(c.approval.is_none() && c.observed.is_none() && c.stop.is_none());
    assert_eq!(object(root, C)?, third);
    saved(root, &b, "price=12\n", "price=10\n")?;
    println!(
        "prior A=Written new_inode=true equal_bytes=true Unattributed B=Written MatchesWrite stop=Changed C=untouched HEAD=index=draft=intact mode=0700"
    );
    Ok(())
}

#[test]
fn uncertain_receipt() {
    let mut step = review::Step {
        started: true,
        receipt: Some(Err(Error::Unknown)),
        ..Default::default()
    };
    assert!(!step.confirmed());
    assert_eq!(
        step.description(),
        "执行结果未知，须核实副作用，不能自动重试"
    );
    step.receipt = Some(Err(Error::Conflict));
    assert!(!step.confirmed());
    assert_eq!(step.description(), "执行出错或回执类型异常，须核实副作用");
}
