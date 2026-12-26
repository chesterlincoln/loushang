//! 原型 v1 的固定样本与独立保管的合成库。生产环境须按现行授权向原库取证。
use loushang::harnesswork::{attempts::*, rebuild::*, *};
pub const HISTORY: &[u8] = include_bytes!("completed.v1");
const ORIGINAL: [u8; 16] = [
    108, 26, 105, 16, 154, 190, 67, 64, 151, 87, 255, 152, 246, 6, 243, 58,
];
pub fn trusted_mark() -> Mark {
    Mark {
        ledger: ORIGINAL,
        work: admission().work,
        sequence: 25,
        digest: [
            83, 183, 37, 31, 125, 153, 248, 110, 70, 57, 43, 172, 223, 238, 59, 19, 67, 57, 163,
            122, 164, 58, 234, 229, 52, 160, 209, 220, 252, 231, 16, 125,
        ],
    }
}
pub fn admission() -> Admission {
    Admission {
        operation: "enroll".into(),
        work: WorkId {
            scope: Scope {
                product: "stock".into(),
                workspace: "north".into(),
            },
            id: "stock-2".into(),
        },
        target: "audit-year".into(),
        revision: 4,
        batch: "spring".into(),
        method: "count".into(),
        method_revision: 2,
        binding: "frozen-4".into(),
        steps: ["produce", "review"]
            .map(|id| Step {
                id: id.into(),
                role: id.into(),
            })
            .to_vec(),
        origins: ["one", "two"]
            .map(|s| Origin {
                store: "primary".into(),
                session: s.into(),
                branch: "main".into(),
            })
            .to_vec(),
    }
}
pub fn inventory(v: &str) -> Artifact {
    Artifact {
        id: "inventory".into(),
        version: v.into(),
    }
}

pub struct Sample(pub Artifact);
impl Sample {
    fn original<T>(&self, value: T) -> Original<T> {
        Original {
            ledger: ORIGINAL,
            work: admission().work,
            value,
        }
    }
}
impl ArchiveReader for Sample {
    fn admission(&self, _: &WorkId) -> Result<Original<Admission>, Issue> {
        Ok(self.original(admission()))
    }
    fn current(&self, _: &WorkId) -> Result<Original<Artifact>, Issue> {
        Ok(self.original(self.0.clone()))
    }
    fn read(&self, s: &Source) -> Result<Original<Observation>, Issue> {
        use ObservationResult::*;
        let (pos, attempt, subject, result) = match s.position {
            1 => (1, 2, None, Failed(Failure::Execution)),
            2 => (2, 6, None, Produced(inventory("r1"))),
            3 => (
                3,
                10,
                Some(9),
                Checked {
                    artifact: inventory("r1"),
                    verdict: Verdict::Rejected,
                },
            ),
            4 => (4, 14, None, Produced(inventory("r2"))),
            5 => (
                5,
                18,
                Some(17),
                Checked {
                    artifact: inventory("r2"),
                    verdict: Verdict::Passed,
                },
            ),
            _ => return Err(Issue::Missing),
        };
        let check = subject.is_some();
        let source = Source {
            work: admission().work,
            origin: admission().origins[usize::from(check)].clone(),
            position: pos,
            version: format!("v-{attempt}"),
        };
        if source != *s {
            return Err(Issue::Missing);
        }
        Ok(self.original(Observation {
            source,
            attempt,
            subject,
            result,
            actor: if check { "reviewer" } else { "worker" }.into(),
            effect: format!("effect-{}", attempt - 1),
        }))
    }
}
