use loushang::foundation::json::{Error, Json, Kind, Limits};

const MAX: Limits = Limits {
    bytes: 8_388_608,
    depth: 96,
    values: 131_072,
};

#[test]
fn syntactic_boundaries_are_distinct_from_budgets() {
    let limits = Limits {
        depth: 2,
        values: 2,
        ..MAX
    };
    for (input, expected) in [
        (r#"{"x":0,"\u0078":[]}"#, Error::DuplicateKey),
        (r#"{"x":0,"y":[]}"#, Error::Values),
        (r#"{"x":0,"y":}"#, Error::Syntax),
        ("[[],]", Error::Syntax),
        ("[[1]]", Error::Depth),
        ("[1,t]", Error::Values),
    ] {
        assert_eq!(Json::decode(input.as_bytes(), limits), Err(expected));
    }
    let one = Limits {
        values: 1,
        ..limits
    };
    assert_eq!(Json::decode(b"[1]", one), Err(Error::Values));
    Json::decode(b"[ ]", one).unwrap();
    assert_eq!(
        Json::decode(b"???", Limits { bytes: 2, ..one }),
        Err(Error::Bytes)
    );
}

#[test]
fn zero_with_extreme_exponents_stays_exact() {
    for prefix in ["-0e+", "-0E-", "0.00e+", "-0.000E-"] {
        let text = format!("{prefix}{}", "9".repeat(128 - prefix.len()));
        let number = Json::new(Kind::Number(text.clone()), MAX).unwrap();
        assert_eq!(number, Json::decode(text.as_bytes(), MAX).unwrap());
        assert_eq!(number.encode(MAX).unwrap(), text);
        let larger = text + "0";
        assert_eq!(Json::decode(larger.as_bytes(), MAX), Err(Error::Number));
        assert_eq!(Json::new(Kind::Number(larger), MAX), Err(Error::Number));
    }
    for text in [
        "1e-2147483648",
        "10e2147483647",
        "-1.0e-9999999999999999999999999",
        "1e9999999999999999999999999",
    ] {
        assert_eq!(Json::decode(text.as_bytes(), MAX), Err(Error::Number));
        assert_eq!(
            Json::new(Kind::Number(text.into()), MAX),
            Err(Error::Number)
        );
    }
}

#[test]
fn worst_case_escaping_and_retry_do_not_change_the_value() {
    assert_eq!(
        Json::new(Kind::String("\0".repeat(2 << 20)), MAX),
        Err(Error::Bytes)
    );
    // 8 MiB 刚好容纳一对引号和完整的六字节转义。
    let count = (MAX.bytes - 2) / 6;
    let value = Json::new(Kind::String("\0".repeat(count)), MAX).unwrap();
    let low = Limits {
        bytes: MAX.bytes - 1,
        ..MAX
    };
    assert_eq!(value.encode(low), Err(Error::Bytes));
    let encoded = value.encode(MAX).unwrap();
    assert_eq!(encoded.len(), MAX.bytes);
    assert_eq!(Json::decode(encoded.as_bytes(), MAX).unwrap(), value);
    let key = vec![("\0".repeat(1024), Json::new(Kind::Null, MAX).unwrap())];
    assert_eq!(
        Json::new(
            Kind::Object(key),
            Limits {
                bytes: 1024 + 9,
                ..MAX
            }
        ),
        Err(Error::Bytes)
    );
}

#[test]
fn deep_objects_clone_fail_and_drop_on_a_one_mib_stack() {
    std::thread::Builder::new()
        .stack_size(1 << 20)
        .spawn(|| {
            let text = format!(
                "{}true{}",
                r#"{"k":"#.repeat(MAX.depth - 1),
                "}".repeat(MAX.depth - 1)
            );
            let original = Json::decode(text.as_bytes(), MAX).unwrap();
            let copy = original.clone();
            assert_eq!(copy, original);
            drop(original);
            let partial = &text.as_bytes()[..text.len() - 1];
            assert_eq!(Json::decode(partial, MAX), Err(Error::Syntax));
            assert_eq!(
                Json::new(Kind::Array(vec![copy.clone()]), MAX),
                Err(Error::Depth)
            );
            assert_eq!(copy.encode(MAX).unwrap(), text);
            drop(copy);
        })
        .unwrap()
        .join()
        .unwrap();
}

#[test]
fn invalid_number_drafts_cannot_inject_more_fields_or_tokens() {
    for token in [
        "1.0\n",
        "-01",
        "1.e3",
        "1e--1",
        "-",
        "0X01",
        r#"0,"other":1"#,
        "[]",
        "-NaN",
        "true",
        "1\u{a0}",
        "١",
        "++0",
    ] {
        assert_eq!(
            Json::new(Kind::Number(token.into()), MAX),
            Err(Error::Number)
        );
    }
}

#[test]
fn object_with_reserved_keys_is_never_interpreted_as_a_scalar() {
    let source =
        r#"{"$serde_json::private::RawValue":"invalid","$serde_json::private::Number":0.5}"#;
    let parsed = Json::decode(source.as_bytes(), MAX).unwrap();
    assert!(matches!(parsed.kind(), Kind::Object(items) if items.len()==2));
    assert_eq!(parsed.encode(MAX).unwrap(), source);
}
