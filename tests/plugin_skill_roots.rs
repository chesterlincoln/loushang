use loushang::harness::plugins::{
    instances::Error as Runtime,
    resources::{
        Action, Kind as Resource, Package,
        skills::{
            Coverage, Error as Discovery, Fault, Library, Limit, Policy, Rank, State, Stop,
            roots::*,
        },
    },
};
use std::{fs, os::unix::fs::symlink, path::Path};

const RAW: &[u8] = include_bytes!("../data/skills/SKILL.md");
const BASE: &[u8] = include_bytes!("../data/resources/base.json");
fn input<'a>(cwd: &'a Path, home: &'a Path) -> Input<'a> {
    Input {
        cwd,
        boundary: Some(cwd),
        user_home: home,
        platform_home: None,
        resources: &[],
        temporary: &[],
    }
}
fn allow(_: Check<'_>) -> Result<(), Stop> {
    Ok(())
}
fn write(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("SKILL.md"), RAW).unwrap();
}
#[test]
fn nearest_git_and_boundary_are_inclusive_and_respect_explicit_trust() {
    let tmp = tempfile::tempdir().unwrap();
    let outer = tmp.path();
    let git = outer.join("inner");
    let host = git.join("area");
    let cwd = host.join("here");
    let home = outer.join("user");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir(outer.join(".git")).unwrap();
    fs::create_dir(git.join(".git")).unwrap();
    for boundary in [None, Some(outer)] {
        let mut trust = 0;
        let l = Layout::resolve(
            Input {
                boundary,
                ..input(&cwd, &home)
            },
            |c| {
                match c {
                    Check::Trust { dir, marker } => {
                        assert_eq!(dir, git);
                        assert_eq!(marker, Marker::Directory);
                        trust += 1;
                    }
                    Check::Inspect { dir, .. } => assert!(dir.starts_with(&git)),
                    _ => (),
                }
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(l.project(), git);
        assert_eq!(l.end(), End::Git(Marker::Directory));
        assert_eq!(trust, 1);
        assert_eq!(l.sites().len(), 8);
        for (i, dir) in [&cwd, &host, &git].iter().enumerate() {
            let pair = &l.sites()[2 * i..2 * i + 2];
            assert_eq!(pair[0].path, dir.join(".agents/skills"));
            assert_eq!(pair[1].path, dir.join(".loushang/skills"));
            assert!(
                pair.iter()
                    .all(|s| s.rank == Rank::Project(i as u16) && !s.required)
            );
        }
    }
    let l = Layout::resolve(
        Input {
            boundary: Some(&host),
            ..input(&cwd, &home)
        },
        |c| {
            if let Check::Inspect { dir, git, .. } = c {
                assert!(dir.starts_with(&host));
                assert_eq!(git, dir != host);
            }
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(l.end(), End::Explicit);
    assert_eq!(l.project(), host);
    assert_eq!(l.sites().len(), 6);
}
#[test]
fn explicit_boundary_includes_parent_even_without_git() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = &tmp.path().join("here");
    fs::create_dir(cwd).unwrap();
    let home = tmp.path().join("user");
    let l = Layout::resolve(
        Input {
            boundary: Some(tmp.path()),
            ..input(cwd, &home)
        },
        allow,
    )
    .unwrap();
    assert_eq!(l.sites().len(), 6);
    assert_eq!(l.end(), End::Explicit);
    assert!(!home.exists());
}
#[test]
fn file_marker_requires_host_attestation_and_does_not_follow_gitdir() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let work = tmp.path().join("work");
    let cwd = work.join("child");
    fs::create_dir_all(&cwd).unwrap();
    let marker = work.join(".git");
    fs::write(&marker, "gitdir: ../outside/.git/worktrees/linked\n").unwrap();
    let i = Input {
        boundary: Some(tmp.path()),
        ..input(&cwd, &home)
    };
    let denied = Layout::resolve(i, |q| {
        if matches!(q, Check::Trust { .. }) {
            Err(Stop::Denied)
        } else {
            Ok(())
        }
    });
    assert_eq!(denied.err(), Some(Error::Stopped(Stop::Denied)));
    let l = Layout::resolve(i, allow).unwrap();
    assert_eq!(l.end(), End::Git(Marker::File));
    assert_eq!(l.project(), work);
    assert!(
        l.sites()
            .iter()
            .all(|s| !s.path.starts_with(tmp.path().join("outside")))
    );
    let lib = Library::new().unwrap();
    assert_eq!(
        l.discover(&lib, vec![], Policy::default(), |q| {
            if matches!(q, Check::Trust { .. }) {
                Err(Stop::Denied)
            } else {
                Ok(())
            }
        })
        .err(),
        Some(Error::Stopped(Stop::Denied))
    );
    fs::rename(&marker, work.join("saved")).unwrap();
    assert_eq!(
        l.discover(&lib, vec![], Policy::default(), allow).err(),
        Some(Error::Changed(1))
    );
    symlink(work.join("saved"), &marker).unwrap();
    assert_eq!(
        Layout::resolve(i, allow).err(),
        Some(Error::UnsafeMarker(1))
    );
}
#[test]
fn invalid_boundaries_sites_and_links_do_not_expand_scope() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("workspace");
    fs::create_dir(&cwd).unwrap();
    let i = input(&cwd, &home);
    assert_eq!(
        Layout::resolve(
            Input {
                boundary: Some(&home),
                ..i
            },
            |_| panic!()
        )
        .err(),
        Some(Error::Boundary)
    );
    for bad in [
        Path::new("relative"),
        Path::new("/x/../y"),
        Path::new("/./x"),
        Path::new("/bad\0"),
        Path::new("//x"),
    ] {
        assert_eq!(
            Layout::resolve(Input { cwd: bad, ..i }, |_| panic!()).err(),
            Some(Error::Invalid(Field::Cwd))
        );
    }
    let link = tmp.path().join("link");
    symlink(&cwd, &link).unwrap();
    assert!(matches!(
        Layout::resolve(input(&link, &home), allow),
        Err(Error::Metadata(0, _))
    ));
    let long = format!("/{}", "x".repeat(4094));
    assert_eq!(
        Layout::resolve(
            Input {
                platform_home: Some(Path::new(&long)),
                ..i
            },
            allow
        )
        .err(),
        Some(Error::Invalid(Field::Site(3)))
    );
    let overlap = home.join(".agents");
    assert_eq!(
        Layout::resolve(
            Input {
                resources: &[&overlap],
                ..i
            },
            allow
        )
        .err(),
        Some(Error::Overlap(2, 4))
    );
    let nested = home.join(".agents/skills/child");
    assert_eq!(
        Layout::resolve(
            Input {
                temporary: &[&nested],
                ..i
            },
            allow
        )
        .err(),
        Some(Error::Overlap(0, 3))
    );
}
#[test]
fn explicit_user_platform_defaults_and_temporary_scopes_share_one_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("workspace");
    fs::create_dir(&cwd).unwrap();
    let home = tmp.path().join("home");
    let platform = tmp.path().join("platform");
    let extra = tmp.path().join("extra");
    let temp = tmp.path().join("temp");
    for path in [
        home.join(".agents/skills"),
        platform.join("skills"),
        extra.join("skills"),
    ] {
        write(&path);
    }
    let i = Input {
        platform_home: Some(&platform),
        resources: &[&extra],
        ..input(&cwd, &home)
    };
    let l = Layout::resolve(i, allow).unwrap();
    let lib = Library::new().unwrap();
    assert_eq!(l.sites()[2].kind, Kind::UserShared);
    assert_eq!(l.sites()[3].kind, Kind::Platform);
    assert_eq!(l.sites()[4].kind, Kind::Configured(0));
    assert!(l.sites()[2..].iter().all(|s| s.rank == Rank::User));
    let p = l.discover(&lib, vec![], Policy::default(), allow).unwrap();
    assert_eq!(p.report().entries.len(), 3);
    assert!(
        p.report()
            .entries
            .iter()
            .all(|e| e.state == State::Conflict)
    );
    let l = Layout::resolve(
        Input {
            temporary: &[&temp],
            ..i
        },
        allow,
    )
    .unwrap();
    assert!(l.sites()[0].required);
    assert_eq!(
        l.discover(&lib, vec![], Policy::default(), allow).err(),
        Some(Error::Discovery(Discovery::Root(0, Fault::Missing)))
    );
    write(&temp);
    let p = l.discover(&lib, vec![], Policy::default(), allow).unwrap();
    let e = p
        .report()
        .entries
        .iter()
        .find(|e| e.state == State::Selected)
        .unwrap();
    assert_eq!(p.report().sources[e.owner].root, Some(0));
    assert_eq!(
        p.report()
            .entries
            .iter()
            .filter(|e| e.state == State::Shadowed)
            .count(),
        3
    );
}
#[test]
fn no_ancestor_settings_legacy_or_unrelated_resources_are_imported() {
    let tmp = tempfile::tempdir().unwrap();
    let parent = tmp.path();
    let cwd = parent.join("cwd");
    let home = parent.join("home");
    fs::create_dir(&cwd).unwrap();
    for p in [
        "skills",
        ".codex/skills",
        ".agents/prompts",
        ".loushang/extensions",
        "home/skills",
    ] {
        write(&parent.join(p));
    }
    fs::write(parent.join(".loushang/settings.json"), "[broken").unwrap();
    symlink(parent.join("skills"), parent.join("skills/loop")).unwrap();
    let i = Input {
        boundary: Some(parent),
        ..input(&cwd, &home)
    };
    let l = Layout::resolve(i, allow).unwrap();
    assert_eq!(l.migrations(), [1]);
    assert!(MIGRATION.contains(".agents/skills") && MIGRATION.contains(".loushang/skills"));
    let p = l
        .discover(&Library::new().unwrap(), vec![], Policy::default(), allow)
        .unwrap();
    assert!(p.report().entries.is_empty());
    assert_eq!(p.report().bytes_seen, 0);
    assert_eq!(fs::read(parent.join("skills/SKILL.md")).unwrap(), RAW);
    assert!(!parent.join(".agents/skills").exists());
    fs::create_dir(cwd.join("skills")).unwrap();
    assert_eq!(
        l.discover(&Library::new().unwrap(), vec![], Policy::default(), allow)
            .err(),
        Some(Error::Changed(0))
    );
}
#[test]
fn all_approvals_precede_scanning_and_denial_cannot_create_a_lower_winner() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("user");
    let cwd = tmp.path().join("project");
    write(&cwd.join(".agents/skills"));
    fs::write(cwd.join(".agents/skills/SKILL.md"), b"broken").unwrap();
    write(&home.join(".loushang/skills"));
    let layout = Layout::resolve(input(&cwd, &home), allow).unwrap();
    let lib = Library::new().unwrap();
    for denied in 0..4 {
        let mut read = vec![];
        let res = layout.discover(&lib, vec![], Policy::default(), |c| {
            if let Check::Read { index, site } = c {
                assert_eq!(site.path, layout.sites()[index].path);
                read.push(index);
                if denied == index {
                    return Err(Stop::Denied);
                }
            }
            Ok(())
        });
        assert_eq!(read, (0..=denied).collect::<Vec<_>>());
        assert_eq!(res.err(), Some(Error::Stopped(Stop::Denied)));
    }
    assert_eq!(
        layout
            .discover(&lib, vec![], Policy::default(), allow)
            .err(),
        Some(Error::Discovery(Discovery::Root(0, Fault::Invalid)))
    );
    assert!(lib.report().is_none());
}
#[test]
fn cancelled_or_changed_boundary_fails_before_use_without_exposing_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("secret-folder");
    fs::create_dir(&cwd).unwrap();
    let home = tmp.path().join("user");
    let i = Input {
        boundary: Some(tmp.path()),
        ..input(&cwd, &home)
    };
    for why in [Stop::Cancelled, Stop::Denied, Stop::Deadline] {
        for stage in 0..3 {
            let err = Layout::resolve(i, |q| {
                if matches!(
                    (q, stage),
                    (Check::Inspect { .. }, 0) | (Check::Legacy { .. }, 1) | (Check::Continue, 2)
                ) {
                    Err(why)
                } else {
                    Ok(())
                }
            })
            .err();
            assert_eq!(err, Some(Error::Stopped(why)));
        }
    }
    let layout = Layout::resolve(i, allow).unwrap();
    fs::create_dir(cwd.join(".git")).unwrap();
    let err = layout
        .discover(&Library::new().unwrap(), vec![], Policy::default(), allow)
        .err()
        .unwrap();
    assert_eq!(err, Error::Changed(0));
    assert!(!format!("{err:?} {err}").contains("secret-folder"));
    let layout = Layout::resolve(i, allow).unwrap();
    fs::rename(&cwd, tmp.path().join("old")).unwrap();
    fs::create_dir(&cwd).unwrap();
    assert_eq!(
        layout
            .discover(&Library::new().unwrap(), vec![], Policy::default(), allow)
            .err(),
        Some(Error::Changed(0))
    );
}
#[test]
fn complete_and_partial_use_original_approval_and_expire_on_replacement() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("user");
    let cwd = tmp.path().join("project");
    write(&cwd.join(".agents/skills"));
    write(&home.join(".agents/skills"));
    let l = Layout::resolve(input(&cwd, &home), allow).unwrap();
    let mut lib = Library::new().unwrap();
    let partial = Policy {
        entries: 1,
        ..Policy::default()
    };
    let mut old = None;
    for policy in [partial, Policy::default()] {
        let stock = || Package::builtin("room", BASE).unwrap();
        let p = l.discover(&lib, vec![stock()], policy, allow).unwrap();
        let r = p.report();
        assert_eq!(r.roots.len(), 4);
        if old.is_none() {
            assert!(!r.complete);
            assert_eq!(r.barrier, Some(Rank::User));
            assert_eq!(r.roots[2].coverage, Coverage::Incomplete(Limit::Entries));
            assert_eq!(r.roots[3].coverage, Coverage::Skipped);
            assert!(
                r.entries
                    .iter()
                    .any(|e| e.name == "locate" && e.state == State::Suppressed)
            );
        } else {
            assert!(r.complete);
        }
        let s = &r.sources[0];
        assert_eq!(s.root, Some(0));
        let b = stock();
        let grants = vec![
            p.grant(&s.source, &s.revision, &[Resource::Skill]).unwrap(),
            p.grant(
                &b.info().source,
                &b.info().revision,
                &[Resource::Prompt, Resource::Skill],
            )
            .unwrap(),
        ];
        lib.replace(p, grants, |_, _| Ok(())).unwrap();
        if let Some(ticket) = old.take() {
            assert_eq!(
                lib.load(&ticket, Action::Preview, |_| panic!()).err(),
                Some(Runtime::Stale)
            );
        }
        let t = lib.bind(Resource::Skill, "cite-source").unwrap();
        assert!(
            lib.load(&t, Action::Preview, |r| {
                assert_eq!(r.origin.root, Some(0));
                Ok(())
            })
            .unwrap()
            .text()
            .starts_with("核对书名")
        );
        old = Some(t);
    }
    assert!(matches!(
        l.discover(&lib, vec![], partial, allow),
        Err(Error::Discovery(Discovery::Incomplete { index: 2, .. }))
    ));
    assert!(lib.load(&old.unwrap(), Action::Preview, |_| Ok(())).is_ok());
}
#[test]
fn root_limit_does_not_truncate_ancestor_groups() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("user");
    for n in [30, 31] {
        let cwd = tmp.path().join("a/".repeat(n).trim_end_matches('/'));
        fs::create_dir_all(&cwd).unwrap();
        let r = Layout::resolve(
            Input {
                boundary: Some(tmp.path()),
                ..input(&cwd, &home)
            },
            allow,
        );
        if n == 30 {
            assert_eq!(r.unwrap().sites().len(), 64);
        } else {
            assert_eq!(r.err(), Some(Error::TooMany));
        }
    }
}
#[test]
fn cumulative_relative_path_beyond_linux_open_limit_fails_closed() {
    use rustix::fs::{Mode, OFlags, mkdirat, openat};
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("project");
    let home = tmp.path().join("user");
    let root = cwd.join(".agents/skills");
    fs::create_dir_all(&root).unwrap();
    let mut dir = std::os::fd::OwnedFd::from(fs::File::open(&root).unwrap());
    let component = "z".repeat(255);
    for _ in 0..17 {
        mkdirat(&dir, component.as_str(), Mode::RWXU).unwrap();
        dir = openat(
            &dir,
            component.as_str(),
            OFlags::RDONLY | OFlags::DIRECTORY,
            Mode::empty(),
        )
        .unwrap();
    }
    let layout = Layout::resolve(input(&cwd, &home), allow).unwrap();
    let lib = Library::new().unwrap();
    let scan = |depth| {
        layout.discover(
            &lib,
            vec![],
            Policy {
                depth,
                ..Policy::default()
            },
            allow,
        )
    };
    assert!(scan(6).unwrap().report().complete);
    assert!(matches!(
        scan(17),
        Err(Error::Discovery(Discovery::Root(0, Fault::Io(_))))
    ));
    assert!(lib.report().is_none());
    drop(dir);
    tmp.close().unwrap();
}
#[test]
fn repeated_attempts_recheck_each_root_and_do_not_reuse_an_old_approval() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path().join("cwd");
    let home = temp.path().join("user");
    write(&cwd.join(".agents/skills"));
    let layout = Layout::resolve(input(&cwd, &home), allow).unwrap();
    let library = Library::new().unwrap();
    let _first = layout
        .discover(&library, vec![], Policy::default(), allow)
        .unwrap();
    for reason in [Stop::Deadline, Stop::Cancelled, Stop::Denied] {
        let result = layout.discover(&library, vec![], Policy::default(), |q| {
            if matches!(q, Check::Read { index: 1, .. }) {
                return Err(reason);
            }
            Ok(())
        });
        assert_eq!(result.err(), Some(Error::Stopped(reason)));
        let scan = layout.discover(&library, vec![], Policy::default(), |q| {
            if matches!(q, Check::Continue) {
                return Err(reason);
            }
            Ok(())
        });
        assert_eq!(
            scan.err(),
            Some(Error::Discovery(Discovery::Stopped(reason)))
        );
    }
    assert!(library.report().is_none());
}
#[test]
fn ordinary_or_linked_legacy_entries_do_not_count_as_old_directories() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path().join("cwd");
    let home = temp.path().join("user");
    fs::create_dir(&cwd).unwrap();
    let old = cwd.join("skills");
    fs::write(&old, b"ordinary").unwrap();
    assert!(
        Layout::resolve(input(&cwd, &home), allow)
            .unwrap()
            .migrations()
            .is_empty()
    );
    fs::remove_file(&old).unwrap();
    symlink(temp.path(), &old).unwrap();
    let l = Layout::resolve(input(&cwd, &home), allow).unwrap();
    assert!(l.migrations().is_empty());
    let plan = l
        .discover(&Library::new().unwrap(), vec![], Policy::default(), allow)
        .unwrap();
    assert!(plan.report().entries.is_empty());
    assert_eq!(plan.report().entries_seen, 0);
}

#[test]
fn discovery_preserves_safe_cause() {
    use std::error::Error as _;
    let error = Error::Discovery(Discovery::Configuration);
    assert_eq!(
        error.source().unwrap().downcast_ref(),
        Some(&Discovery::Configuration)
    );
    assert!(Error::Boundary.source().is_none());
}
#[test]
fn one_location_can_require_distinct_migration_and_read_permissions() {
    let tmp = tempfile::tempdir().unwrap();
    let repo = tmp.path().join("repo");
    let home = tmp.path().join("home");
    let cwd = repo.join(".agents");
    let old = cwd.join("skills");
    write(&old);
    for (boundary, resources, temporary, kind, index) in [
        (&repo, vec![], vec![], Kind::ProjectShared, 2),
        (&cwd, vec![cwd.as_path()], vec![], Kind::Configured(0), 4),
        (&cwd, vec![], vec![old.as_path()], Kind::Temporary(0), 0),
    ] {
        let i = Input {
            boundary: Some(boundary),
            resources: &resources,
            temporary: &temporary,
            ..input(&cwd, &home)
        };
        let deny_legacy = |q: Check<'_>| match q {
            Check::Legacy { dir, .. } if dir == cwd => Err(Stop::Denied),
            _ => Ok(()),
        };
        assert_eq!(
            Layout::resolve(i, deny_legacy).err(),
            Some(Error::Stopped(Stop::Denied))
        );
        let layout = Layout::resolve(i, allow).unwrap();
        assert_eq!(layout.migrations(), &[0]);
        let site = &layout.sites()[index];
        assert_eq!(site.kind, kind);
        assert_eq!(site.path, old);
        let lib = Library::new().unwrap();
        for legacy in [false, true] {
            let refused = layout.discover(&lib, vec![], Policy::default(), |q| match q {
                Check::Read { site, .. } if !legacy && site.path == old => Err(Stop::Denied),
                other if legacy => deny_legacy(other),
                _ => Ok(()),
            });
            assert_eq!(refused.err(), Some(Error::Stopped(Stop::Denied)));
        }
        let plan = layout
            .discover(&lib, vec![], Policy::default(), allow)
            .unwrap();
        assert_eq!(plan.report().sources[0].root, Some(index));
    }
    assert!(MIGRATION.contains("本层默认") && MIGRATION.contains("本次根清单"));
}

#[test]
fn project_equal_to_home_is_ambiguous_even_before_roots_exist() {
    let tmp = tempfile::tempdir().unwrap();
    assert_eq!(
        Layout::resolve(input(tmp.path(), tmp.path()), allow).err(),
        Some(Error::Overlap(0, 2))
    );
}

#[test]
fn os_paths_and_configured_order_survive_discovery() {
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp
        .path()
        .join(std::ffi::OsStr::from_bytes(b"project-\xff"));
    let home = tmp.path().join("home");
    let first = tmp.path().join("z");
    let last = tmp.path().join("a");
    write(&cwd.join(".agents/skills"));
    let layout = Layout::resolve(
        Input {
            resources: &[&first, &last],
            ..input(&cwd, &home)
        },
        allow,
    )
    .unwrap();
    assert_eq!(layout.project(), cwd);
    for (i, dir) in [first, last].iter().enumerate() {
        let site = &layout.sites()[4 + i];
        assert_eq!(site.kind, Kind::Configured(i));
        assert_eq!(site.path, dir.join("skills"));
    }
    let plan = layout
        .discover(&Library::new().unwrap(), vec![], Policy::default(), allow)
        .unwrap();
    assert_eq!(plan.report().sources[0].root, Some(0));
}

#[test]
fn replacement_and_unsafe_markers_never_gain_trust() {
    use rustix::fs::{CWD, Mode, mkfifoat};
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("work");
    let home = tmp.path().join("home");
    fs::create_dir(&cwd).unwrap();
    let marker = cwd.join(".git");
    fs::write(&marker, b"first").unwrap();
    let i = Input {
        boundary: Some(tmp.path()),
        ..input(&cwd, &home)
    };
    let layout = Layout::resolve(i, allow).unwrap();
    fs::rename(&marker, cwd.join("saved")).unwrap();
    fs::write(&marker, b"first").unwrap();
    let lib = Library::new().unwrap();
    assert_eq!(
        layout
            .discover(&lib, vec![], Policy::default(), allow)
            .err(),
        Some(Error::Changed(0))
    );
    let current = Layout::resolve(i, allow).unwrap();
    fs::write(&marker, b"second").unwrap();
    assert_eq!(
        current
            .discover(&lib, vec![], Policy::default(), allow)
            .err(),
        Some(Error::Changed(0))
    );
    fs::hard_link(&marker, cwd.join("linked")).unwrap();
    assert_eq!(
        Layout::resolve(i, allow).err(),
        Some(Error::UnsafeMarker(0))
    );
    fs::remove_file(&marker).unwrap();
    mkfifoat(CWD, &marker, Mode::RUSR).unwrap();
    assert_eq!(
        Layout::resolve(i, allow).err(),
        Some(Error::UnsafeMarker(0))
    );
    assert_eq!(
        Layout::resolve(input(&cwd, &home), allow).unwrap().end(),
        End::Explicit
    );
}

#[test]
fn every_temporary_root_must_finish_within_the_same_budget() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("project");
    let home = tmp.path().join("user");
    let a = tmp.path().join("first");
    let b = tmp.path().join("second");
    fs::create_dir(&cwd).unwrap();
    write(&a);
    fs::create_dir(&b).unwrap();
    fs::write(b.join("notes.txt"), []).unwrap();
    let l = Layout::resolve(
        Input {
            temporary: &[&a, &b],
            ..input(&cwd, &home)
        },
        allow,
    )
    .unwrap();
    let lib = Library::new().unwrap();
    let discover = |entries| {
        l.discover(
            &lib,
            vec![],
            Policy {
                entries,
                ..Policy::default()
            },
            allow,
        )
    };
    assert_eq!(
        discover(1).err(),
        Some(Error::Discovery(Discovery::Incomplete {
            index: 1,
            limit: Limit::Entries,
        }))
    );
    assert!(lib.report().is_none());
    let plan = discover(2).unwrap();
    assert!(plan.report().complete);
    for i in 0..2 {
        assert_eq!(l.sites()[i].kind, Kind::Temporary(i));
        assert!(plan.report().roots[i].required);
        assert_eq!(plan.report().roots[i].coverage, Coverage::Complete);
    }
    assert_eq!(plan.report().sources[0].root, Some(0));
}

#[test]
fn component_limit_is_checked_by_the_filesystem_only_after_approval() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("project");
    let home = tmp.path().join("user");
    let root = tmp.path().join("x".repeat(256));
    fs::create_dir(&cwd).unwrap();
    let layout = Layout::resolve(
        Input {
            temporary: &[&root],
            ..input(&cwd, &home)
        },
        allow,
    )
    .unwrap();
    let lib = Library::new().unwrap();
    let denied = layout.discover(&lib, vec![], Policy::default(), |_| Err(Stop::Denied));
    assert_eq!(denied.err(), Some(Error::Stopped(Stop::Denied)));
    // 支持超长组件的文件系统会将该必需根报告为缺席。
    let expected = match root.symlink_metadata().unwrap_err().kind() {
        std::io::ErrorKind::NotFound => Fault::Missing,
        kind => Fault::Io(kind),
    };
    let result = layout.discover(&lib, vec![], Policy::default(), allow);
    assert_eq!(
        result.err(),
        Some(Error::Discovery(Discovery::Root(0, expected)))
    );
    assert!(lib.report().is_none());
}
