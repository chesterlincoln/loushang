// 只替换绝对目录的位置。真实 openat2、statat、授权、逐层观察和使用前复核不变。
use super::*;
use std::{fs, os::unix::fs::symlink};

fn input(cwd: &str) -> Input<'_> {
    Input {
        cwd: Path::new(cwd),
        boundary: None,
        user_home: Path::new("/user"),
        platform_home: None,
        temporary: &[],
        resources: &[],
    }
}
fn allow(_: Check<'_>) -> Result<(), Stop> {
    Ok(())
}

#[test]
fn non_git_checks_every_ancestor_but_only_uses_cwd() {
    let fs = tempfile::tempdir().unwrap();
    let base = fs.path();
    fs::create_dir_all(base.join("top/child")).unwrap();
    let open = |dir: &Path| open_dir(&base.join(dir.strip_prefix("/").unwrap()));
    let mut checks = vec![];
    let l = Layout::resolve_with(
        input("/top/child"),
        &mut |q| {
            match q {
                Check::Inspect { git, distance, .. } => {
                    assert!(git);
                    checks.push(distance);
                }
                Check::Legacy { distance, .. } => assert_eq!(distance, 0),
                Check::Continue => (),
                _ => panic!(),
            }
            Ok(())
        },
        &open,
    )
    .unwrap();
    assert_eq!(checks, [0, 1, 2, 0]);
    assert_eq!(l.end(), End::Cwd);
    assert_eq!(l.project(), Path::new("/top/child"));
    assert_eq!(l.sites().len(), 4);
    for (site, path) in l.sites().iter().zip([
        "/top/child/.agents/skills",
        "/top/child/.loushang/skills",
        "/user/.agents/skills",
        "/user/.loushang/skills",
    ]) {
        assert_eq!(site.path, Path::new(path));
    }
    l.verify(&mut allow, &open).unwrap();
    fs::create_dir(base.join(".git")).unwrap();
    assert_eq!(l.verify(&mut allow, &open), Err(Error::Changed(2)));
    let changed = Layout::resolve_with(input("/top/child"), &mut allow, &open).unwrap();
    assert_eq!(changed.project(), Path::new("/"));
    assert_eq!(changed.end(), End::Git(Marker::Directory));
}

#[test]
fn root_and_unavailable_parent_are_not_confused() {
    let fs = tempfile::tempdir().unwrap();
    let base = fs.path();
    fs::create_dir_all(base.join("top/child")).unwrap();
    let open = |dir: &Path| open_dir(&base.join(dir.strip_prefix("/").unwrap()));
    let l = Layout::resolve_with(input("/"), &mut allow, &open).unwrap();
    assert_eq!(l.end(), End::Cwd);
    assert_eq!(l.project(), Path::new("/"));
    assert_eq!(l.sites()[0].path, Path::new("/.agents/skills"));
    let denied = |dir: &Path| {
        if dir == Path::new("/top") {
            Err(ErrorKind::PermissionDenied.into())
        } else {
            open(dir)
        }
    };
    let child = input("/top/child");
    let failure = Some(Error::Metadata(1, ErrorKind::PermissionDenied));
    assert_eq!(
        Layout::resolve_with(child, &mut allow, &denied).err(),
        failure
    );
    let l = Layout::resolve_with(child, &mut allow, &open).unwrap();
    assert_eq!(l.verify(&mut allow, &denied).err(), failure);
    fs::rename(base.join("top"), base.join("saved")).unwrap();
    symlink("saved", base.join("top")).unwrap();
    assert!(matches!(
        l.verify(&mut allow, &open),
        Err(Error::Metadata(0, _))
    ));
}
