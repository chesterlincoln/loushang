use super::*;

fn entry(sequence: usize, action: Action) -> Entry {
    Entry {
        sequence,
        operation: format!("op{sequence}"),
        action,
        expected: sequence as u64 - 1,
        source: "desk".into(),
        id: "books".into(),
        release: sequence as u32,
        sha256: digest(&[sequence as u8]),
        observed: digest(&[sequence as u8]),
        result: Terminal::Committed(sequence as u64),
    }
}

fn index() -> Index {
    Index {
        version: 1,
        product: "p".into(),
        workspace: "w".into(),
        entries: vec![entry(1, Action::Install), entry(2, Action::Update)],
    }
}

fn rejects(change: impl FnOnce(&mut Index)) {
    let mut book = index();
    change(&mut book);
    // 重算整份摘要，使错误只能由格式和回放规则发现。
    assert_eq!(decode(&seal(&book).unwrap(), "p", "w"), Err(Error::Damaged));
}

#[test]
fn replay_checks_order_transition_and_identity() {
    let rows = decode(&seal(&index()).unwrap(), "p", "w").unwrap();
    assert_eq!(rows[1].outcome, Ok(2));
    rejects(|b| b.entries[1].operation = "op1".into());
    rejects(|b| b.entries[1].sequence = 4);
    rejects(|b| b.entries[1].expected = 0);
    rejects(|b| b.entries[1].result = Terminal::Committed(7));
    rejects(|b| b.entries[1].observed = digest(b"different"));
    rejects(|b| b.entries[1].action = Action::Repair);
    rejects(|b| b.entries[1].source = "other".into());
    rejects(|b| b.entries[1].result = Terminal::Refused(Refusal::Stale));
    rejects(|b| {
        b.entries[1].result = Terminal::Refused(Refusal::Package {
            at: "/private".into(),
        })
    });
}

#[test]
fn format_is_strict_even_for_valid_checksums() {
    rejects(|b| b.version = 2);
    let bytes = seal(&index()).unwrap();
    let mut text = std::str::from_utf8(&bytes[64..]).unwrap().to_owned();
    text.insert_str(1, "\"extra\":42,");
    let extended = format!("{}{text}", digest(text.as_bytes()));
    assert_eq!(parse(extended.as_bytes()).err(), Some(Error::Damaged));
    let mut corrupt = bytes;
    corrupt[0] ^= 1;
    assert_eq!(parse(&corrupt).err(), Some(Error::Damaged));
}
