//! 一次决定用户可选的名字。只有原生胜者转为内部装配项，包始终整组预检。
use super::super::package::Body;
use super::*;
use plugins::{Contribution, Manifest, manifest::Candidate};
use std::collections::BTreeMap;
fn copy_source(source: &Source) -> Source {
    match source {
        Source::Builtin(k) => Source::Builtin(k.clone()),
        Source::Local { directory, name } => Source::Local {
            directory: directory.clone(),
            name: name.clone(),
        },
    }
}

impl Report {
    pub(super) fn add_packages(&mut self, packages: &[super::super::Info]) {
        for info in packages {
            let owner = self.sources.len();
            self.sources.push(Origin {
                source: copy_source(&info.source),
                revision: info.revision.clone(),
                dependencies: info.dependencies.clone(),
                root: None,
                relative: None,
                admit: true,
            });
            for item in &info.items {
                self.entries.push(Entry {
                    owner,
                    name: item.name.clone(),
                    kind: item.kind,
                    description: item.description.clone(),
                    manual_only: false,
                    bytes: item.bytes,
                    digest: item.digest.clone(),
                    state: State::Selected,
                    route: item.name.clone(),
                });
            }
        }
    }
    pub(super) fn select(&mut self) -> Result<(), Error> {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, e) in self.entries.iter_mut().enumerate() {
            let rank = self.sources[e.owner].root.map(|r| self.roots[r].rank);
            if e.kind == Kind::Skill && self.barrier.is_some_and(|b| rank.is_none_or(|r| r >= b)) {
                e.state = State::Suppressed;
            }
            groups.entry(e.name.clone()).or_default().push(i);
        }
        for ids in groups.values() {
            let rank = |i: usize| {
                self.sources[self.entries[i].owner]
                    .root
                    .map(|r| self.roots[r].rank)
            };
            let valid: Vec<_> = ids
                .iter()
                .copied()
                .filter(|i| self.entries[*i].state != State::Suppressed)
                .collect();
            let Some(best) = valid.iter().filter_map(|i| rank(*i)).min() else {
                // 包间同名一律交给 PL04，保留双方的原声明下标。
                continue;
            };
            if valid.iter().any(|i| self.entries[*i].kind == Kind::Prompt) {
                return Err(Error::Conflict);
            }
            let winners: std::collections::BTreeSet<_> = valid
                .iter()
                .copied()
                .filter(|i| rank(*i) == Some(best))
                .collect();
            for i in valid {
                self.entries[i].state = if !winners.contains(&i) {
                    State::Shadowed
                } else if winners.len() > 1 {
                    State::Conflict
                } else {
                    State::Selected
                };
            }
        }
        Ok(())
    }
}

pub(super) fn project(origin: &Origin, entry: &Entry, found: Found) -> Result<Package, Error> {
    let name = entry.route.clone();
    let description = entry.description.clone();
    let manifest = Manifest {
        version: 1,
        id: origin.revision.id.clone(),
        dependencies: vec![],
        capabilities: vec![Contribution {
            name: name.clone(),
            description: description.clone(),
            operation: "skill".into(),
        }],
    };
    let candidate =
        Candidate::resource(&origin.source, manifest, &found.bytes).map_err(Error::Manifest)?;
    let info = super::super::Info {
        source: copy_source(&origin.source),
        revision: candidate.revision().clone(),
        dependencies: vec![],
        items: vec![super::super::Item {
            name: name.clone(),
            kind: Kind::Skill,
            description,
            bytes: entry.bytes,
            digest: entry.digest.clone(),
        }],
    };
    Ok(Package {
        candidate,
        info,
        bodies: vec![Body {
            name,
            kind: Kind::Skill,
            text: found.text,
        }]
        .into(),
    })
}
