use crate::harness::{Error, HistoryCheckpoint, SessionSnapshot, State};

// Encoding fixture only. Input and legacy Resolve cannot coexist in a live branch.
// Preserve member order here to reproduce the v1 vectors independently.
const SAMPLE: &str = r#"[
    {"session":"child","product":"notes","workspace":"lab","model":"local"},
    [
        {"session":"root","revision":7,"entries":[
            {"sequence":1,"op":"a","action":{"Begin":{"prompt":"第一段"}}}
        ]},
        {"session":"parent","revision":2,"entries":[
            {"sequence":1,"op":"a","action":{"Begin":{"prompt":"第二段"}}},
            {"sequence":2,"op":"b","action":"Interrupt"}
        ]}
    ],
    [
        {"sequence":1,"op":"a","action":{"Rename":{"expected":0,"name":"标题"}}},
        {"sequence":2,"op":"b","action":{"Begin":{"prompt":"é e\u0301 🦀\"/\\\r\n\t\f\b\u0000\u001f\u2028"}}},
        {"sequence":3,"op":"c","action":{"Assistant":{"text":"reply","calls":["z","a"]}}},
        {"sequence":4,"op":"d","action":{"Observe":{"call":"z","content":"seen","failed":false}}},
        {"sequence":5,"op":"e","action":{"Propose":{"call":"a","summary":"save","version":"v2","expires":18446744073709551615}}},
        {"sequence":6,"op":"f","action":{"Decide":{"proposal":5,"approve":true,"version":"v2","now":9007199254740993}}},
        {"sequence":7,"op":"g","action":{"Result":{"call":"a","content":"missing","failed":true}}},
        {"sequence":8,"op":"h","action":{"Input":{"turn":2,"lane":"Steering","position":3,"through":5,
            "digest":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,255]}}},
        {"sequence":9,"op":"i","action":{"Input":{"turn":2,"lane":"FollowUp","position":4,"through":6,
            "digest":[255,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,0]}}},
        {"sequence":10,"op":"j","action":{"Finish":{"success":false,"reason":"stop"}}},
        {"sequence":11,"op":"k","action":"Interrupt"},
        {"sequence":12,"op":"l","action":{"Note":{"note":"备注"}}},
        {"sequence":13,"op":"m","action":{"Settled":{"decision":6,"call":"a","outcome":"NotStarted"}}},
        {"sequence":14,"op":"n","action":{"Settled":{"decision":6,"call":"a","outcome":"Succeeded"}}},
        {"sequence":15,"op":"o","action":{"Settled":{"decision":6,"call":"a","outcome":"Failed"}}},
        {"sequence":16,"op":"p","action":{"Settled":{"decision":6,"call":"a","outcome":"Cancelled"}}},
        {"sequence":17,"op":"q","action":{"Resolve":{"note":"legacy"}}}
    ]
]"#;

const ZERO: &str = r#"{"format":1,"through":0,"digest":[202,6,65,10,133,144,65,221,147,51,37,127,232,188,29,42,243,239,165,68,239,140,110,73,51,107,161,151,82,210,75,209]}"#;
const RENAMED: &str = r#"{"format":1,"through":1,"digest":[181,126,144,56,242,230,128,40,78,187,51,232,159,111,112,174,150,44,150,159,162,92,143,135,138,133,65,73,158,137,111,74]}"#;
const STARTED: &str = r#"{"format":1,"through":2,"digest":[3,74,25,154,69,161,12,93,28,84,111,137,249,157,100,114,7,168,118,115,236,42,206,19,255,160,236,121,196,106,53,223]}"#;
const FULL: &str = r#"{"format":1,"through":17,"digest":[42,191,222,143,169,17,184,138,65,224,22,173,176,106,133,62,143,252,96,14,7,227,81,25,167,208,240,206,61,37,44,219]}"#;
const PILOT: &str = r#"{"format":1,"through":17,"digest":[184,231,8,217,120,193,241,176,145,91,127,218,139,40,15,109,13,191,160,125,222,23,43,50,67,237,237,187,50,188,174,100]}"#;

fn sample() -> SessionSnapshot {
    let (binding, ancestry, entries) = serde_json::from_str(SAMPLE).unwrap();
    SessionSnapshot {
        managed_from: None,
        binding,
        ancestry,
        entries,
        state: State::Idle,
    }
}

fn verify_v1(snapshot: &SessionSnapshot, saved: &str) -> HistoryCheckpoint {
    let old: HistoryCheckpoint = serde_json::from_str(saved).unwrap();
    let current = snapshot.history_checkpoint(snapshot.revision()).unwrap();
    assert_eq!(old.revision(), snapshot.revision());
    assert_eq!(snapshot.since_checkpoint(&old), Ok([].as_slice()));
    assert!(current == old);
    assert_eq!(
        serde_json::to_value(current).unwrap(),
        serde_json::from_str::<serde_json::Value>(saved).unwrap()
    );
    old
}

#[test]
fn v1_covers_all_actions_and_rejects_pilot_bytes() {
    let snapshot = sample();
    verify_v1(&snapshot, FULL);
    let pilot = serde_json::from_str(PILOT).unwrap();
    assert_eq!(snapshot.since_checkpoint(&pilot), Err(Error::Stale));
    let mut unknown: serde_json::Value = serde_json::from_str(FULL).unwrap();
    unknown["format"] = 2.into();
    assert!(serde_json::from_value::<HistoryCheckpoint>(unknown).is_err());
}

#[test]
fn v1_progress_survives_an_append() {
    let mut snapshot = sample();
    let entries = std::mem::take(&mut snapshot.entries);
    verify_v1(&snapshot, ZERO);
    snapshot.entries.push(entries[0].clone());
    let old = verify_v1(&snapshot, RENAMED);
    snapshot.entries.push(entries[1].clone());
    snapshot.state = State::Running;
    assert_eq!(snapshot.since_checkpoint(&old), Ok(&entries[1..2]));
    verify_v1(&snapshot, STARTED);
}
