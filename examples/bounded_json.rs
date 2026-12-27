//! 读取清单修订并生成检查回执。格式检查不启用插件。
//! 使用 cargo run --frozen -p loushang --example bounded_json。
//! 实际接收消息时要先限制读取量，避免截断或提前分配超大缓冲区。
use loushang::foundation::json::{Error, Json, Kind, Limits};
use std::io::{self, Write};

fn inspect(input: &[u8]) -> Result<String, Box<dyn std::error::Error>> {
    let limits = Limits {
        bytes: 4096,
        depth: 8,
        values: 64,
    };
    let manifest = Json::decode(input, limits)?;
    let Kind::Object(fields) = manifest.kind() else {
        return Err("清单须为对象".into());
    };
    let [(name, value)] = fields.as_slice() else {
        return Err("只接受一个修订字段".into());
    };
    let Kind::Number(text) = value.kind() else {
        return Err("修订须为整数".into());
    };
    if name != "revision" || text.parse::<u64>().is_err() {
        return Err("未知字段或修订无效".into());
    }
    let receipt = Json::new(
        Kind::Object(vec![("checked_revision".into(), value.clone())]),
        limits,
    )?;
    Ok(receipt.encode(limits)?)
}

fn check_revisions(output: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    writeln!(output, "{}", inspect(br#"{"revision":9007199254740993}"#)?)?;
    for input in [
        br#"{"revision":1,"\u0072evision":2}"#.as_slice(),
        br#"{"revision":1.0}"#,
    ] {
        match inspect(input) {
            Ok(_) => return Err("意外接受无效清单".into()),
            Err(e) => writeln!(output, "拒绝清单，{e}")?,
        }
    }
    Ok(())
}

fn retry_encoding(output: &mut impl Write) -> Result<(), Box<dyn std::error::Error>> {
    // 按较小的下游限额尝试编码。如有其他允许的通道，原值仍可重用。
    let note = Json::new(Kind::String("文".into()), Limits::default())?;
    let small = Limits {
        bytes: 4,
        ..Limits::default()
    };
    match note.encode(small) {
        Err(Error::Bytes) => writeln!(output, "输出超限，保留原值")?,
        Err(other) => return Err(other.into()),
        Ok(_) => return Err("意外接受超限输出".into()),
    }
    writeln!(output, "{}", note.encode(Limits { bytes: 5, ..small })?)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut output = io::stdout().lock();
    check_revisions(&mut output)?;
    retry_encoding(&mut output)?;
    output.flush()?;
    Ok(())
}
