//! Facts for the current repair. A check says which workspace was checked.
//! repair.v1 cannot attest that it covers a subsequently amended task.
use super::{Evidence, METHOD};
use crate::harness::{
    Action, Session,
    work::{Stage, Work},
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Repair {
    work: Work,
    expected: Option<String>,
    contents: BTreeMap<String, (String, String)>,
    passed: bool,
    done: bool,
    revised: bool,
}

pub(super) fn project(session: &Session, current: &str, active: &str) -> Work {
    let mut repair = Repair::default();
    for entry in session.since(0).unwrap_or_default() {
        match &entry.action {
            Action::Begin { .. } => {
                repair = Repair::default();
                repair.work.begin = entry.sequence;
            }
            Action::Input(_) => repair.revised = true,
            Action::Result {
                content, failed, ..
            } => repair.result(entry.sequence, content, *failed, active),
            Action::Finish { success, .. } => repair.done = *success,
            _ => {}
        }
    }
    repair.work.method = active.into();
    repair.work.stage = repair.stage(current);
    repair.work
}

impl Repair {
    fn result(&mut self, sequence: u64, content: &str, failed: bool, active: &str) {
        self.passed = false;
        match serde_json::from_str(content) {
            Ok(Evidence::Checked {
                method,
                input,
                passed,
                ..
            }) if active == METHOD && method == active && passed != failed => {
                self.checked(sequence, input, passed)
            }
            Ok(Evidence::Written {
                method,
                input,
                output,
                path,
                before,
                after,
                ..
            }) if method == active && !failed => {
                if self.expected.as_ref() != Some(&input) {
                    self.work.baseline = None;
                }
                self.expected = Some(output);
                self.contents
                    .entry(path)
                    .and_modify(|pair| pair.1 = after.clone())
                    .or_insert((before, after));
                self.work.changes.push(sequence);
                self.work.check = None;
            }
            _ => self.work.baseline = None,
        }
    }

    fn checked(&mut self, sequence: u64, input: String, passed: bool) {
        self.work.check = Some(sequence);
        if passed {
            self.passed = self.expected.as_ref() == Some(&input);
        } else if self.work.changes.is_empty() {
            self.work.baseline = Some(sequence);
            self.expected = Some(input);
        }
    }

    fn stage(&self, current: &str) -> Stage {
        if self.work.changes.is_empty() {
            return Stage::Open;
        }
        if self.expected.as_deref() != Some(current) {
            return Stage::Stale;
        }
        if self.done
            && !self.revised
            && self.work.baseline.is_some()
            && self.passed
            && self
                .contents
                .values()
                .any(|(before, after)| before != after)
        {
            Stage::Verified
        } else {
            Stage::Changed
        }
    }
}
