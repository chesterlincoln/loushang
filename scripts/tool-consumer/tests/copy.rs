#[path = "../recipient.rs"]
mod host;
use host::{Host, Result};
use loushang::{
    harness::{SessionSnapshot, discovery::Grant},
    production::transcript::{
        Disclosure,
        Format::{self, *},
        Purpose,
        SaveError::*,
        prepare,
    },
};
use std::{
    cell::Cell,
    fs::{self, File},
    os::unix::fs::MetadataExt,
};

fn recorded(text: &str) -> Result<Host> {
    let h = Host::new()?;
    h.record(text)?;
    Ok(h)
}

#[test]
fn both_views_keep_uncertainty_without_copying_source_text() -> Result<()> {
    let a = recorded("draft-secret")?;
    let b = recorded("a much longer PRIVATE INPUT")?;
    for format in [Html, JsonLines] {
        compare(&a, &b, format)?;
    }
    Ok(())
}

fn compare(a: &Host, b: &Host, format: Format) -> Result<()> {
    let dir = a.folder()?;
    let other = b.folder()?;
    let draft = prepare(&a.view()?, format, &dir, a)?;
    let copy = prepare(&b.view()?, format, &other, b)?;
    assert_eq!(draft.text(), copy.text());
    assert!(!draft.text().contains("draft-secret"));
    assert_eq!(draft.revision(), 5);
    check_state(draft.text(), format)?;
    a.release.set(Some(format));
    assert_eq!(draft.publish(&b.view()?), Err(Stale));
    assert!(!a.out.path().join(copy.name()).exists());
    Ok(())
}

fn check_state(text: &str, format: Format) -> Result<()> {
    match format {
        JsonLines => {
            let rows: Vec<serde_json::Value> = text
                .lines()
                .map(serde_json::from_str)
                .collect::<std::result::Result<_, _>>()?;
            assert_eq!(rows.len(), 6);
            assert_eq!(rows[0]["state"], "unresolved");
            assert_eq!(rows[0]["authoritative"], false);
            assert!(
                rows[0]["omitted"]
                    .as_array()
                    .unwrap()
                    .contains(&"messages".into())
            );
            assert_eq!(rows[4]["event"], "approved");
            assert_eq!(rows[5]["event"], "interrupted");
        }
        Html => {
            assert_eq!(text.matches("<li>").count(), 5);
            assert!(text.contains("结果未知") && text.contains("已省略"));
            assert!(text.contains("批准 #3") && text.contains("中断"));
        }
    }
    Ok(())
}

#[test]
fn saves_only_confirmed_bytes_without_replacing_prior_copy() -> Result<()> {
    for (format, name) in [(Html, "activity.html"), (JsonLines, "activity.jsonl")] {
        let host = recorded("not included")?;
        let folder = host.folder()?;
        let request = || prepare(&host.view().unwrap(), format, &folder, &host);
        let draft = request()?;
        assert_eq!(draft.name(), name);
        let expected = draft.text().as_bytes().to_vec();
        assert_eq!(host.out.path().read_dir()?.count(), 0);
        host.release.set(Some(format));
        draft.publish(&host.view()?)?;
        let file = host.out.path().join(name);
        assert_eq!(file.metadata()?.mode() & 0o7777, 0o600);
        assert_eq!(fs::read(&file)?, expected);
        fs::write(&file, b"other")?;
        assert_eq!(request()?.publish(&host.view()?), Err(Occupied));
        assert_eq!(fs::read(file)?, b"other");
        assert_eq!(host.out.path().read_dir()?.count(), 1);
    }
    Ok(())
}

struct Switching<'a> {
    host: &'a Host,
    generation: Cell<u64>,
    remaining: Cell<usize>,
}
impl Disclosure for Switching<'_> {
    fn allow(&self, v: &SessionSnapshot, f: Format, t: &File, p: Purpose) -> Option<Grant> {
        let mut grant = self.host.allow(v, f, t, p)?;
        grant.generation = self.generation.get();
        if p == Purpose::Publish {
            self.remaining.set(self.remaining.get().checked_sub(1)?);
        }
        Some(grant)
    }
}

#[test]
fn wrong_folder_generation_change_and_revocation_leave_nothing() -> Result<()> {
    let h = recorded("private")?;
    let other = Host::new()?;
    let current = h.view()?;
    assert!(matches!(
        prepare(&current, Html, &other.folder()?, &h),
        Err(Denied)
    ));
    let folder = h.folder()?;
    let host = Switching {
        host: &h,
        generation: Cell::new(1),
        remaining: Cell::new(2),
    };
    let request = || prepare(&current, Html, &folder, &host);
    drop(request()?);
    assert_eq!(request()?.publish(&current), Err(Denied));
    h.release.set(Some(Html));
    let stale = request()?;
    host.generation.set(3);
    assert_eq!(stale.publish(&current), Err(Denied));
    // 此次可写入未命名暂存文件，发布前第二次核实已失权。
    assert_eq!(request()?.publish(&current), Err(Denied));
    assert_eq!(host.remaining.get(), 0);
    assert_eq!(h.out.path().read_dir()?.count(), 0);
    assert_eq!(other.out.path().read_dir()?.count(), 0);
    Ok(())
}

#[test]
fn public_permissions_cancel_pending_confirmation() -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let host = recorded("private")?;
    let folder = host.folder()?;
    let view = host.view()?;
    let draft = prepare(&view, Html, &folder, &host)?;
    host.release.set(Some(Html));
    fs::set_permissions(host.out.path(), fs::Permissions::from_mode(0o750))?;
    assert_eq!(draft.publish(&view), Err(Denied));
    assert_eq!(host.out.path().read_dir()?.count(), 0);
    Ok(())
}

#[test]
fn an_open_folder_alone_cannot_authorize_a_save() -> Result<()> {
    let host = recorded("private")?;
    let archive = Host::new()?;
    let old = archive.out.path().join("old");
    let path = host.out.path();
    let folder = host.folder()?;
    let view = host.view()?;
    let confirmed = prepare(&view, JsonLines, &folder, &host)?;
    host.release.set(Some(JsonLines));
    replace_folder(path, &old)?;
    assert_eq!(confirmed.publish(&view), Err(Denied));
    assert_eq!(old.read_dir()?.count(), 0);
    assert_eq!(path.read_dir()?.count(), 0);
    Ok(())
}

fn replace_folder(path: &std::path::Path, old: &std::path::Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::rename(path, old)?;
    fs::create_dir(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

#[test]
fn confirmation_never_moves_to_another_preview() -> Result<()> {
    let host = recorded("sensitive")?;
    let target = host.folder()?;
    let view = host.view()?;
    let html = prepare(&view, Html, &target, &host)?;
    let lines = prepare(&view, JsonLines, &target, &host)?;
    host.release.set(Some(JsonLines));
    assert_eq!(html.publish(&view), Err(Denied));
    lines.publish(&view)?;
    assert_eq!(host.out.path().read_dir()?.count(), 1);
    assert!(host.out.path().join("activity.jsonl").is_file());
    Ok(())
}
