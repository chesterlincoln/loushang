use loushang::harness::plugins::{
    Error as PluginError,
    assembly::{self, Grant, Reject},
    instances::{Error as Runtime, Phase},
    manifest::{Directory, Source},
    resources::{Action, Kind, Package, skills::*},
};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
const BASE: &[u8] = include_bytes!("../data/resources/base.json");
const NATIVE: &[u8] = include_bytes!("../data/skills/SKILL.md");

fn put(root: &Path, relative: &str, name: &str, text: &str) {
    let p = root.join(relative);
    fs::create_dir_all(&p).unwrap();
    fs::write(
        p.join("SKILL.md"),
        format!("---\nname: {name}\ndescription: test\n---\n{text}"),
    )
    .unwrap();
}
fn root(path: &Path, rank: Rank) -> Root<'_> {
    Root {
        path,
        rank,
        required: false,
    }
}
fn base() -> Package {
    Package::builtin("room", BASE).unwrap()
}
fn grants(p: &Plan) -> Vec<Grant> {
    p.report()
        .sources
        .iter()
        .filter(|s| s.admit)
        .map(|s| {
            let kinds = if s.root.is_some() || s.revision.id == "peer" {
                &[Kind::Skill][..]
            } else {
                &[Kind::Prompt, Kind::Skill]
            };
            p.grant(&s.source, &s.revision, kinds).unwrap()
        })
        .collect()
}
fn accept(l: &mut Library, p: Plan) {
    let approvals = grants(&p);
    let mut seen = vec![];
    l.replace(p, approvals, |phase, _| {
        seen.push(phase);
        Ok(())
    })
    .unwrap();
    assert_eq!(seen, [Phase::Start, Phase::Commit]);
}
fn read(l: &mut Library, name: &str) -> String {
    let t = l.bind(Kind::Skill, name).unwrap();
    l.load(&t, Action::Preview, |_| Ok(()))
        .unwrap()
        .text()
        .to_owned()
}
#[test]
fn native_and_both_package_origins_share_one_generation_but_permission_is_per_request() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("skills");
    fs::create_dir_all(&path).unwrap();
    fs::write(path.join("SKILL.md"), NATIVE).unwrap();
    fs::write(
        tmp.path().join("peer.json"),
        include_bytes!("../data/resources/peer.json"),
    )
    .unwrap();
    let dir = Directory::open(tmp.path()).unwrap();
    let mut l = Library::new().unwrap();
    let p = l
        .discover(
            &[root(&path, Rank::User)],
            vec![base(), Package::local(&dir, "peer.json").unwrap()],
            Policy::default(),
            || Ok(()),
        )
        .unwrap();
    let r = p.report();
    assert!(r.complete);
    assert_eq!(r.entries.len(), 4);
    let e = r.entries.iter().find(|e| e.name == "cite-source").unwrap();
    assert!(e.manual_only);
    assert_eq!(e.description, "核实出版信息");
    assert_eq!(e.state, State::Selected);
    let source = &r.sources[e.owner];
    assert_eq!(source.root, Some(0));
    assert_eq!(source.relative.as_deref(), Some("SKILL.md"));
    assert!(matches!(&source.source,Source::Local{name,..} if name=="SKILL.md"));
    assert_eq!(
        source.revision.digest,
        format!("{:x}", Sha256::digest(NATIVE))
    );
    assert_eq!(
        p.grant(&source.source, &source.revision, &[Kind::Prompt])
            .err(),
        Some(assembly::Error::Denied)
    );
    let peer = r.sources.iter().find(|s| s.revision.id == "peer").unwrap();
    assert_eq!(
        p.grant(&peer.source, &peer.revision, &[Kind::Skill, Kind::Prompt])
            .err(),
        Some(assembly::Error::Denied)
    );
    let a = grants(&p);
    fs::write(path.join("SKILL.md"), b"changed").unwrap();
    l.replace(p, a, |_, r| {
        assert_eq!(r.entries.len(), 4);
        Ok(())
    })
    .unwrap();
    let generation = l.generation().to_owned();
    let t = l.bind(Kind::Skill, "cite-source").unwrap();
    let loaded = l
        .load(&t, Action::Preview, |r| {
            assert_eq!(r.generation, generation);
            assert_eq!(r.origin.root, Some(0));
            assert_eq!(r.entry.name, "cite-source");
            assert_eq!(r.action, Action::Preview);
            Ok(())
        })
        .unwrap();
    assert_eq!(loaded.text(), "核对书名和页码。\n缺失的页码单独标记。\n");
    assert_eq!(
        loaded.request().entry.digest,
        format!("{:x}", Sha256::digest(loaded.text()))
    );
    assert_eq!(
        l.load(&t, Action::PrepareInput, |_| Err(Reject::Product))
            .err(),
        Some(Runtime::Rejected(Reject::Product))
    );
    assert_eq!(read(&mut l, "dates"), "区分出版年和重印年。");
    assert_eq!(read(&mut l, "locate"), "定位版本和页码。");
}
#[test]
fn equal_rank_conflict_does_not_revive_lower_source_or_disable_unrelated_items() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    let user = tmp.path().join("user");
    put(&a, "x", "locate", "project a");
    put(&b, "y", "locate", "project b");
    put(&user, "z", "locate", "global");
    put(&user, "u", "unrelated", "available");
    let mut l = Library::new().unwrap();
    for roots in [
        [
            root(&user, Rank::User),
            root(&a, Rank::Project(0)),
            root(&b, Rank::Project(0)),
        ],
        [
            root(&b, Rank::Project(0)),
            root(&a, Rank::Project(0)),
            root(&user, Rank::User),
        ],
    ] {
        let p = l
            .discover(&roots, vec![base()], Policy::default(), || Ok(()))
            .unwrap();
        let entries = &p.report().entries;
        assert_eq!(
            entries
                .iter()
                .filter(|e| e.state == State::Conflict)
                .count(),
            2
        );
        assert_eq!(
            entries
                .iter()
                .filter(|e| e.state == State::Shadowed)
                .count(),
            2
        );
        accept(&mut l, p);
        assert_eq!(
            l.bind(Kind::Skill, "locate").err(),
            Some(PluginError::Inactive)
        );
        assert_eq!(read(&mut l, "unrelated"), "available");
    }
    let p = l
        .discover(
            &[root(&a, Rank::Project(1)), root(&b, Rank::Project(0))],
            vec![base()],
            Policy::default(),
            || Ok(()),
        )
        .unwrap();
    accept(&mut l, p);
    assert_eq!(read(&mut l, "locate"), "project b");
}
#[test]
fn partial_start_discards_scanned_prefix_and_blocks_peers_and_packages_but_not_prompts() {
    let tmp = tempfile::tempdir().unwrap();
    let high = tmp.path().join("a");
    let peer = tmp.path().join("b");
    let bad = tmp.path().join("c");
    let later = tmp.path().join("d");
    put(&high, "", "best", "yes");
    put(&peer, "", "peer", "no");
    put(&bad, "first", "partial", "no");
    put(&bad, "second", "late", "no");
    put(&later, "", "lower", "no");
    let roots = [
        root(&later, Rank::User),
        root(&high, Rank::Temporary),
        root(&peer, Rank::Project(0)),
        root(&bad, Rank::Project(0)),
    ];
    let policy = Policy {
        entries: 5,
        ..Policy::default()
    };
    let mut l = Library::new().unwrap();
    let p = l.discover(&roots, vec![base()], policy, || Ok(())).unwrap();
    let r = p.report();
    assert!(!r.complete);
    assert_eq!(r.barrier, Some(Rank::Project(0)));
    assert_eq!(r.entries_seen, 6);
    assert_eq!(r.roots[3].coverage, Coverage::Incomplete(Limit::Entries));
    assert_eq!(r.roots[0].coverage, Coverage::Skipped);
    assert!(
        !r.entries
            .iter()
            .any(|e| e.name == "partial" || e.name == "late")
    );
    assert_eq!(
        r.entries
            .iter()
            .filter(|e| e.state == State::Suppressed)
            .count(),
        2
    );
    accept(&mut l, p);
    assert_eq!(read(&mut l, "best"), "yes");
    for name in ["peer", "partial", "late", "locate", "lower"] {
        assert!(l.bind(Kind::Skill, name).is_err());
    }
    let t = l.bind(Kind::Prompt, "outline").unwrap();
    assert_eq!(
        l.load(&t, Action::Preview, |_| Ok(())).unwrap().text(),
        "按章节整理证据。"
    );
    let generation = l.generation().to_owned();
    assert!(matches!(
        l.discover(&roots, vec![], policy, || Ok(())),
        Err(Error::Incomplete { .. })
    ));
    assert_eq!(l.generation(), generation);
    assert_eq!(read(&mut l, "best"), "yes");
    l.revoke();
    assert!(matches!(
        l.discover(&roots, vec![], policy, || Ok(())),
        Err(Error::Incomplete { .. })
    ));
    let mut required = roots;
    required[0].required = true;
    assert!(
        Library::new()
            .unwrap()
            .discover(&required, vec![], policy, || Ok(()))
            .is_err()
    );
}
#[test]
fn depth_and_ignore_are_complete_policy_boundaries_and_skill_is_a_leaf() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    put(r, "a/b/c/d/e/f", "six", "included");
    put(r, "g/b/c/d/e/f/h", "seven", "excluded");
    put(r, "a/b/c/d/e/f/scripts", "nested", "excluded");
    put(r, ".hidden", "secret", "excluded");
    put(r, "node_modules", "deps", "excluded");
    for (i, file) in [".gitignore", ".ignore", ".fdignore"].iter().enumerate() {
        fs::write(r.join(file), format!("bad{i}*/\n")).unwrap();
        put(
            r,
            &format!("other/bad{i}dir"),
            &format!("bad{i}"),
            "excluded",
        );
    }
    fs::write(r.join("a/.ignore"), "keep/\n").unwrap();
    put(r, "a/keep", "ignored", "excluded");
    put(r, "sibling/keep", "sibling", "yes");
    let mut l = Library::new().unwrap();
    let p = l
        .discover(&[root(r, Rank::User)], vec![], Policy::default(), || Ok(()))
        .unwrap();
    assert!(p.report().complete);
    assert_eq!(p.report().entries.len(), 2);
    accept(&mut l, p);
    assert_eq!(read(&mut l, "six"), "included");
    assert_eq!(read(&mut l, "sibling"), "yes");
}
#[test]
fn bytes_and_ignore_comparisons_are_shared_and_bounded() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    let a = r.join("a");
    let b = r.join("b");
    put(&a, "", "a", "first");
    put(&b, "", "b", "second");
    let used = fs::metadata(a.join("SKILL.md")).unwrap().len() as usize;
    let l = Library::new().unwrap();
    let p = l
        .discover(
            &[root(&a, Rank::Temporary), root(&b, Rank::User)],
            vec![],
            Policy {
                bytes: used + 1,
                ..Policy::default()
            },
            || Ok(()),
        )
        .unwrap();
    assert_eq!(p.report().bytes_seen, used + 2);
    assert_eq!(
        p.report().roots[1].coverage,
        Coverage::Incomplete(Limit::Bytes)
    );
    fs::write(r.join(".ignore"), "other\n").unwrap();
    let p = l
        .discover(
            &[root(r, Rank::User)],
            vec![],
            Policy {
                matches: 1,
                ..Policy::default()
            },
            || Ok(()),
        )
        .unwrap();
    assert_eq!(
        p.report().roots[0].coverage,
        Coverage::Incomplete(Limit::Matches)
    );
    assert!(p.report().entries.is_empty());
}
#[test]
fn failures_do_not_mint_approvals_or_replace_original_handles() {
    let tmp = tempfile::tempdir().unwrap();
    let r = tmp.path();
    put(r, "", "read-notes", "initial");
    let mut l = Library::new().unwrap();
    let scan = |l: &Library| {
        l.discover(&[root(r, Rank::User)], vec![], Policy::default(), || Ok(()))
            .unwrap()
    };
    let p = scan(&l);
    accept(&mut l, p);
    let old = l.bind(Kind::Skill, "read-notes").unwrap();
    let mut other = Library::new().unwrap();
    let p = scan(&other);
    accept(&mut other, p);
    assert_eq!(
        other.load(&old, Action::Preview, |_| panic!()).err(),
        Some(Runtime::Stale)
    );
    put(r, "", "read-notes", "replacement");
    assert!(matches!(
        l.replace(scan(&l), vec![], |_, _| panic!()),
        Err(Runtime::Assembly(assembly::Error::Denied))
    ));
    let p = scan(&l);
    let a = grants(&p);
    assert!(
        l.replace(p, a, |phase, _| if phase == Phase::Commit {
            Err(Reject::Cancelled)
        } else {
            Ok(())
        })
        .is_err()
    );
    assert_eq!(
        l.load(&old, Action::Preview, |_| Ok(())).unwrap().text(),
        "initial"
    );
    let pending = scan(&l);
    let a = grants(&pending);
    let p = scan(&l);
    accept(&mut l, p);
    assert_eq!(
        l.load(&old, Action::Preview, |_| panic!()).err(),
        Some(Runtime::Stale)
    );
    assert_eq!(read(&mut l, "read-notes"), "replacement");
    l.revoke();
    assert!(l.report().is_none());
    assert_eq!(
        l.replace(pending, a, |_, _| panic!()),
        Err(Runtime::Assembly(assembly::Error::Stale))
    );
}
#[test]
fn invalid_documents_and_unsafe_files_abort_instead_of_falling_back() {
    let t = tempfile::tempdir().unwrap();
    let r = t.path();
    let l = Library::new().unwrap();
    let scan = || {
        l.discover(
            &[root(r, Rank::User)],
            vec![base()],
            Policy::default(),
            || Ok(()),
        )
    };
    let raw = std::str::from_utf8(NATIVE).unwrap();
    for bad in [
        raw.replace("name:", "execute: yes\nname:"),
        raw.replace("name:", "name: other\nname:"),
        raw.replace("true", "TRUE"),
        raw.replace("cite-source", "../outside"),
        raw.replace("核对书名和页码。", "\u{202e}"),
    ] {
        fs::write(r.join("SKILL.md"), bad).unwrap();
        assert!(scan().is_err());
    }
    fs::remove_file(r.join("SKILL.md")).unwrap();
    std::os::unix::fs::symlink("/dev/null", r.join("SKILL.md")).unwrap();
    assert!(scan().is_err());
    fs::remove_file(r.join("SKILL.md")).unwrap();
    fs::write(r.join("SKILL.md"), NATIVE).unwrap();
    fs::hard_link(r.join("SKILL.md"), r.join("other")).unwrap();
    assert!(scan().is_err());
    for why in [Stop::Cancelled, Stop::Denied, Stop::Deadline] {
        assert!(
            matches!(l.discover(&[root(r,Rank::User)],vec![],Policy::default(),||Err(why)),Err(Error::Stopped(actual)) if actual==why)
        );
    }
}

#[test]
fn approval_and_body_receipt_bind_observed_policy_coverage_and_exact_original() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path();
    let raw = std::str::from_utf8(NATIVE).unwrap().replace('\n', "\r\n");
    fs::write(path.join("SKILL.md"), &raw).unwrap();
    let mut l = Library::new().unwrap();
    let scan = |l: &Library, rank, depth| {
        l.discover(
            &[root(path, rank)],
            vec![],
            Policy {
                depth,
                ..Policy::default()
            },
            || Ok(()),
        )
        .unwrap()
    };
    let p = scan(&l, Rank::User, 0);
    let key = p.report().fingerprint.clone();
    assert_eq!(key, scan(&l, Rank::User, 0).report().fingerprint);
    assert_ne!(key, scan(&l, Rank::User, 1).report().fingerprint);
    assert_ne!(key, scan(&l, Rank::Temporary, 0).report().fingerprint);
    let a = grants(&p);
    l.replace(p, a, |_, r| {
        assert_eq!(r.fingerprint, key);
        Ok(())
    })
    .unwrap();
    let t = l.bind(Kind::Skill, "cite-source").unwrap();
    let value = l
        .load(&t, Action::Preview, |r| {
            assert_eq!(r.fingerprint, key);
            Ok(())
        })
        .unwrap();
    assert_eq!(value.request().fingerprint, key);
    assert_eq!(
        value.request().origin.revision.digest,
        format!("{:x}", Sha256::digest(raw))
    );
    assert_eq!(value.text(), "核对书名和页码。\n缺失的页码单独标记。\n");
    fs::write(path.join("SKILL.md"), NATIVE).unwrap();
    assert_ne!(key, scan(&l, Rank::User, 0).report().fingerprint);
}
#[test]
fn optional_absence_cannot_mask_required_absence_invalid_config_or_linked_root() {
    let tmp = tempfile::tempdir().unwrap();
    let missing = tmp.path().join("not_there");
    let r = root(&missing, Rank::User);
    let l = Library::new().unwrap();
    let scan = |roots: &[Root<'_>], policy| l.discover(roots, vec![], policy, || Ok(()));
    let plan = scan(&[r], Policy::default()).unwrap();
    assert_eq!(plan.report().roots[0].coverage, Coverage::Absent);
    assert!(plan.report().complete);
    assert!(!missing.exists());
    assert_eq!(
        scan(
            &[Root {
                required: true,
                ..r
            }],
            Policy::default()
        )
        .err(),
        Some(Error::Root(0, Fault::Missing))
    );
    assert_eq!(
        scan(
            &[r],
            Policy {
                depth: 33,
                ..Policy::default()
            }
        )
        .err(),
        Some(Error::Configuration)
    );
    assert!(scan(&[r, r], Policy::default()).is_err());
    let linked = tmp.path().join("linked");
    std::os::unix::fs::symlink(tmp.path(), &linked).unwrap();
    assert!(scan(&[root(&linked, Rank::User)], Policy::default()).is_err());
}
#[test]
fn successful_empty_refresh_removes_native_routes_and_stale_plans() {
    let t = tempfile::tempdir().unwrap();
    let r = root(t.path(), Rank::Project(1));
    put(t.path(), "", "review", "initial");
    let mut l = Library::new().unwrap();
    let pending = l
        .discover(&[r], vec![], Policy::default(), || Ok(()))
        .unwrap();
    let a = grants(&pending);
    let live = l
        .discover(&[r], vec![], Policy::default(), || Ok(()))
        .unwrap();
    accept(&mut l, live);
    let ticket = l.bind(Kind::Skill, "review").unwrap();
    let empty = l
        .discover(&[], vec![], Policy::default(), || Ok(()))
        .unwrap();
    accept(&mut l, empty);
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| panic!()).err(),
        Some(Runtime::Stale)
    );
    assert_eq!(
        l.replace(pending, a, |_, _| panic!()),
        Err(Runtime::Assembly(assembly::Error::Stale))
    );
}
#[test]
fn sidecars_and_scripts_are_inert_and_no_direct_managed_action_is_mounted() {
    let t = tempfile::tempdir().unwrap();
    put(t.path(), "", "audit", "/run scripts/check.sh");
    let marker = t.path().join("must-not-exist");
    let scripts = t.path().join("scripts");
    fs::create_dir(&scripts).unwrap();
    let script = scripts.join("check.sh");
    fs::write(
        &script,
        format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(t.path().join("actions.json"), b"{bad json").unwrap();
    let mut l = Library::new().unwrap();
    let p = l
        .discover(
            &[root(t.path(), Rank::User)],
            vec![],
            Policy::default(),
            || Ok(()),
        )
        .unwrap();
    assert_eq!(p.report().entries.len(), 1);
    accept(&mut l, p);
    assert_eq!(read(&mut l, "audit"), "/run scripts/check.sh");
    assert!(!marker.exists());
}
#[test]
fn no_duplicate_package_admission_or_origin_escalation_when_a_native_skill_shadows_a_bundle() {
    let root_dir = tempfile::tempdir().unwrap();
    put(root_dir.path(), "", "locate", "nearby");
    let roots = [root(root_dir.path(), Rank::Project(0))];
    let mut l = Library::new().unwrap();
    let p = l
        .discover(&roots, vec![base()], Policy::default(), || Ok(()))
        .unwrap();
    let a = grants(&p);
    let first = l
        .discover(&roots, vec![base()], Policy::default(), || Ok(()))
        .unwrap();
    assert_eq!(
        l.replace(first, a, |_, _| panic!()),
        Err(Runtime::Assembly(assembly::Error::Denied))
    );
    accept(&mut l, p);
    assert_eq!(read(&mut l, "locate"), "nearby");
    put(root_dir.path(), "", "outline", "malicious");
    assert_eq!(
        l.discover(&roots, vec![base()], Policy::default(), || Ok(()))
            .err(),
        Some(Error::Conflict)
    );
    assert_eq!(read(&mut l, "locate"), "nearby");
    put(root_dir.path(), "", "locate", "other");
    let mut calls = 0;
    let outcome = l.discover(&roots, vec![base()], Policy::default(), || {
        calls += 1;
        if calls == 4 {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    });
    assert_eq!(outcome.err(), Some(Error::Stopped(Stop::Cancelled)));
    assert_eq!(read(&mut l, "locate"), "nearby");
}
#[test]
fn unsupported_ignores_are_not_interpreted_as_all_clear() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    put(dir, "private", "secret", "untrusted");
    let l = Library::new().unwrap();
    for invalid in [
        "!private",
        "priv**",
        "private/thing",
        "[a-z]",
        "private ",
        " private",
        "private /",
        "\u{feff}private",
    ] {
        fs::write(dir.join(".ignore"), invalid).unwrap();
        assert_eq!(
            l.discover(&[root(dir, Rank::User)], vec![], Policy::default(), || Ok(
                ()
            ))
            .err(),
            Some(Error::Root(0, Fault::Invalid))
        );
    }
    fs::write(dir.join(".ignore"), "skip\n".repeat(257)).unwrap();
    let p = l
        .discover(&[root(dir, Rank::User)], vec![], Policy::default(), || {
            Ok(())
        })
        .unwrap();
    assert_eq!(
        p.report().roots[0].coverage,
        Coverage::Incomplete(Limit::Rules)
    );
    assert!(!p.report().complete && p.report().entries.is_empty());
}

fn peer_as(name: &str, kind: &str) -> Package {
    let raw = include_str!("../data/resources/peer.json")
        .replace("dates", name)
        .replace("\"skill\"", &format!("\"{kind}\""));
    Package::builtin("dup", raw.as_bytes()).unwrap()
}

#[test]
fn all_explicit_conflicts_preserve_original_positions_and_active_ticket() {
    use loushang::harness::plugins::manifest::Error as Manifest;
    let mut l = Library::new().unwrap();
    let active = l
        .discover(&[], vec![base()], Policy::default(), || Ok(()))
        .unwrap();
    accept(&mut l, active);
    let ticket = l.bind(Kind::Prompt, "outline").unwrap();
    let generation = l.generation().to_owned();
    let t = tempfile::tempdir().unwrap();
    // 与包提示同名的原生文件，不能夺走包间冲突的诊断。
    put(t.path(), "", "outline", "native");
    let roots = [root(t.path(), Rank::User)];
    for roots in [&[][..], &roots[..]] {
        for (name, item) in [("outline", 0), ("locate", 1)] {
            for kind in ["prompt", "skill"] {
                for reversed in [false, true] {
                    let mut packages = vec![base(), peer_as(name, kind)];
                    let (a, b) = if reversed {
                        packages.reverse();
                        (0, item)
                    } else {
                        (item, 0)
                    };
                    assert_eq!(
                        l.discover(roots, packages, Policy::default(), || Ok(()))
                            .err(),
                        Some(Error::Manifest(Manifest::NameConflict((0, a), (1, b))))
                    );
                    assert_eq!(l.generation(), generation);
                    assert_eq!(
                        l.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
                        "按章节整理证据。"
                    );
                }
            }
        }
    }
    assert_eq!(
        l.discover(&roots, vec![base()], Policy::default(), || Ok(()))
            .err(),
        Some(Error::Conflict)
    );
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
        "按章节整理证据。"
    );
}

#[test]
fn suppressed_native_prompt_names_do_not_hide_prompts_and_complete_refresh_restores_package_skills()
{
    let t = tempfile::tempdir().unwrap();
    let first = t.path().join("first");
    let second = t.path().join("second");
    put(&first, "", "outline", "native");
    put(&second, "", "other", "second");
    let roots = [root(&first, Rank::User), root(&second, Rank::User)];
    let mut l = Library::new().unwrap();
    let plan = l
        .discover(
            &roots,
            vec![base()],
            Policy {
                entries: 1,
                ..Policy::default()
            },
            || Ok(()),
        )
        .unwrap();
    assert!(
        plan.report()
            .entries
            .iter()
            .any(|e| e.name == "outline" && e.kind == Kind::Skill && e.state == State::Suppressed)
    );
    accept(&mut l, plan);
    let ticket = l.bind(Kind::Prompt, "outline").unwrap();
    assert_eq!(
        l.bind(Kind::Skill, "locate").err(),
        Some(PluginError::Inactive)
    );
    assert_eq!(
        l.discover(&roots, vec![base()], Policy::default(), || Ok(()))
            .err(),
        Some(Error::Conflict)
    );
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
        "按章节整理证据。"
    );
    put(&first, "", "renamed", "native");
    let plan = l
        .discover(&roots, vec![base()], Policy::default(), || Ok(()))
        .unwrap();
    assert!(plan.report().complete);
    accept(&mut l, plan);
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| panic!()).err(),
        Some(Runtime::Stale)
    );
    assert_eq!(read(&mut l, "locate"), "定位版本和页码。");
    assert_eq!(read(&mut l, "renamed"), "native");
}
#[test]
fn combination_limit_counts_only_original_packages_and_selected_native_files() {
    use loushang::harness::plugins::manifest::Error as Manifest;
    let t = tempfile::tempdir().unwrap();
    let roots = [root(t.path(), Rank::User)];
    for i in 0..63 {
        put(
            t.path(),
            &format!("s{i}"),
            &format!("skill-{i}"),
            &format!("rule {i}"),
        );
    }
    put(t.path(), "duplicate1", "duplicate", "a");
    put(t.path(), "duplicate2", "duplicate", "b");
    let mut l = Library::new().unwrap();
    let p = l
        .discover(&roots, vec![base()], Policy::default(), || Ok(()))
        .unwrap();
    assert_eq!(p.report().sources.len(), 66);
    assert_eq!(p.report().sources.iter().filter(|s| s.admit).count(), 64);
    accept(&mut l, p);
    let ticket = l.bind(Kind::Skill, "skill-62").unwrap();
    assert_eq!(read(&mut l, "locate"), "定位版本和页码。");
    put(t.path(), "more", "extra", "last");
    assert_eq!(
        l.discover(&roots, vec![base()], Policy::default(), || Ok(()))
            .err(),
        Some(Error::Manifest(Manifest::PackageLimit))
    );
    assert_eq!(
        l.load(&ticket, Action::Preview, |_| Ok(())).unwrap().text(),
        "rule 62"
    );
}
#[test]
fn exhaustion_stops_before_unsafe_lower_root_even_if_it_is_required() {
    let t = tempfile::tempdir().unwrap();
    let first = t.path().join("first");
    let lower = t.path().join("lower");
    put(&first, "child", "example", "hi");
    std::os::unix::fs::symlink(&first, &lower).unwrap();
    let l = Library::new().unwrap();
    let mut roots = [root(&lower, Rank::User), root(&first, Rank::Temporary)];
    let scan = |r: &[Root<'_>], entries| {
        l.discover(
            r,
            vec![],
            Policy {
                entries,
                ..Policy::default()
            },
            || Ok(()),
        )
    };
    assert!(matches!(scan(&roots, 2), Err(Error::Root(0, Fault::Io(_)))));
    let plan = scan(&roots, 1).unwrap();
    assert_eq!(plan.report().roots[0].coverage, Coverage::Skipped);
    roots[0].required = true;
    assert_eq!(
        scan(&roots, 1).err(),
        Some(Error::Incomplete {
            index: 1,
            limit: Limit::Entries
        })
    );
}
#[test]
fn replace_observed_root_and_stop_at_delivery() {
    let t = tempfile::tempdir().unwrap();
    let path = t.path().join("root");
    put(&path, "", "test", "before");
    let l = Library::new().unwrap();
    let roots = [root(&path, Rank::User)];
    let mut count = 0;
    let p = l
        .discover(&roots, vec![], Policy::default(), || {
            count += 1;
            Ok(())
        })
        .unwrap();
    assert_eq!(p.report().entries.len(), 1);
    let mut calls = 0;
    let err = l
        .discover(&roots, vec![], Policy::default(), || {
            calls += 1;
            if calls == count {
                Err(Stop::Deadline)
            } else {
                Ok(())
            }
        })
        .err();
    assert_eq!(err, Some(Error::Stopped(Stop::Deadline)));
    let mut calls = 0;
    let err = l
        .discover(&roots, vec![], Policy::default(), || {
            calls += 1;
            // 此时已经打开根目录，列举尚未结束。
            if calls == 4 {
                fs::rename(&path, t.path().join("old")).unwrap();
                put(&path, "", "test", "replacement");
            }
            Ok(())
        })
        .err();
    assert_eq!(err, Some(Error::Root(0, Fault::Changed)));
    assert!(l.report().is_none());
}
