//! A valid main-log checksum does not establish which admission was eligible.
use super::{Action, Binding, Entry, Error, SessionDirectory, encode_log};
use crate::harness::{
    Session, State,
    inputs::{Change, Checkpoint, Lane, Record, Request, Status},
};
use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    time::SystemTime,
};

#[derive(Debug, Eq, PartialEq)]
struct FileSnapshot {
    inode: u64,
    modified: SystemTime,
    bytes: Vec<u8>,
}

struct History {
    root: tempfile::TempDir,
    binding: Binding,
    entries: Vec<Entry>,
    prefix: Checkpoint,
    head: Checkpoint,
}

fn submit(writer: &mut Session, id: &str, lane: Lane) -> Request {
    let request = Request {
        id: id.into(),
        operator: "author".into(),
        change: Change::Submit {
            lane,
            configuration: "local".into(),
            text: "same text".into(),
        },
    };
    let view = writer.inputs().unwrap();
    assert!(writer.change_inputs(&view, request.clone()).unwrap().fresh);
    request
}

fn committed() -> History {
    committed_writer().0
}

fn committed_writer() -> (History, Session) {
    let root = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let binding = Binding {
        session: "s".into(),
        product: "notes".into(),
        workspace: "local".into(),
        model: "offline".into(),
    };
    let directory = SessionDirectory::scan(root.path()).unwrap();
    let mut writer = directory.create(binding.clone()).unwrap();
    writer.create_inputs().unwrap();
    writer
        .apply(
            "task",
            Action::Begin {
                prompt: "review".into(),
            },
        )
        .unwrap();
    let first = submit(&mut writer, "first", Lane::Steering);
    let prefix = writer.inputs().unwrap().checkpoint();
    submit(&mut writer, "second", Lane::Steering);
    submit(&mut writer, "later", Lane::FollowUp);
    writer
        .apply(
            "reply",
            Action::Assistant {
                text: "ready".into(),
                calls: vec![],
            },
        )
        .unwrap();
    let view = writer.inputs().unwrap();
    assert_eq!(writer.commit_input(&view, &first), Ok(3));
    let history = History {
        root,
        binding,
        entries: writer.since(0).unwrap().to_vec(),
        prefix,
        head: view.checkpoint(),
    };
    (history, writer)
}

impl History {
    fn files(&self) -> [FileSnapshot; 3] {
        ["s.json", "s.inputs", "s.lock"].map(|name| {
            let path = self.root.path().join(name);
            let metadata = fs::metadata(&path).unwrap();
            FileSnapshot {
                inode: metadata.ino(),
                modified: metadata.modified().unwrap(),
                bytes: fs::read(path).unwrap(),
            }
        })
    }

    fn replace(&self, entries: &[Entry]) {
        let bytes = encode_log(&self.binding, &[], entries).unwrap();
        fs::write(self.root.path().join("s.json"), bytes).unwrap();
    }

    fn reject_history(&self, error: Error) {
        let before = self.files();
        let root = self.root.path();
        assert_eq!(
            Session::inspect(root, &self.binding).err(),
            Some(error.clone())
        );
        let directory = SessionDirectory::scan(root).unwrap();
        assert_eq!(directory.summary("s").err(), Some(error.clone()));
        assert_eq!(Session::open(root, self.binding.clone()).err(), Some(error));
        assert_eq!(self.files(), before);
    }

    fn reject_reference(&self) {
        let before = self.files();
        let root = self.root.path();
        let directory = SessionDirectory::scan(root).unwrap();
        let item = directory.summary("s").unwrap();
        let select = || directory.prepare_resume(&item).unwrap();
        assert_eq!(
            select().preview_inputs(&self.head).err(),
            Some(Error::Corrupt)
        );
        assert_eq!(self.files(), before);
        assert_eq!(
            select().resume_at_inputs(&self.head).err(),
            Some(Error::Corrupt)
        );
        assert_eq!(self.files(), before);
        assert_eq!(select().resume().err(), Some(Error::Stale));
        assert_eq!(
            Session::open(root, self.binding.clone()).err(),
            Some(Error::Stale)
        );
        assert_eq!(self.files(), before);
    }
}

#[test]
fn format_eight_requires_a_commit_and_cannot_be_downgraded() {
    let h = committed();
    let path = h.root.path().join("s.json");
    let original = fs::read(&path).unwrap();
    let mut log: Value = serde_json::from_slice(&original).unwrap();
    assert_eq!(log["format"], 8);
    for version in 1..8 {
        log["format"] = json!(version);
        fs::write(&path, serde_json::to_vec(&log).unwrap()).unwrap();
        h.reject_history(Error::Version);
    }
    let old = encode_log(&h.binding, &[], &h.entries[..2]).unwrap();
    let mut log: Value = serde_json::from_slice(&old).unwrap();
    assert_eq!(log["format"], 1);
    log["format"] = json!(8);
    fs::write(&path, serde_json::to_vec(&log).unwrap()).unwrap();
    h.reject_history(Error::Version);

    fs::write(&path, original).unwrap();
    let directory = SessionDirectory::scan(h.root.path()).unwrap();
    let item = directory.summary("s").unwrap();
    let mut writer = directory
        .prepare_resume(&item)
        .unwrap()
        .resume_at_inputs(&h.head)
        .unwrap();
    assert_eq!(
        writer.inputs().unwrap().status("first"),
        Some(Status::Committed(3))
    );
    assert_eq!(writer.since(3).unwrap()[0].action, Action::Interrupt);
    let log: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(log["format"], 8);
}

#[test]
fn replay_rejects_a_second_commit_even_with_a_distinct_operation() {
    let mut h = committed();
    let mut repeat = h.entries[2].clone();
    repeat.op = "again".into();
    repeat.sequence = 4;
    h.entries.push(repeat.clone());
    h.replace(&h.entries);
    h.reject_history(Error::Corrupt);

    // Another reply restores a legal boundary, but the admission is spent.
    let mut reply = h.entries[1].clone();
    reply.sequence = 4;
    reply.op = "next".into();
    h.entries[3] = reply;
    repeat.sequence = 5;
    h.entries.push(repeat);
    h.replace(&h.entries);
    h.reject_reference();
}

#[test]
fn replay_checks_the_entire_eligible_prefix_at_the_original_boundary() {
    let h = committed();
    for patch in [
        json!({"position": 2}),
        json!({"position": 3, "lane": "FollowUp"}),
        json!({"turn": 2}),
        json!({"lane": "FollowUp"}),
        json!({"digest": h.prefix.digest}),
        json!({"through": h.prefix.position}),
        // Even a valid shorter prefix selecting the same first request is wrong.
        json!({"through": h.prefix.position, "digest": h.prefix.digest}),
    ] {
        let mut entries = h.entries.clone();
        let mut action = serde_json::to_value(&entries[2].action).unwrap();
        for (key, value) in patch.as_object().unwrap() {
            action["Input"][key] = value.clone();
        }
        entries[2].action = serde_json::from_value(action).unwrap();
        assert_ne!(entries[2], h.entries[2]);
        h.replace(&entries);
        h.reject_reference();
    }
}

// Keep the v1 wire layout local to this fixture. Re-encoding the valid
// withdrawal must first reproduce the writer's exact bytes and checkpoint.
fn encode_queue(h: &History, records: &[Record]) -> ([u8; 32], Vec<u8>) {
    use serde::Serialize;
    use sha2::{Digest, Sha256};

    #[derive(Serialize)]
    struct Book<'a> {
        identity: &'a str,
        binding: &'a Binding,
        records: &'a [Record],
    }
    #[derive(Serialize)]
    struct Queue<'a> {
        format: u32,
        digest: [u8; 32],
        book: Book<'a>,
    }

    let identity = &h.head.identity;
    let binding = &h.binding;
    let payload = serde_json::to_vec(&(identity, binding, records)).unwrap();
    let digest = Sha256::digest(payload).into();
    let queue = Queue {
        format: 1,
        digest,
        book: Book {
            identity,
            binding,
            records,
        },
    };
    (digest, serde_json::to_vec(&queue).unwrap())
}

#[test]
fn replay_rejects_withdrawal_after_commit_even_with_a_valid_queue_digest() {
    let (mut h, mut writer) = committed_writer();
    let view = writer.inputs().unwrap();
    let withdrawal = Request {
        id: "undo".into(),
        operator: "author".into(),
        change: Change::Withdraw {
            target: "second".into(),
        },
    };
    assert_eq!(writer.change_inputs(&view, withdrawal).unwrap().position, 4);
    let saved = writer.inputs().unwrap();
    h.head = saved.checkpoint();
    drop(writer);

    let mut records = saved.records().to_vec();
    let (digest, bytes) = encode_queue(&h, &records);
    assert_eq!(digest, h.head.digest);
    assert_eq!(bytes, h.files()[1].bytes);
    let directory = SessionDirectory::scan(h.root.path()).unwrap();
    let item = directory.summary("s").unwrap();
    let replay = directory
        .prepare_resume(&item)
        .unwrap()
        .preview_inputs(&h.head)
        .unwrap();
    assert_eq!(replay.status("first"), Some(Status::Committed(3)));
    assert_eq!(replay.status("second"), Some(Status::Withdrawn(4)));

    // Same leaf, anchor, prefix and operator. Only the target changes.
    records[3].request.change = Change::Withdraw {
        target: "first".into(),
    };
    let (digest, bytes) = encode_queue(&h, &records);
    assert_ne!(digest, h.head.digest);
    h.head.digest = digest;
    fs::write(h.root.path().join("s.inputs"), bytes).unwrap();
    h.reject_reference();
}

fn near_limit() -> (History, Session) {
    let mut h = committed();
    // End the committed turn, then alternate Begin/Interrupt. Write the
    // entire idle prefix once so takeover must really replay all 8190 rows.
    for sequence in 4..=8190 {
        let action = if sequence % 2 == 0 {
            Action::Interrupt
        } else {
            h.entries[0].action.clone()
        };
        h.entries.push(Entry {
            sequence,
            op: sequence.to_string(),
            action,
        });
    }
    h.replace(&h.entries);
    let directory = SessionDirectory::scan(h.root.path()).unwrap();
    let item = directory.summary("s").unwrap();
    let writer = directory
        .prepare_resume(&item)
        .unwrap()
        .resume_at_inputs(&h.head)
        .unwrap();
    assert_eq!(writer.since(0).unwrap(), h.entries);
    (h, writer)
}

#[test]
fn at_8192_entries_eligibility_precedes_capacity_and_neither_consumes_the_request() {
    for (calls, expected) in [
        (vec!["read".into()], Error::State),
        (vec![], Error::Capacity),
    ] {
        let (h, mut writer) = near_limit();
        writer
            .apply("last-turn", h.entries[0].action.clone())
            .unwrap();
        let request = submit(&mut writer, "new", Lane::Steering);
        let reply = Action::Assistant {
            text: "ready".into(),
            calls,
        };
        assert_eq!(writer.apply("last-reply", reply).unwrap().sequence, 8192);
        let view = writer.inputs().unwrap();
        assert!(view.next(Lane::Steering).unwrap().request == request);
        let log = writer.since(0).unwrap().to_vec();
        let before = h.files();
        assert_eq!(writer.commit_input(&view, &request), Err(expected));
        assert_eq!(before, h.files());
        assert_eq!(writer.since(0).unwrap(), log);
        assert_eq!(writer.state(), &State::Running);
        let after = writer.inputs().unwrap();
        assert!(after.checkpoint() == view.checkpoint());
        assert_eq!(after.status("new"), Some(Status::Queued));
        assert!(after.next(Lane::Steering).unwrap().request == request);
        assert_eq!(after.status("first"), Some(Status::Committed(3)));
    }
}
