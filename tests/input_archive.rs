//! 从独立保存的确认位置核对历史，不解析或拼装内部编码。
use loushang::{
    ai::{Catalog, Context, Generation, Prepared, Request},
    harness::model_input::{
        Projection,
        archive::{Archive, Checkpoint, Error},
    },
};
use serde_json::json;

const SOURCE: [u8; 32] = [171; 32];
const SITE: [u8; 32] = [205; 32];
const NEXT: [u8; 32] = [239; 32];
const CALL: &str = "private-call";
const TEXT: &str = "private-history\n标题的 \"宽度\"";

fn input(call_id: &str, attempt: u16, text: &str, variant: u32) -> Projection {
    let catalog = Catalog::from_json(include_str!("../data/lab.json")).unwrap();
    let model = catalog.resolve("lab/writer").unwrap();
    Projection::capture(
        Request {
            model,
            context: &Context::user(text),
            generation: &Generation::default(),
            streaming: false,
            schema: None,
        },
        Prepared {
            model: model.id(),
            call_id,
            attempt,
            body: &json!({"private-wire":variant}),
        },
    )
    .unwrap()
}

fn verify(path: &Archive, at: Checkpoint, site: [u8; 32], expected: &Projection) {
    assert_eq!(path.position(at.count), Some(at));
    let record = path.read(at).unwrap();
    assert_eq!(record.site(), site);
    let actual = record.input();
    assert_eq!(actual.call_id(), expected.call_id());
    assert_eq!(actual.attempt(), expected.attempt());
    assert_eq!(actual.logical(), expected.logical());
    assert_eq!(actual.prepared(), expected.prepared());
    assert_eq!(actual.logical_digest(), expected.logical_digest());
    assert_eq!(actual.prepared_digest(), expected.prepared_digest());
}

fn reject_position(path: &Archive, at: Checkpoint) {
    assert_eq!(path.batch(at).unwrap_err(), Error::Position);
    assert_eq!(path.read(at).unwrap_err(), Error::Position);
}

#[test]
fn even_empty_paths_bind_source_and_have_no_readable_batch() {
    assert_eq!(Archive::new([0; 32]).unwrap_err(), Error::Identity);
    let mut path = Archive::new(SOURCE).unwrap();
    let empty = path.checkpoint();
    assert_eq!(empty.count, 0);
    assert_eq!(path.position(0), Some(empty));
    assert_eq!(path.position(1), None);
    assert_eq!(path.position(u32::MAX), None);
    reject_position(&path, empty);
    assert_ne!(Archive::new(NEXT).unwrap().checkpoint(), empty);
    assert_eq!(
        Archive::restore(SOURCE, empty, []).unwrap().checkpoint(),
        empty
    );
    assert_eq!(
        Archive::restore(NEXT, empty, []).unwrap_err(),
        Error::Corrupt
    );
    let first = input(CALL, 1, TEXT, 1);
    assert_eq!(path.append([0; 32], &first), Err(Error::Identity));
    assert_eq!(path.checkpoint(), empty);
    let at = path.append(SITE, &first).unwrap();
    assert_eq!(at.count, 1);
    assert_eq!(path.position(0), Some(empty));
    reject_position(&path, empty);
    reject_position(&path, Checkpoint { count: 2, ..at });
    reject_position(
        &path,
        Checkpoint {
            seal: empty.seal,
            ..at
        },
    );
}

#[test]
fn rejected_attempts_preserve_the_retry_and_cold_restart_restores_all_bindings() {
    let first = input(CALL, 1, TEXT, 1);
    let retry = input(CALL, 2, TEXT, 2);
    let third = input(CALL, 3, TEXT, 2);
    let next = input("next", 1, "新测量", 3);
    let mut path = Archive::new(SOURCE).unwrap();
    assert_eq!(path.append(SITE, &retry), Err(Error::Sequence));
    let a = path.append(SITE, &first).unwrap();
    let bytes = path.batch(a).unwrap().to_vec();
    drop(path);
    let mut cold = Archive::restore(SOURCE, a, [bytes.as_slice()]).unwrap();
    let changed = input(CALL, 2, "替换历史", 1);
    let switched = input("next", 2, TEXT, 1);
    for (site, invalid) in [
        (SITE, &first),
        (NEXT, &first),
        (SITE, &third),
        (NEXT, &retry),
        (SITE, &changed),
        (SITE, &switched),
        (NEXT, &switched),
        (SITE, &next),
    ] {
        assert_eq!(cold.append(site, invalid), Err(Error::Sequence));
        assert_eq!(cold.checkpoint(), a);
        assert_eq!(cold.position(2), None);
        assert_eq!(cold.batch(a).unwrap(), bytes);
        verify(&cold, a, SITE, &first);
    }
    let b = cold.append(SITE, &retry).unwrap();
    let c = cold.append(NEXT, &next).unwrap();
    assert_eq!((b.count, c.count), (2, 3));
    let batches = [a, b, c].map(|at| cold.batch(at).unwrap().to_vec());
    drop(cold);
    let mut restored = Archive::restore(SOURCE, c, batches.iter().map(Vec::as_slice)).unwrap();
    assert_eq!(restored.checkpoint(), c);
    assert_eq!(restored.append(SITE, &third), Err(Error::Sequence));
    assert_eq!(restored.append([4; 32], &first), Err(Error::Sequence));
    assert_eq!(
        restored.append(SITE, &input("fresh", 1, TEXT, 1)),
        Err(Error::Sequence)
    );
    assert_eq!(restored.checkpoint(), c);
    let fresh = input("fresh", 1, TEXT, 1);
    let d = restored.append([4; 32], &fresh).unwrap();
    verify(&restored, d, [4; 32], &fresh);
    verify(&restored, c, NEXT, &next);
    verify(&restored, b, SITE, &retry);
    verify(&restored, a, SITE, &first);
    for (at, bytes) in [a, b, c].into_iter().zip(batches) {
        assert_eq!(restored.batch(at).unwrap(), bytes);
    }
}

#[test]
fn only_the_exact_confirmed_prefix_is_accepted() {
    let mut path = Archive::new(SOURCE).unwrap();
    let first = input(CALL, 1, TEXT, 1);
    let a = path.append(SITE, &first).unwrap();
    let b = path.append(SITE, &input(CALL, 2, TEXT, 2)).unwrap();
    let x = path.batch(a).unwrap();
    let y = path.batch(b).unwrap();
    let mut fork = Archive::restore(SOURCE, a, [x]).unwrap();
    verify(&fork, a, SITE, &first);
    reject_position(&fork, b);
    let other = fork.append(SITE, &input(CALL, 2, TEXT, 3)).unwrap();
    assert_ne!(b, other);
    reject_position(&path, other);
    reject_position(&fork, b);
    let z = fork.batch(other).unwrap();
    assert_eq!(
        Archive::restore(NEXT, b, [x, y]).unwrap_err(),
        Error::Corrupt
    );
    assert_eq!(
        Archive::restore(SOURCE, a, [x, y]).unwrap_err(),
        Error::Corrupt
    );
    let trailing = [y, &[0]].concat();
    for bad in [
        vec![x],
        vec![x, y, y],
        vec![x, x],
        vec![y, x],
        vec![x, z],
        vec![&[], y],
        vec![x, &[]],
        vec![&x[..x.len() - 1], y],
        vec![x, &y[..y.len() - 1]],
        vec![x, &trailing],
    ] {
        assert_eq!(
            Archive::restore(SOURCE, b, bad).unwrap_err(),
            Error::Corrupt
        );
    }
    for i in [0, x.len() / 2, x.len() - 1] {
        let mut changed = x.to_vec();
        changed[i] ^= 1;
        assert_eq!(
            Archive::restore(SOURCE, b, [&changed[..], y]).unwrap_err(),
            Error::Corrupt
        );
    }
}

#[test]
fn diagnostics_do_not_expose_the_private_record_or_its_digests() {
    let first = input(CALL, 1, TEXT, 1);
    let mut path = Archive::new(SOURCE).unwrap();
    let at = path.append(SITE, &first).unwrap();
    let record = path.read(at).unwrap();
    let err = path.append(SITE, &first).unwrap_err();
    let diagnostic = format!("{path:?} {at:?} {record:?} {err:?} {err}");
    for marker in [CALL, "private-wire", "private-history"] {
        assert!(!diagnostic.contains(marker));
    }
    for bytes in [
        SOURCE,
        SITE,
        at.seal,
        first.logical_digest(),
        first.prepared_digest(),
    ] {
        let hex = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert!(!diagnostic.to_ascii_lowercase().contains(&hex));
        assert!(!diagnostic.contains(&format!("{bytes:?}")));
    }
}

#[test]
fn identical_views_still_have_three_distinct_attempts() {
    let mut path = Archive::new(SOURCE).unwrap();
    let inputs = [1, 2, 3].map(|n| input(CALL, n, TEXT, 1));
    let positions = inputs.each_ref().map(|p| path.append(SITE, p).unwrap());
    assert_eq!(positions.map(|at| at.count), [1, 2, 3]);
    let batches = positions.map(|at| path.batch(at).unwrap());
    let cold = Archive::restore(SOURCE, positions[2], batches).unwrap();
    for (at, expected) in positions.into_iter().zip(&inputs).rev() {
        verify(&cold, at, SITE, expected);
    }
}
