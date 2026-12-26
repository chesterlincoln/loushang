use super::*;
use flate2::{Compression, write::ZlibEncoder};
use std::io::Seek;

fn compressed(n: usize) -> Vec<u8> {
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::fast());
    enc.write_all(&vec![b'A'; n]).unwrap();
    enc.finish().unwrap()
}
fn source(cancel: &Cancellation) -> Source<'_> {
    Source {
        root: tempfile::tempfile().unwrap(),
        remaining: BUDGET,
        cancel,
    }
}

#[test]
fn metadata_preflight_uses_no_overrun_probe() {
    let token = Cancellation::new();
    let mut s = source(&token);
    let mut file = tempfile::tempfile().unwrap();
    file.set_len((FILE + 1) as u64).unwrap();
    assert_eq!(
        s.read_exact_size(&file, (FILE + 1) as u64),
        Err(Error::Limit.into())
    );
    assert_eq!(file.stream_position().unwrap(), 0);
    file.set_len(FILE as u64).unwrap();
    assert_eq!(s.read_exact_size(&file, FILE as u64).unwrap().len(), FILE);
    file.rewind().unwrap();
    // Account for prior scans until only 8 KiB is available.
    s.charge(BUDGET - FILE - 8192).unwrap();
    file.set_len(524288).unwrap();
    assert_eq!(s.read_exact_size(&file, 524288), Err(Error::Limit.into()));
    assert_eq!(s.remaining, 8192);
    assert_eq!(file.stream_position().unwrap(), 0);
    file.set_len(8192).unwrap();
    assert_eq!(s.read_exact_size(&file, 8192).unwrap().len(), 8192);
    assert_eq!(s.remaining, 0);
    assert_eq!(s.read_exact_size(&file, 1), Err(Error::Limit.into()));
    assert_eq!(file.stream_position().unwrap(), 8192);
    assert_eq!(s.charge(1), Err(Error::Limit.into()));
    println!("read budget=8192 rejected=524288 offset=0 accepted=8192 remaining=0");
}

#[test]
fn inflate_never_receives_output_space_beyond_the_shared_balance() {
    let token = Cancellation::new();
    for (n, balance, allowed) in [
        (524288, 8192, false),
        (8192, 8192, true),
        (8193, 8192, false),
        (FILE, FILE, true),
        (FILE + 1, FILE * 2, false),
        (1, 0, false),
    ] {
        let raw = compressed(n);
        let mut s = source(&token);
        s.charge(BUDGET - balance - raw.len()).unwrap();
        s.charge(raw.len()).unwrap();
        let data = s.inflate(&raw);
        if allowed {
            assert_eq!(data.unwrap(), vec![b'A'; n]);
        } else {
            assert_eq!(data, Err(Error::Limit.into()));
        }
        let produced = balance - s.remaining;
        assert_eq!(produced, n.min(balance).min(FILE));
        println!("inflate budget={balance} expanded={n} produced={produced} accepted={allowed}");
    }
}

#[test]
fn truncated_trailing_and_bad_checksum_are_invalid() {
    let token = Cancellation::new();
    let mut s = source(&token);
    let raw = compressed(2048);
    assert_eq!(s.inflate(&raw[..raw.len() - 1]), Err(Invalid));
    let mut extra = raw.clone();
    extra.push(1);
    assert_eq!(s.inflate(&extra), Err(Invalid));
    let mut wrong = raw;
    *wrong.last_mut().unwrap() ^= 1;
    assert_eq!(s.inflate(&wrong), Err(Invalid));
}

#[test]
fn cached_tree_rescans_cannot_skip_charging() {
    let token = Cancellation::new();
    let mut s = source(&token);
    let mut tree = b"100644 a\0".to_vec();
    tree.extend_from_slice(&[1; 20]);
    s.charge(BUDGET - tree.len() * 2).unwrap();
    let mut reader = Reader {
        dir: s.root.try_clone().unwrap(),
        commit: String::new(),
        head: [0; 32],
        index: [0; 32],
        staged: BTreeMap::new(),
        tree: "1".repeat(40),
        source: s,
        trees: BTreeMap::from([("1".repeat(40), tree)]),
    };
    assert!(reader.entry("a").unwrap().is_some());
    assert!(reader.entry("b").unwrap().is_none());
    assert_eq!(reader.source.remaining, 0);
    assert!(matches!(
        reader.entry("c"),
        Err(InspectError::Workspace(Error::Limit))
    ));
}

fn git(r: &Path, args: &[&str]) {
    let result = std::process::Command::new("/usr/bin/git")
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args([
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .current_dir(r)
        .status()
        .unwrap();
    assert!(result.success());
}
fn tracked_workspace() -> (tempfile::TempDir, Workspace) {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path();
    git(
        r,
        &[
            "init",
            "-q",
            "--template=",
            "--object-format=sha1",
            "--initial-branch=main",
        ],
    );
    std::fs::write(r.join("file"), "initial").unwrap();
    git(r, &["add", "file"]);
    git(r, &["commit", "-qm", "initial"]);
    let w = Workspace::open(
        r,
        vec![Grant {
            path: "file".into(),
            writable: true,
        }],
        Command {
            argv: vec!["/usr/bin/true".into()],
            timeout: Duration::from_secs(1),
        },
    )
    .unwrap();
    (dir, w)
}

#[test]
fn paired_samples_compare_metadata_bytes_but_working_file_identity() {
    let (dir, w) = tracked_workspace();
    let r = dir.path();
    let token = Cancellation::new();
    let before = GitSnapshot::capture(r, &w, &token).unwrap();
    let replace = |path: &str| {
        let src = r.join(path);
        let temp = r.join("replacement");
        let old = std::fs::metadata(&src).unwrap();
        std::fs::copy(&src, &temp).unwrap();
        std::fs::rename(&temp, &src).unwrap();
        assert_ne!(old.ino(), std::fs::metadata(src).unwrap().ino());
    };
    let id = before.commit();
    let object = format!(".git/objects/{}/{}", &id[..2], &id[2..]);
    for metadata in [".git/index", ".git/HEAD", ".git/refs/heads/main", &object] {
        let same = GitSnapshot::paired_sample(&w, &token, || replace(metadata)).unwrap();
        let diff = before.compare(&same).unwrap();
        assert!(!diff.head_changed && !diff.index_bytes_changed);
        let file = &diff.paths[0];
        assert!(
            !file.head_entry_changed && !file.staged_entry_changed && !file.working_entry_changed
        );
    }
    assert_eq!(
        GitSnapshot::paired_sample(&w, &token, || replace("file")).err(),
        Some(InspectError::Changed)
    );
    let after = GitSnapshot::capture(r, &w, &token).unwrap();
    assert_eq!(before.statuses().next(), after.statuses().next());
    assert!(before.compare(&after).unwrap().paths[0].working_entry_changed);
}

#[test]
fn only_the_first_symbolic_record_can_open_a_branch() {
    let mut opened = Vec::new();
    let result = resolve_head(b"ref: refs/heads/alias\n", |path| {
        opened.push(path.to_owned());
        Ok(b"ref: refs/heads/main\n".to_vec())
    });
    assert_eq!(result, Err(Unsupported));
    assert_eq!(opened, ["refs/heads/alias"]);
    let direct = "1".repeat(40);
    assert_eq!(
        resolve_head(format!("{direct}\n").as_bytes(), |_| panic!(
            "direct HEAD must not read a branch"
        )),
        Ok(direct)
    );
}

#[tokio::test]
async fn active_changes_cancel_and_directory_sync_failure_never_certify_a_write() {
    use std::fs;
    let (dir, mut w) = tracked_workspace();
    let r = dir.path();
    let token = Cancellation::new();
    let stopped = Cancellation::new();
    assert!(matches!(
        GitSnapshot::paired_sample(&w, &stopped, || stopped.cancel()),
        Err(InspectError::Workspace(Error::Cancelled))
    ));
    assert!(matches!(
        GitSnapshot::paired_sample(&w, &token, || fs::write(r.join("file"), "edited").unwrap()),
        Err(InspectError::Changed)
    ));
    assert!(matches!(
        GitSnapshot::paired_sample(&w, &token, || git(r, &["add", "file"])),
        Err(InspectError::Changed)
    ));
    let snapshot = || GitSnapshot::capture(r, &w, &token).unwrap();
    let before = snapshot();
    let plan = w
        .plan(Operation::Write {
            path: "file".into(),
            text: "new".into(),
        })
        .unwrap();
    assert_eq!(
        w.write(plan, &token, |_| Err(std::io::Error::other("sync")))
            .await,
        Err(Error::Unknown)
    );
    assert_eq!(w.read("file").unwrap(), "new");
    assert!(w.latest.get().is_none());
    assert_eq!(
        before.compare(&snapshot()).unwrap().paths[0].attribution,
        Attribution::Unattributed
    );
    // The public path must invalidate an existing successful witness even
    // when publication succeeds but the next directory sync does not.
    let next = |w: &Workspace| GitSnapshot::capture(r, w, &token).unwrap();
    let start = next(&w);
    let approve = |w: &Workspace, text: &str| {
        w.plan(Operation::Write {
            path: "file".into(),
            text: text.into(),
        })
        .unwrap()
    };
    let plan = approve(&w, "confirmed");
    assert!(matches!(
        w.execute(plan, &token).await,
        Ok(Effect::Written { .. })
    ));
    let confirmed = next(&w);
    assert_eq!(
        start.compare(&confirmed).unwrap().paths[0].attribution,
        Attribution::MatchesWrite
    );
    w.fail_parent_sync = true;
    let plan = approve(&w, "uncertain");
    assert_eq!(w.execute(plan, &token).await, Err(Error::Unknown));
    assert_eq!(w.read("file").unwrap(), "uncertain");
    assert!(w.latest.get().is_none());
    for base in [start, confirmed] {
        assert_eq!(
            base.compare(&next(&w)).unwrap().paths[0].attribution,
            Attribution::Unattributed
        );
    }
    w.fail_parent_sync = false;
    let new_start = next(&w);
    let plan = approve(&w, "new intent");
    assert!(matches!(
        w.execute(plan, &token).await,
        Ok(Effect::Written { .. })
    ));
    assert_eq!(
        new_start.compare(&next(&w)).unwrap().paths[0].attribution,
        Attribution::MatchesWrite
    );
}

#[test]
fn metadata_length_change_during_read_fails_the_whole_observation() {
    let token = Cancellation::new();
    let mut s = source(&token);
    for new_size in [1, 17, (FILE + 1) as u64] {
        let named = tempfile::NamedTempFile::new().unwrap();
        let mut file = named.as_file();
        file.set_len(16).unwrap();
        let result = s.stable_file(file, || file.set_len(new_size).unwrap());
        assert_eq!(result, Err(InspectError::Changed));
        assert_eq!(file.stream_position().unwrap(), new_size.min(16));
    }
}

#[test]
fn replacing_git_directory_during_sample_and_cancelling_a_scan_are_detectable() {
    let token = Cancellation::new();
    let dir = tempfile::tempdir().unwrap();
    let root = File::open(dir.path()).unwrap();
    let path = dir.path().join(".git");
    std::fs::create_dir(&path).unwrap();
    let reader = Reader {
        dir: File::open(&path).unwrap(),
        commit: String::new(),
        head: [0; 32],
        index: [0; 32],
        staged: BTreeMap::new(),
        tree: "1".repeat(40),
        source: source(&token),
        trees: BTreeMap::new(),
    };
    reader.confirm(&root).unwrap();
    std::fs::rename(&path, dir.path().join("old")).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert_eq!(reader.confirm(&root), Err(InspectError::Changed));
    token.cancel();
    assert_eq!(
        tree_entry(b"100644 name\0", b"name", &token),
        Err(Error::Cancelled.into())
    );
}
