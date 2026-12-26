//! 受信阅读室。清单只选择操作，词表和索引由产品实现并限于本会话。
use loushang::harness::plugins::{
    assembly::Reject,
    instances::{Error, Fault, Instance, Request, Runtime},
    manifest::{Candidate, Directory},
};

const LEXICON: &[u8] = br#"{"version":1,"id":"words","capabilities":[{"name":"terms","description":"dictionary","operation":"lexicon"}]}"#;
const SEARCH: &[u8] = br#"{"version":1,"id":"book","dependencies":["words"],"capabilities":[{"name":"find","description":"lookup pages","operation":"lookup"}]}"#;

struct Index(Vec<String>);

impl Instance for Index {
    type Data = [String];

    fn data(&self) -> &[String] {
        &self.0
    }

    fn invoke(&mut self, query: Request<'_>) -> Result<String, Fault> {
        match query.operation {
            "lookup" => self
                .0
                .iter()
                .find(|line| line.starts_with(query.input))
                .cloned()
                .ok_or(Fault::InvalidInput),
            "lexicon" => Ok(self.0.join("、")),
            _ => Err(Fault::Unsupported),
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempfile::tempdir()?;
    std::fs::write(root.path().join("book.json"), SEARCH)?;

    // 固定策略仅认可专用目录中的这个来源以及下列两份独立已知内容。
    let files = Directory::open(root.path())?;
    let local = files.inspect("book.json")?;
    let approved = Candidate::builtin("expected", SEARCH)?;
    let words = Candidate::builtin("library", LEXICON)?;
    let mut host = Runtime::<Index>::new(&["lookup", "lexicon"])?;
    let plan = host.prepare(vec![
        files.inspect("book.json")?,
        Candidate::builtin("library", LEXICON)?,
    ])?;
    // 单写者在本次计划上核准并签发许可。真实产品还要核对当次批准人、原回答和工厂版本。
    let grants = vec![
        plan.grant(local.source(), approved.revision(), &["lookup"])?,
        plan.grant(words.source(), words.revision(), &["lexicon"])?,
    ];
    host.replace(
        plan,
        grants,
        |_, group| {
            if group.len() == 2
                && group[0].revision() == words.revision()
                && group[1].revision() == approved.revision()
            {
                Ok(())
            } else {
                Err(Reject::Product)
            }
        },
        |item, dependencies| match (item.revision().id.as_str(), dependencies) {
            ("words", []) => Ok(Index(vec!["借阅".into(), "内部".into()])),
            ("book", [dictionary]) => Ok(Index(
                dictionary
                    .data
                    .iter()
                    .enumerate()
                    .map(|(i, key)| format!("{key} 第{}页", i + 1))
                    .collect(),
            )),
            _ => Err(Fault::Unsupported),
        },
    )?;
    let find = host.bind("find")?;
    let permit = |item: &Candidate, q: Request<'_>| {
        if item.source() == local.source()
            && item.revision() == approved.revision()
            && q.operation == "lookup"
            && q.name == "find"
            && q.input == "借阅"
        {
            Ok(())
        } else {
            Err(Reject::Product)
        }
    };
    let page = host.invoke(&find, "借阅", permit)?;
    assert_eq!(page, "借阅 第1页");
    println!("{page}");
    assert_eq!(
        host.invoke(&find, "内部", permit),
        Err(Error::Rejected(Reject::Product))
    );
    host.revoke();
    assert_eq!(host.invoke(&find, "借阅", permit), Err(Error::Stale));
    println!("内部查询被拒绝，撤权后旧查询句柄失效");
    Ok(())
}
