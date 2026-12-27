use super::*;
use loushang::harness::{Error as Storage, Session};
use tempfile::TempDir;

pub(super) fn rebuild(home: &TempDir, roots: WorkspaceRoots, coding: Coding) -> Result<(), Error> {
    let stamp = roots.registration_stamp()?;
    let identity = coding.identity().to_owned();
    let revision = coding.revision();
    drop(coding);
    roots.try_release().map_err(|(e, _)| e)?;
    let repo = home.path().join("repo");
    let roots = WorkspaceRoots::reopen(&repo, home.path().join("state"), &[], &stamp)?;
    let next = select(&roots, true);
    assert_eq!(next.identity(), identity);
    assert_ne!(next.revision(), revision);
    let (log, _) = local::open(home, &next)?;
    assert_eq!(next.work(&log).stage, Stage::Changed);
    fs::write(repo.join("sum.rs"), "edited outside")?;
    assert_eq!(next.work(&log).stage, Stage::Stale);
    drop(log);
    let reduced = select(&roots, false);
    assert_ne!(next.identity(), reduced.identity());
    assert!(
        matches!(local::open(home,&reduced),Err(e) if e.downcast_ref::<Storage>()==Some(&Storage::Binding))
    );
    Ok(())
}

#[test]
fn wrong_product_workspace_or_source_is_rejected() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let mut coding = select(&roots, true);
    let (writer, model) = local::open(&home, &coding)?;
    let original = writer.binding().clone();
    let mut host = Host::new(&roots, &original, false);
    drop(writer);
    for wrong in [
        Binding {
            product: "coding.repair.v1".into(),
            session: "wrong_product".into(),
            ..original.clone()
        },
        Binding {
            workspace: select(&roots, false).identity().into(),
            session: "wrong_scope".into(),
            ..original.clone()
        },
    ] {
        let writer = Session::open(home.path().join("state"), wrong.clone())?;
        host.binding.session = wrong.session;
        assert!(matches!(
            Managed::bind(writer, &mut coding, &mut host, model.clone(), &["read"]),
            Err(GateError::Run(Failure::Policy))
        ));
    }
    host.binding = original;
    let (writer, _) = local::open(&home, &coding)?;
    let (mut run, _guard) = Managed::bind(writer, &mut coding, &mut host, model, &["read"])?;
    let mut wrong = rows();
    wrong[2].source = "coding".into();
    let initial = run.status()?.selection;
    assert!(matches!(
        run.publish(&initial, &wrong),
        Err(GateError::Run(Failure::Policy))
    ));
    assert!(!run.status()?.published);
    Ok(())
}

#[tokio::test]
async fn denying_writes_covers_aliases_and_survives_reset() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    let mut coding = select(&roots, true);
    let (writer, model) = local::open(&home, &coding)?;
    let mut host = Host::new(&roots, writer.binding(), false);
    let table = read_only_rows();
    host.trusted = table.clone();
    let script = read_alias(&coding);
    let (mut run, mut recovery) =
        Managed::bind(writer, &mut coding, &mut host, model.clone(), &["read"])?;
    let first = run.status()?.selection;
    assert!(matches!(
        run.publish(&first, &rows()),
        Err(GateError::Run(Failure::Policy))
    ));
    let current = run.publish(&first, &table)?;
    let selected = run.edit(&current, Change::Only(&["save", "write", "peek"]))?;
    assert_eq!(selected.active(), ["peek"]);
    let result = run
        .start(&selected, "read_only", "为什么", script.turn(&model), None)
        .await?;
    assert!(matches!(result,Start::Finished(r) if r.exit==Exit::Complete));
    let reset = run.edit(&selected, Change::ResetAll)?;
    assert_eq!(reset.allowed(), ["read", "peek"]);
    assert_eq!(reset.active(), ["read"]);
    drop(run);
    assert!(recovery.take()?.is_none());
    Ok(())
}

fn read_only_rows() -> Vec<Registration> {
    let mut table = rows();
    for row in &mut table {
        row.allowed = !matches!(row.name.as_str(), "save" | "write");
    }
    table
}

fn many_aliases(count: usize) -> (Registry, Vec<Registration>) {
    let mut registry = Registry::new(&["read"]).unwrap();
    let mut table = vec![rows().remove(0)];
    for (i, chunk) in (0..count).collect::<Vec<_>>().chunks(32).enumerate() {
        let id = format!("bundle_{i}");
        let caps: Vec<_> = chunk
            .iter()
            .map(|j| {
                let name = format!("peek_{j}");
                table.push(Registration {
                    name: name.clone(),
                    source: id.clone(),
                    allowed: true,
                });
                json!({"name":name,"operation":"read","description":"example"})
            })
            .collect();
        let text = json!({"version":1,"id":id,"capabilities":caps});
        let rev = registry.install(&text.to_string()).unwrap();
        registry.enable(&rev, &["read"]).unwrap();
    }
    (registry, table)
}

#[test]
fn full_file_inventory_is_never_truncated() -> Result<(), Error> {
    for size in [128, 129] {
        let (home, roots) = local::sample()?;
        let (registry, table) = many_aliases(size - 1);
        let mut coding = reader(&roots, registry)?;
        assert_eq!(coding.tools().len(), size);
        let (writer, model) = local::open(&home, &coding)?;
        let mut host = Host::new(&roots, writer.binding(), false);
        host.trusted = table.clone();
        let (mut run, _guard) = Managed::bind(writer, &mut coding, &mut host, model, &["read"])?;
        let first = run.status()?.selection;
        let result = run.publish(&first, &table);
        if size == 128 {
            assert_eq!(result?.allowed().len(), 128);
        } else {
            assert!(matches!(result, Err(GateError::Choice(Choice::Limit))));
            assert!(matches!(
                run.publish(&first, &table[..128]),
                Err(GateError::Mismatch)
            ));
            assert!(!run.status()?.published);
        }
    }
    Ok(())
}

fn reader(roots: &WorkspaceRoots, registry: Registry) -> Result<Coding, Error> {
    let task = Project::open(roots, "读取文件")?;
    let workspace = task.files(Profile::ReadOnly, &[file(false)], vec![file(false)])?;
    Ok(Coding::for_files(workspace, registry)?)
}

#[test]
fn reducing_the_selected_paths_removes_the_name_and_the_read_route() -> Result<(), Error> {
    let (home, roots) = local::sample()?;
    fs::write(home.path().join("repo/hidden.rs"), "private")?;
    let grants = [
        file(false),
        Grant {
            path: "hidden.rs".into(),
            writable: true,
        },
    ];
    let project = Project::open(&roots, "分析")?;
    let full = Coding::for_files(
        project.files(Profile::Development, &grants, grants.to_vec())?,
        plugins(),
    )?;
    let read = ToolCall {
        name: "peek".into(),
        id: "read".into(),
        arguments: json!({"path":"hidden.rs"}),
    };
    assert!(
        matches!(full.inspect(&read),Request::Observed(o) if !o.failed && o.content=="private")
    );
    drop(full);
    let reduced = Coding::for_files(
        project.files(Profile::Development, &grants, vec![file(false)])?,
        plugins(),
    )?;
    assert!(!reduced.instructions().contains("hidden.rs"));
    assert_eq!(names(&reduced), ["read", "peek"]);
    assert!(
        matches!(reduced.inspect(&read),Request::Observed(o) if o.failed && !o.content.contains("private"))
    );
    Ok(())
}

// 合成历史只用于投影反例，不从历史重发操作。文件方法没有任何有效的检查事实。
#[test]
fn neither_repair_nor_mislabeled_check_results_certify_file_tasks() -> Result<(), Error> {
    for method in ["repair.v1", "files.v1"] {
        let (home, roots) = local::sample()?;
        let coding = select(&roots, true);
        let (mut log, _) = local::open(&home, &coding)?;
        let data = json!({"event":"Checked","method":method,"passed":false,"input":"snapshot","output":"fail"});
        for (i, action) in [
            Action::Begin {
                prompt: "分析".into(),
            },
            Action::Assistant {
                text: String::new(),
                calls: vec!["legacy".into()],
            },
            Action::Propose {
                call: "legacy".into(),
                summary: "旧检查".into(),
                version: "1".into(),
                expires: 2,
            },
            Action::Decide {
                proposal: 3,
                approve: true,
                version: "1".into(),
                now: 1,
            },
            Action::Result {
                call: "legacy".into(),
                content: data.to_string(),
                failed: true,
            },
            Action::Finish {
                success: true,
                reason: "完成".into(),
            },
        ]
        .into_iter()
        .enumerate()
        {
            log.apply(&i.to_string(), action)?;
        }
        let work = coding.work(&log);
        assert_eq!(work.baseline, None);
        assert_eq!(work.check, None);
        assert_eq!(work.stage, Stage::Open);
    }
    Ok(())
}
