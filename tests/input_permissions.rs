//! Only the child changes its process-wide umask, after opening fresh roots.
use loushang::harness::model_input::journal::{Error, Journal};
use rustix::{fs::Mode, process::umask};
use std::{
    fs::{File, Permissions},
    os::unix::fs::{MetadataExt, PermissionsExt},
    process::Command,
};
#[test]
fn umask_cannot_leave_confirmed_files_unusable() {
    const KEY: &str = "LOUSHANG_UMASK_PROBE";
    if std::env::var_os(KEY).is_some() {
        for mask in [0o400, 0o200, 0o600, 0o477, 0o077] {
            let roots = [0, 1].map(|_| {
                tempfile::Builder::new()
                    .permissions(Permissions::from_mode(0o700))
                    .tempdir()
                    .unwrap()
            });
            let [d, c] = roots
                .each_ref()
                .map(|root| File::open(root.path()).unwrap());
            let previous = umask(Mode::from_raw_mode(mask));
            let result = Journal::create([1; 32], &d, &c);
            umask(previous);
            if mask == 0o077 {
                let w = result.unwrap();
                let at = w.confirmed();
                drop(w);
                Journal::resume([1; 32], at, &d, &c).unwrap();
            } else {
                let file = std::fs::read_dir(roots[0].path())
                    .unwrap()
                    .next()
                    .unwrap()
                    .unwrap();
                let mode = file.metadata().unwrap().mode() & 0o777;
                assert_eq!(mode, 0o600 & !mask);
                assert_eq!(result.unwrap_err(), Error::Unconfirmed);
                assert_eq!(
                    Journal::create([1; 32], &d, &c).unwrap_err(),
                    Error::Occupied
                );
            }
        }
        println!("checked five masks");
        return;
    }
    let probe = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "umask_cannot_leave_confirmed_files_unusable",
            "--nocapture",
        ])
        .env(KEY, "1")
        .output()
        .unwrap();
    assert!(probe.status.success(), "{probe:?}");
    assert!(String::from_utf8_lossy(&probe.stdout).contains("checked five masks"));
}
