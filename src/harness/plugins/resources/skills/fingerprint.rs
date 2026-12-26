//! 本版内的摘要。字段顺序固定，变长字段计长，枚举显式标记。无跨版本编码承诺。
use super::*;
use sha2::{Digest, Sha256};

struct Fields(Sha256);

impl Fields {
    fn number(&mut self, n: usize) {
        self.0.update((n as u64).to_le_bytes());
    }

    fn bytes(&mut self, bytes: &[u8]) {
        self.number(bytes.len());
        self.0.update(bytes);
    }

    fn rank(&mut self, rank: Option<Rank>) {
        match rank {
            None => self.bytes(b"none"),
            Some(Rank::Temporary) => self.bytes(b"temporary"),
            Some(Rank::Project(n)) => {
                self.bytes(b"project");
                self.number(n.into());
            }
            Some(Rank::User) => self.bytes(b"user"),
        }
    }

    fn finish(self) -> String {
        format!("{:x}", self.0.finalize())
    }
}

pub(super) fn root(rank: Rank, path: &[u8]) -> String {
    let mut h = Fields(Sha256::new());
    h.bytes(b"skill-root/v1");
    h.rank(Some(rank));
    h.bytes(path);
    h.finish()
}

pub(super) fn selection(r: &Report) -> String {
    let mut h = Fields(Sha256::new());
    h.bytes(b"skill-selection/v1");
    for n in [
        r.policy.depth,
        r.policy.entries,
        r.policy.bytes,
        r.policy.matches,
        r.entries_seen,
        r.bytes_seen,
        r.matches_seen,
        r.depth_boundaries,
    ] {
        h.number(n);
    }
    h.number(r.complete.into());
    h.rank(r.barrier);
    h.number(r.roots.len());
    for root in &r.roots {
        h.bytes(root.key.as_bytes());
        h.rank(Some(root.rank));
        h.number(root.required.into());
        h.bytes(match root.coverage {
            Coverage::Complete => b"complete",
            Coverage::Absent => b"absent",
            Coverage::Skipped => b"skipped",
            Coverage::Incomplete(Limit::Entries) => b"entries",
            Coverage::Incomplete(Limit::Bytes) => b"bytes",
            Coverage::Incomplete(Limit::Matches) => b"matches",
            Coverage::Incomplete(Limit::Rules) => b"rules",
        });
    }
    h.number(r.sources.len());
    for origin in &r.sources {
        match &origin.source {
            Source::Builtin(tag) => {
                h.bytes(b"builtin");
                h.bytes(tag.as_bytes());
            }
            Source::Local { directory, name } => {
                h.bytes(b"local");
                h.bytes(directory.as_bytes());
                h.bytes(name.as_bytes());
            }
        }
        h.bytes(origin.revision.id.as_bytes());
        h.bytes(origin.revision.digest.as_bytes());
        h.number(origin.dependencies.len());
        for dep in &origin.dependencies {
            h.bytes(dep.as_bytes());
        }
        h.number(origin.root.map_or(0, |n| n + 1));
        h.bytes(origin.relative.as_deref().unwrap_or_default().as_bytes());
        h.number(origin.admit.into());
    }
    h.number(r.entries.len());
    for e in &r.entries {
        h.number(e.owner);
        h.bytes(e.name.as_bytes());
        h.bytes(e.kind.operation().as_bytes());
        h.bytes(e.description.as_bytes());
        h.number(e.manual_only.into());
        h.number(e.bytes);
        h.bytes(e.digest.as_bytes());
        h.bytes(match e.state {
            State::Selected => b"selected",
            State::Suppressed => b"suppressed",
            State::Conflict => b"conflict",
            State::Shadowed => b"shadowed",
        });
    }
    h.finish()
}
