use super::*;
use ai::{CallError::*, Stop::*, Transport::*};

const SITE: Id = [7; 32];
const AT: Checkpoint = Checkpoint {
    count: 1,
    seal: [9; 32],
};
const REVISION: Revision = Revision {
    number: 2,
    seal: [3; 32],
    prepared: AT,
};

fn outcome(
    result: Result<ai::Stop, ai::CallError>,
    attempts: u16,
    usage: &ai::Usage,
) -> ai::Outcome<'_> {
    ai::Outcome {
        call_id: "a",
        attempts,
        result,
        usage,
    }
}

#[test]
fn typed_results_and_observations_survive_their_original_wire_tags() {
    let usage = ai::Usage {
        input: Some(0),
        output: Some(u64::MAX),
        reasoning: None,
        cache_read: Some(3),
        cache_write: Some(4),
        total: Some(5),
    };
    let results = [
        Ok(Complete),
        Ok(Length),
        Ok(ToolUse),
        Err(InvalidInput),
        Err(Unsupported),
        Err(Authentication),
        Err(Unavailable),
        Err(OutcomeUnknown),
        Err(Timeout),
        Err(IdleTimeout),
        Err(Cancelled),
        Err(Protocol),
        Err(InvalidOutput),
        Err(Truncated),
        Err(Recording),
        Err(Limit),
    ];
    let observations = [
        (Unknown, 0u16),
        (LocalFailure, 1),
        (ConnectFailed, 2),
        (Response, 3),
        (Conflict, 4),
        (HttpStatus(100), 100),
        (HttpStatus(999), 999),
        (HttpStatus(503), 503),
    ];
    for (tag, result) in results.into_iter().enumerate() {
        let (fact, code) = observations[tag % observations.len()];
        let out = outcome(result.clone(), 1, &usage);
        let encoded = Record::new(SITE, vec![AT], out, &[fact])
            .unwrap()
            .encode()
            .unwrap();
        assert_eq!(encoded[76], tag as u8);
        assert_eq!(encoded[78..80], code.to_le_bytes());
        let record = Record::decode(&encoded).unwrap();
        assert_eq!(record.encode().unwrap(), encoded);
        let terminal = record.finish(REVISION);
        assert!(terminal.revision() == REVISION);
        assert_eq!(terminal.preparations(), &[AT]);
        assert_eq!(terminal.attempts(), &[fact]);
        let observed = terminal.outcome();
        assert_eq!(observed.call_id, "a");
        assert_eq!(observed.attempts, 1);
        assert_eq!(observed.result, result);
        assert_eq!(observed.usage, &usage);
    }
}

#[test]
fn largest_v1_frame_preserves_three_full_positions_and_all_counters() {
    let call = "a".repeat(128);
    let refs: Vec<_> = (4094..=4096)
        .map(|count| Checkpoint {
            count,
            seal: [count as u8; 32],
        })
        .collect();
    let usage = ai::Usage {
        input: Some(1),
        output: Some(2),
        reasoning: Some(3),
        cache_read: Some(4),
        cache_write: Some(5),
        total: Some(6),
    };
    let out = ai::Outcome {
        call_id: &call,
        ..outcome(Ok(ToolUse), 3, &usage)
    };
    let attempts = [HttpStatus(503), HttpStatus(502), HttpStatus(200)];
    let bytes = Record::new(SITE, refs.clone(), out, &attempts)
        .unwrap()
        .encode()
        .unwrap();
    assert_eq!(bytes.len(), 337);
    let restored = Record::decode(&bytes).unwrap();
    assert!(restored.matches(SITE, &refs, &call));
    let t = restored.finish(Revision {
        number: 4097,
        prepared: refs[2],
        ..REVISION
    });
    assert_eq!(t.attempts(), &attempts);
    assert_eq!(t.outcome().usage, &usage);
}

#[test]
fn full_positions_remain_distinct_from_attempt_slots() {
    let call = "验a".repeat(32);
    let refs = [
        AT,
        Checkpoint {
            count: 2,
            seal: [8; 32],
        },
    ];
    let attempts = [HttpStatus(503), Conflict, Unknown];
    let usage = ai::Usage::default();
    let out = ai::Outcome {
        call_id: &call,
        ..outcome(Err(Cancelled), 3, &usage)
    };
    let record = Record::new(SITE, refs.to_vec(), out, &attempts).unwrap();
    let restored = Record::decode(&record.encode().unwrap()).unwrap();
    assert!(restored.matches(SITE, &refs, &call));
    assert!(!restored.matches([2; 32], &refs, &call));
    assert!(!restored.matches(SITE, &refs, "a"));
    assert!(!restored.matches(SITE, &refs[..1], &call));
    let mut changed = refs;
    changed[0].seal[31] ^= 1;
    assert!(!restored.matches(SITE, &changed, &call));
    let t = restored.finish(Revision {
        prepared: refs[1],
        number: 3,
        ..REVISION
    });
    assert_eq!(t.preparations(), &refs);
    assert_eq!(t.attempts(), &attempts);
    assert_eq!(t.outcome().attempts, 3);
    assert_eq!(t.outcome().call_id, call);
}

#[test]
fn invalid_reports_are_rejected_before_persistence() {
    let usage = ai::Usage::default();
    let long = "a".repeat(129);
    let failed = |n| outcome(Err(Recording), n, &usage);
    let reject = |site, refs, out, attempts: &[ai::Transport]| {
        assert!(matches!(
            Record::new(site, refs, out, attempts),
            Err(Error::Conflict)
        ));
    };
    reject([0; 32], vec![AT], failed(1), &[Unknown]);
    for id in ["", "a b", "a\0", &long] {
        reject(
            SITE,
            vec![AT],
            ai::Outcome {
                call_id: id,
                ..failed(1)
            },
            &[Unknown],
        );
    }
    reject(SITE, vec![], failed(1), &[Unknown]);
    reject(SITE, vec![AT], failed(0), &[]);
    reject(SITE, vec![AT], failed(2), &[Unknown]);
    reject(SITE, vec![AT], failed(3), &[Unknown; 3]);
    reject(
        SITE,
        vec![AT],
        outcome(Ok(Complete), 2, &usage),
        &[Unknown; 2],
    );
    for fact in [
        Conflict,
        Response,
        ConnectFailed,
        LocalFailure,
        HttpStatus(503),
    ] {
        reject(SITE, vec![AT], failed(2), &[Unknown, fact]);
    }
    for code in [99, 1000] {
        reject(SITE, vec![AT], failed(1), &[HttpStatus(code)]);
    }
    let refs = (1..=3)
        .map(|count| Checkpoint { count, ..AT })
        .collect::<Vec<_>>();
    reject(SITE, refs.clone(), failed(2), &[Unknown; 2]);
    reject(SITE, vec![refs[0], refs[2]], failed(2), &[Unknown; 2]);
    reject(SITE, refs, failed(4), &[Unknown; 4]);
}

#[test]
fn version_one_frame_rejects_malformed_fields_and_non_exact_lengths() {
    // LSIT v1, site, call, one complete position, Complete, one Unknown, six absent counters.
    let mut bytes = b"LSIT\x01".to_vec();
    bytes.extend(SITE);
    bytes.extend([1, b'a', 1]);
    bytes.extend(1u32.to_le_bytes());
    bytes.extend(AT.seal);
    bytes.extend([0, 1, 0, 0]);
    bytes.extend([0; 6]);
    let usage = ai::Usage::default();
    let record = Record::new(SITE, vec![AT], outcome(Ok(Complete), 1, &usage), &[Unknown]).unwrap();
    assert_eq!(record.encode().unwrap(), bytes);
    let corrupt = |frame: &[u8]| assert!(matches!(Record::decode(frame), Err(Error::Corrupt)));
    for end in 0..bytes.len() {
        corrupt(&bytes[..end]);
    }
    for (index, bad) in [
        (4, 2),
        (37, 0),
        (38, 0xff),
        (38, b' '),
        (39, 4),
        (40, 0),
        (41, 16),
        (76, 16),
        (77, 4),
        (78, 5),
        (80, 2),
    ] {
        let mut frame = bytes.clone();
        frame[index] = bad;
        corrupt(&frame);
    }
    bytes.push(0);
    corrupt(&bytes);
    bytes.resize(LIMIT + 1, 0);
    corrupt(&bytes);
}
