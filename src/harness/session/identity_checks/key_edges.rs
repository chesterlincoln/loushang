use super::*;

#[test]
fn exact_shape_is_reserved_and_opaque_names_can_coexist() {
    let mut session = Session::memory(Binding {
        session: "id".into(),
        product: "test".into(),
        workspace: "private".into(),
        model: "offline".into(),
    });
    session.apply("ask", Begin { prompt: "q".into() }).unwrap();
    let key = |n| format!("{}.{:064x}", "a".repeat(64), n);
    let submit = |calls| Assistant {
        text: String::new(),
        calls,
    };
    assert_eq!(
        session.apply("pair", submit(vec![key(1), key(2)])),
        Err(Error::Conflict)
    );
    let mut local = vec![key(1)];
    for opaque in [
        "A".repeat(64),
        "b".repeat(63),
        "b".repeat(65),
        "中".repeat(22),
        format!("{}.{}", "b".repeat(64), "x"),
    ] {
        local.push(format!("{}.{}", "a".repeat(64), opaque));
    }
    let receipt = session.apply("pair", submit(local)).unwrap();
    assert!(receipt.fresh && !receipt.permits_execution());
}
