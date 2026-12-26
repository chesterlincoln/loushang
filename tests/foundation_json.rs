use loushang::foundation::json::Error;
use loushang::foundation::json::{Error::*, Json, Kind, Limits};

fn parse(s: &str) -> Result<Json, Error> {
    Json::decode(s.as_bytes(), Limits::default())
}
fn compact(v: &Json) -> String {
    v.encode(Limits::default()).unwrap()
}
#[test]
fn one_complete_owned_value() {
    let bytes = " \t{ \"z\" : [null, false,true, \"文\\n\"],\"a\": {\"x\":1} }\r\n"
        .as_bytes()
        .to_vec();
    let value = Json::decode(&bytes, Limits::default()).unwrap();
    drop(bytes);
    let copy = value.clone();
    drop(value);
    assert_eq!(
        compact(&copy),
        r#"{"z":[null,false,true,"文\n"],"a":{"x":1}}"#
    );
    assert_eq!(parse(&compact(&copy)).unwrap(), copy);
    assert_ne!(parse(r#"{"z":1,"a":2}"#), parse(r#"{"a":2,"z":1}"#));
    assert_ne!(parse("1"), parse("1.0"));
    assert_eq!(parse(r#""\u00e9""#), parse("\"é\""));
}
#[test]
fn compare_keys_after_decoding_in_each_object() {
    for s in [
        r#"{"a":1,"a":2}"#,
        r#"[{"a":1,"\u0061":2}]"#,
        r#"{"😀":1,"\ud83d\ude00":null}"#,
        r#"{"x":1,"x":"#,
    ] {
        assert_eq!(parse(s), Err(DuplicateKey));
    }
    parse(r#"{"é":1,"e\u0301":2,"A":3,"a":4,"b":{"a":5}}"#).unwrap();
    let null = parse("null").unwrap();
    assert_eq!(
        Json::new(
            Kind::Object(vec![("a".into(), null.clone()), ("a".into(), null)]),
            Limits::default()
        ),
        Err(DuplicateKey)
    );
}
#[test]
fn reject_invalid_frames_and_tokens() {
    for s in [
        "",
        " ",
        "{}[]",
        "1 2",
        "[",
        "[truefalse]",
        "[1,]",
        r#"{"a":}"#,
        r#"{"a":0,}"#,
        r#"{"a":true "b":false}"#,
        r#"{1:0}"#,
        "01",
        "-.1",
        "1.",
        "1e-",
        "1e",
        "+1",
        "NaN",
        "Infinity",
        "/*x*/0",
        "\u{feff}null",
        "true\u{000b}",
        r#""\ud800""#,
        r#""\udfff""#,
        r#""\x22""#,
    ] {
        assert_eq!(parse(s), Err(Syntax), "{s}");
    }
    assert_eq!(Json::decode(b"\"\xff\"", Limits::default()), Err(Syntax));
}
#[test]
fn exact_numeric_policy_does_not_confuse_objects() {
    for s in [
        "-0",
        "0",
        "-9223372036854775808",
        "18446744073709551615",
        "9007199254740993",
        "1e+2",
        "1.00e2",
        "0.1",
        "-0.3",
        "-0e999999999999999999999999",
        "5e-324",
        "1.7976931348623157e308",
    ] {
        let j = parse(s).unwrap();
        assert!(matches!(j.kind(),Kind::Number(n) if n==s));
        assert_eq!(compact(&j), s);
        assert_eq!(
            Ok(j),
            Json::new(Kind::Number(s.to_owned()), Limits::default())
        );
    }
    let object = r#"{"$serde_json::private::Number":"1"}"#;
    let j = parse(object).unwrap();
    assert!(matches!(j.kind(), Kind::Object(_)));
    assert_eq!(compact(&j), object);
    for s in [
        "18446744073709551616",
        "-9223372036854775809",
        "0.10000000000000001",
        "9007199254740993.0",
        "1e400",
        "1e-400",
    ] {
        assert_eq!(parse(s), Err(Number), "{s}");
        assert_eq!(
            Json::new(Kind::Number(s.into()), Limits::default()),
            Err(Number)
        );
    }
    for s in [
        "", " 1", "1 ", "null", "01", "NaN", "1,false", "0]", "1.2.3",
    ] {
        assert_eq!(
            Json::new(Kind::Number(s.into()), Limits::default()),
            Err(Number)
        );
    }
    let token = format!("0.{}", "0".repeat(126));
    parse(&token).unwrap();
    assert_eq!(parse(&(token + "0")), Err(Number));
}
#[test]
fn count_utf8_input_and_escaped_output_independently() {
    let exact = Limits {
        bytes: 5,
        depth: 1,
        values: 1,
    };
    let j = Json::decode("\"文\"".as_bytes(), exact).unwrap();
    assert_eq!(Json::decode(" \"文\"".as_bytes(), exact), Err(Bytes));
    assert_eq!(j.encode(Limits { bytes: 4, ..exact }), Err(Bytes));
    assert_eq!(j.encode(exact).unwrap(), "\"文\"");
    assert_eq!(Json::new(Kind::String("\0".into()), exact), Err(Bytes));
    let nul = Json::new(Kind::String("\0".into()), Limits { bytes: 8, ..exact }).unwrap();
    assert_eq!(compact(&nul), r#""\u0000""#);
}
#[test]
fn count_root_and_containers_but_not_keys() {
    let exact = Limits {
        bytes: 128,
        depth: 3,
        values: 4,
    };
    let low = Limits { depth: 2, ..exact };
    let few = Limits { values: 3, ..exact };
    let bytes = br#"{"k":[0,null]}"#;
    let j = Json::decode(bytes, exact).unwrap();
    assert_eq!(Json::decode(bytes, low), Err(Depth));
    assert_eq!(j.encode(low), Err(Depth));
    assert_eq!(Json::decode(bytes, few), Err(Values));
    assert_eq!(j.encode(few), Err(Values));
    assert_eq!(Json::new(Kind::Array(vec![j.clone()]), exact), Err(Depth));
    assert_eq!(
        Json::new(Kind::Array(vec![j]), Limits { depth: 4, ..exact }),
        Err(Values)
    );
    let root = Limits {
        values: 1,
        depth: 1,
        ..exact
    };
    assert_eq!(Json::decode(b"[0]", root), Err(Depth));
    assert_eq!(Json::decode(b"[", root), Err(Syntax));
    Json::decode(b"{}", root).unwrap();
}
#[test]
fn invalid_limits_and_maxima() {
    let max = Limits {
        bytes: 8_388_608,
        depth: 96,
        values: 131_072,
    };
    let normal = Limits::default();
    assert_eq!(
        (normal.bytes, normal.depth, normal.values),
        (1_048_576, 64, 65_536)
    );
    for bad in [
        Limits { bytes: 0, ..max },
        Limits { depth: 0, ..max },
        Limits { values: 0, ..max },
        Limits {
            bytes: max.bytes + 1,
            ..max
        },
        Limits {
            values: max.values + 1,
            ..max
        },
        Limits {
            depth: max.depth + 1,
            ..max
        },
    ] {
        assert_eq!(Json::decode(b"!", bad), Err(InvalidLimits));
        assert_eq!(Json::new(Kind::Null, bad), Err(InvalidLimits));
        assert_eq!(parse("0").unwrap().encode(bad), Err(InvalidLimits));
    }
    let deep = |d: usize| format!("{}0{}", "[".repeat(d - 1), "]".repeat(d - 1));
    let wide = |n: usize| format!("[{}0]", "0,".repeat(n - 2));
    for (generate, n, err) in [
        (deep as fn(usize) -> String, 96, Depth),
        (wide, 131_072, Values),
    ] {
        let s = generate(n);
        let j = Json::decode(s.as_bytes(), max).unwrap();
        assert_eq!(j.clone().encode(max).unwrap(), s);
        assert_eq!(Json::decode(generate(n + 1).as_bytes(), max), Err(err));
    }
    let mut full = vec![b' '; max.bytes];
    full[0] = b'0';
    Json::decode(&full, max).unwrap();
    full.push(b' ');
    assert_eq!(Json::decode(&full, max), Err(Bytes));
}
#[test]
fn diagnostics_never_echo_content() {
    let err = parse(r#"{"credential":0,"credential":1}"#).unwrap_err();
    assert!(!format!("{err} {err:?}").contains("credential"));
    let ok = parse(r#"{"credential":1}"#).unwrap();
    assert!(!format!("{ok:?}").contains("credential"));
}
