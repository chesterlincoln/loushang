//! Sweep directory identity reads separately from pathname reopening.
use super::*;
#[derive(Clone, Copy, Debug)]
enum OperationCase {
    Write,
    Create,
    Discovery,
    State,
}
impl OperationCase {
    async fn exercise(
        self,
        r: &WorkspaceRoots,
        w: &mut Workspace,
        lease: &StateLease,
        path: &Path,
    ) -> Result<(), Error> {
        let cancel = Cancellation::new();
        match self {
            Self::Write => {
                let plan = w.plan(Operation::Write {
                    path: "input".into(),
                    text: "changed".into(),
                })?;
                w.execute(plan, &cancel).await.map(|_| ())
            }
            Self::Create => create::Target::open(path, w, "new", &cancel)
                .map(|_| ())
                .map_err(|e| match e {
                    create::Error::Workspace(error) => error,
                    other => panic!("unexpected create failure: {other:?}"),
                }),
            Self::Discovery => r.discovery(".", &["rs"]).map(|_| ()),
            Self::State => lease.metadata().map(|_| ()),
        }
    }
}

fn workspace(roots: &WorkspaceRoots) -> Workspace {
    roots
        .workspace(
            vec![Grant {
                path: "input".into(),
                writable: true,
            }],
            Command {
                argv: vec!["/usr/bin/true".into()],
                timeout: Duration::from_secs(1),
            },
        )
        .unwrap()
}

async fn check_directory_faults(operation: OperationCase) {
    let project = create::sample_repository();
    let path = project.path();
    let state = tempfile::tempdir().unwrap();
    fs::set_permissions(state.path(), Permissions::from_mode(0o700)).unwrap();
    let target = match operation {
        OperationCase::State => state.path(),
        _ => path,
    };
    let object = identity(&File::open(target).unwrap()).unwrap();
    // Reuse the repo, never the authority. A failed attempt must leave it unchanged.
    for index in 0..128 {
        let r = WorkspaceRoots::open(path, state.path(), &[]).unwrap();
        let lease = r.state_dir().unwrap();
        let mut w = workspace(&r);
        let sibling = workspace(&r);
        trials::stat_fault(Some((object, index)));
        let result = operation.exercise(&r, &mut w, &lease, path).await;
        if trials::stat_fault(None).is_some() {
            assert_eq!(result, Ok(()));
            assert!(index > 0);
            eprintln!("{operation:?}: checked {index} directory metadata faults");
            return;
        }
        assert_eq!(result, Err(Error::Io), "{operation:?} {index}");
        assert_eq!(
            sibling.read("input"),
            Err(Error::Conflict),
            "{operation:?} {index}"
        );
        assert_eq!(lease.metadata().err(), Some(Error::Conflict));
        assert_eq!(fs::read(path.join("input")).unwrap(), b"before");
        assert!(!path.join("new").exists());
        drop((lease, w, sibling));
        assert!(r.try_release().is_ok());
    }
    panic!("never reached the successful operation");
}

#[test]
fn subtree_stat_fault_does_not_revoke_siblings() {
    let (dir, roots, w) = resources();
    let sub = dir.path().join("project/sub");
    fs::create_dir(&sub).unwrap();
    let object = identity(&File::open(&sub).unwrap()).unwrap();
    trials::stat_fault(Some((object, 0)));
    let result = roots.discovery("sub", &["rs"]);
    assert!(trials::stat_fault(None).is_none());
    assert_eq!(result.err(), Some(Error::Io));
    assert_eq!(w.read("data").as_deref(), Ok("ordinary"));
}

#[tokio::test]
async fn root_stat_on_write() {
    check_directory_faults(OperationCase::Write).await
}
#[tokio::test]
async fn root_stat_on_create() {
    check_directory_faults(OperationCase::Create).await
}
#[tokio::test]
async fn root_stat_on_discovery() {
    check_directory_faults(OperationCase::Discovery).await
}
#[tokio::test]
async fn root_stat_on_state_lease() {
    check_directory_faults(OperationCase::State).await
}
