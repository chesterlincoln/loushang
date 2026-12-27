//! 受信阅读室宿主已独立选定索引和书目版次，仅预检，不执行 read。
use loushang::harness::plugins::{
    author::{Pin, verify},
    composition::*,
};
use std::io::{self, Write};

const INDEX:&[u8]=br#"{"bundle_version":1,"engine_api":1,"manifest":{"id":"index","release":1,"capabilities":[{"id":"library.index","abi":1,"implementation":"find"}],"implementations":[{"id":"find","operation":"read"}],"resources":[],"dependencies":[],"permissions":["read"]},"files":[]}"#;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let index_pin = Pin {
        id: "index".into(),
        release: 1,
        sha256: "880dc077216133e4a2e99e2323a3c4b24f4696ce89e96831e8a3e552c6aa62ec".into(),
    };
    let review_pin = Pin {
        id: "review".into(),
        release: 2,
        sha256: "635c7e2ef730f00b5be2a08379d2f55849201b08ae150b5e600bb30db8762d0f".into(),
    };
    let index = verify(INDEX, Some(&index_pin))?;
    let review = verify(
        include_bytes!("../data/resources/review.bundle"),
        Some(&review_pin),
    )?;
    let picks = [
        Pick {
            artifact: &review,
            origin: Origin::Local,
            layer: Layer::Workspace,
        },
        Pick {
            artifact: &index,
            origin: Origin::Builtin,
            layer: Layer::Product,
        },
    ];
    let slots = [Slot {
        name: "queries",
        mode: Mode::Aggregate,
        permits: &[
            Permit {
                pin: &index_pin,
                origin: Origin::Builtin,
                layer: Layer::Product,
                capability: "library.index",
                abi: 1,
                rank: None,
            },
            Permit {
                pin: &review_pin,
                origin: Origin::Local,
                layer: Layer::Workspace,
                capability: "books.lookup",
                abi: 1,
                rank: None,
            },
        ],
    }];
    let mut out = io::stdout().lock();
    match resolve(&picks[..1], &slots) {
        Err(Error::Missing(Site(0, 0))) => writeln!(out, "书目缺索引，补入后重试。")?,
        _ => return Err("依赖诊断与预期不符".into()),
    }
    let preview = resolve(&picks, &slots).map_err(|error| format!("组合失败 {error:?}"))?;
    report(preview, out)
}

fn report(preview: Preview<'_>, mut out: impl Write) -> Result<(), Box<dyn std::error::Error>> {
    for p in preview.packages {
        let pin = p.artifact.pin();
        writeln!(out, "{} v{}", pin.id, pin.release)?;
    }
    for b in preview.bindings {
        writeln!(out, "{} {}", b.slot, b.permit.capability)?;
    }
    writeln!(out, "仅预检，未加载、未授权。")?;
    out.flush()?;
    Ok(())
}
