use loushang::clients::*;
#[test]
fn approvals_need_one_positive_integer_and_cannot_be_pasted_as_a_chain() {
    for s in [
        ":yes",
        ":yes 0",
        ":yes -1",
        ":no 12\n:yes 13",
        ":quit and send",
        ":resolve ",
    ] {
        assert!(parse(s).is_err(), "{s}")
    }
    assert_eq!(parse(":yes 21"), Ok(Intent::Decide(21, true)));
    assert_eq!(parse(":no 21"), Ok(Intent::Decide(21, false)));
    assert_eq!(parse("yes"), Ok(Intent::Send("yes".into())));
    assert_eq!(parse(":cancel"), Ok(Intent::Cancel));
    assert_eq!(parse(":quit"), Ok(Intent::Quit));
}
#[test]
fn output_is_inert_and_readable() {
    assert_eq!(safe("中文\n\x1b[2J\u{202e}"), "中文\n\\u{1b}[2J\\u{202e}");
}
