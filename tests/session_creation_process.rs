//! Isolate process spawning from tests that assert immediate lock release.
//! During fork/exec a child may briefly inherit unrelated file descriptions.
use loushang::harness::{Binding, Error, SessionDirectory, State};
use std::{fs, os::unix::fs::PermissionsExt};
fn binding() -> Binding {
    Binding {
        session: "first".into(),
        product: "notes".into(),
        model: "local".into(),
        workspace: "lab".into(),
    }
}
fn home() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}
// Run the same test binary in separate processes. The start signal and
// readiness signals live outside the authority being measured.
#[test]
fn independent_creators() {
    use std::io::{BufRead, Read, Write};
    use std::process::{Command, Stdio};
    if let Some(path) = std::env::var_os("LOUSHANG_CREATION_PROBE") {
        let source = SessionDirectory::scan(std::path::Path::new(&path)).unwrap();
        println!("ready");
        std::io::stdout().flush().unwrap();
        let mut signal = [0; 1];
        std::io::stdin().read_exact(&mut signal).unwrap();
        let id = std::env::var("LOUSHANG_CREATION_ID").unwrap();
        match source.create(Binding {
            session: id,
            ..binding()
        }) {
            Ok(_) => println!("created"),
            Err(Error::Busy | Error::Conflict | Error::Capacity) => println!("refused"),
            Err(e) => panic!("{e}"),
        }
        return;
    }
    for different in [false, true] {
        let root = home();
        if different {
            for n in 0..4094 {
                fs::write(root.path().join(n.to_string()), []).unwrap();
            }
        }
        let mut group = Vec::new();
        for i in 0..8 {
            let mut child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "independent_creators", "--nocapture"])
                .env("LOUSHANG_CREATION_PROBE", root.path())
                .env(
                    "LOUSHANG_CREATION_ID",
                    if different {
                        format!("new-{i}")
                    } else {
                        "first".into()
                    },
                )
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut stream = std::io::BufReader::new(child.stdout.take().unwrap());
            loop {
                let mut line = String::new();
                assert_ne!(stream.read_line(&mut line).unwrap(), 0);
                if line.trim_end().ends_with("ready") {
                    break;
                }
            }
            group.push((child, stream));
        }
        for (child, _) in &mut group {
            child.stdin.take().unwrap().write_all(b"!").unwrap();
        }
        let mut wins = 0;
        for (mut child, mut stream) in group {
            let mut text = String::new();
            stream.read_to_string(&mut text).unwrap();
            assert!(child.wait().unwrap().success());
            assert_ne!(text.contains("created"), text.contains("refused"));
            wins += usize::from(text.contains("created"));
        }
        assert_eq!(wins, 1);
        let scan = SessionDirectory::scan(root.path()).unwrap();
        assert_eq!(scan.ids().len(), 1);
        let item = scan.summary(&scan.ids()[0]).unwrap();
        assert_eq!(item.revision(), 0);
        assert_eq!(item.state(), &State::Idle);
        assert_eq!(
            fs::read_dir(root.path()).unwrap().count(),
            if different { 4096 } else { 2 }
        );
        scan.prepare_resume(&item).unwrap().resume().unwrap();
    }
}
