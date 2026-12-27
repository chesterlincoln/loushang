//! Budgets for authorized groups and complete logical requests.
//! No tokenizer, storage ownership or model dispatch.
//! Treat even omitted items and their identifiers as sensitive.
use std::collections::HashSet;

pub mod compaction;
pub mod reduction;
pub mod window;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidBudget,
    InvalidId,
    Duplicate,
    SplitGroup,
    Limit,
    UnknownAnchor,
    Arithmetic,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "context: {self:?}")
    }
}
impl std::error::Error for Error {}
#[derive(Debug, PartialEq, Eq)]
pub enum Constraint {
    Percent,
    Reserve,
    Both,
}

/// Conservative threshold. The product chooses whether to compact.
#[derive(Debug, PartialEq, Eq)]
pub struct Budget {
    pub percent_limit: u64,
    pub reserve_limit: u64,
    pub threshold: u64,
    pub constraint: Constraint,
}
impl Budget {
    /// Percent is 1..=100. Reserve may consume the entire nonzero window.
    pub fn new(window: u64, percent: u8, reserve: u64) -> Result<Self, Error> {
        if window == 0 || !(1..=100).contains(&percent) || reserve > window {
            return Err(Error::InvalidBudget);
        }
        let p = (u128::from(window) * u128::from(percent) / 100) as u64;
        let r = window - reserve;
        Ok(Self {
            percent_limit: p,
            reserve_limit: r,
            threshold: p.min(r),
            constraint: if p < r {
                Constraint::Percent
            } else if r < p {
                Constraint::Reserve
            } else {
                Constraint::Both
            },
        })
    }
}

/// One authorized candidate. Supply a real estimate, never zero for unknown costs.
pub struct Item<T> {
    pub id: String,
    pub estimated: u64,
    /// Equal group identifiers must be contiguous. None forms a singleton.
    pub group: Option<String>,
    /// One required item protects its entire group.
    pub pinned: bool,
    /// Maximum within each group wins, ties keep the earlier group.
    pub priority: i32,
    pub content: T,
}
impl<T> Item<T> {
    pub fn new(id: impl Into<String>, estimated: u64, content: T) -> Self {
        Self {
            id: id.into(),
            estimated,
            group: None,
            pinned: false,
            priority: 0,
            content,
        }
    }
}

/// Observed context usage through an inclusive item, not billed usage.
pub struct Observation<'a> {
    pub through: &'a str,
    pub tokens: u64,
}

/// Latest observed prefix plus estimated tail. The optional index starts at zero.
#[derive(Debug, PartialEq, Eq)]
pub struct Usage {
    pub through: Option<usize>,
    pub observed: u64,
    pub trailing: u64,
    pub total: u64,
}
#[derive(Debug, Clone, Copy)]
pub enum Order {
    Insertion,
    Recent,
    Priority,
}

/// Both partitions are in original source order. Omissions require a product decision.
pub struct Selection<'a, T> {
    pub selected: Vec<&'a Item<T>>,
    pub omitted: Vec<&'a Item<T>>,
    pub selected_tokens: u64,
    pub omitted_tokens: u64,
}
/// An overflow lists all required items and provides no sendable selection.
#[must_use]
pub enum Outcome<'a, T> {
    Packed(Selection<'a, T>),
    Overflow {
        required: u64,
        pinned: Vec<&'a Item<T>>,
    },
}

struct Group {
    members: std::ops::Range<usize>,
    cost: u64,
    pinned: bool,
    priority: i32,
}

fn valid(s: &str) -> bool {
    (1..=128).contains(&s.len()) && s.trim() == s && !s.chars().any(char::is_control)
}

/// A validated source slice and its indivisible groups. Rebuild after any
/// authorization, content, order, estimate, or model change.
pub struct Bundle<'a, T> {
    items: &'a [Item<T>],
    groups: Vec<Group>,
    total: u64,
    required: u64,
}

impl<'a, T> Bundle<'a, T> {
    /// Only pass authorized candidates, at most 65536. IDs and group names
    /// have separate namespaces and each take 1..=128 UTF-8 bytes.
    /// Compare exact strings without normalization. Leading or trailing
    /// whitespace and control characters are rejected.
    pub fn new(items: &'a [Item<T>]) -> Result<Self, Error> {
        if items.len() > 65_536 {
            return Err(Error::Limit);
        }
        // Bound the cost of equality comparisons even on invalid input.
        if items
            .iter()
            .any(|i| i.group.as_ref().is_some_and(|g| g.len() > 128))
        {
            return Err(Error::InvalidId);
        }
        let mut seen = HashSet::with_capacity(items.len());
        let mut names = HashSet::new();
        let mut groups = Vec::new();
        let mut total = 0u64;
        let mut required = 0u64;
        let mut start = 0;
        for chunk in items.chunk_by(|a, b| a.group.is_some() && a.group == b.group) {
            // chunk_by yields nonempty slices. Check a group name once.
            if let Some(name) = chunk[0].group.as_deref() {
                if !valid(name) {
                    return Err(Error::InvalidId);
                }
                if !names.insert(name) {
                    return Err(Error::SplitGroup);
                }
            }
            let mut g = Group {
                members: start..start + chunk.len(),
                cost: 0,
                pinned: false,
                priority: i32::MIN,
            };
            for item in chunk {
                if !valid(&item.id) {
                    return Err(Error::InvalidId);
                }
                if !seen.insert(item.id.as_str()) {
                    return Err(Error::Duplicate);
                }
                total = total.checked_add(item.estimated).ok_or(Error::Arithmetic)?;
                // All subset sums are bounded by the checked source sum.
                g.cost += item.estimated;
                g.pinned |= item.pinned;
                g.priority = g.priority.max(item.priority);
            }
            if g.pinned {
                required += g.cost
            }
            start = g.members.end;
            groups.push(g);
        }
        Ok(Self {
            items,
            groups,
            total,
            required,
        })
    }

    /// The caller must verify that the model and entire observed prefix
    /// still match. The item ID alone cannot establish that fact.
    pub fn usage(&self, sample: Option<Observation<'_>>) -> Result<Usage, Error> {
        let Some(s) = sample else {
            return Ok(Usage {
                through: None,
                observed: 0,
                trailing: self.total,
                total: self.total,
            });
        };
        let index = self
            .items
            .iter()
            .position(|i| i.id == s.through)
            .ok_or(Error::UnknownAnchor)?;
        let trailing = self.items[index + 1..].iter().map(|i| i.estimated).sum();
        Ok(Usage {
            through: Some(index),
            observed: s.tokens,
            trailing,
            total: s.tokens.checked_add(trailing).ok_or(Error::Arithmetic)?,
        })
    }

    /// Set target after reserving space for other request fields. A skipped
    /// group does not end the search, even in Recent mode. Check the complete
    /// request, group dependencies, actual budget and permissions before use.
    pub fn pack(&self, target: u64, order: Order) -> Outcome<'a, T> {
        if self.required > target {
            return Outcome::Overflow {
                required: self.required,
                pinned: self
                    .groups
                    .iter()
                    .filter(|g| g.pinned)
                    .flat_map(|g| &self.items[g.members.clone()])
                    .collect(),
            };
        }
        let mut chosen = vec![false; self.groups.len()];
        let mut left = target - self.required;
        let mut take = |i: usize| {
            let g = &self.groups[i];
            if g.pinned {
                chosen[i] = true;
            } else if g.cost <= left {
                left -= g.cost;
                chosen[i] = true;
            }
        };
        let indices = 0..self.groups.len();
        match order {
            Order::Insertion => indices.for_each(take),
            Order::Recent => indices.rev().for_each(take),
            Order::Priority => {
                let mut ranks: Vec<_> = indices.collect();
                ranks.sort_unstable_by_key(|&i| (std::cmp::Reverse(self.groups[i].priority), i));
                for i in ranks {
                    take(i);
                }
            }
        }
        let selected_tokens = target - left;
        let mut selected = Vec::new();
        let mut omitted = Vec::new();
        for (g, keep) in self.groups.iter().zip(chosen) {
            let output = if keep { &mut selected } else { &mut omitted };
            output.extend(&self.items[g.members.clone()]);
        }
        Outcome::Packed(Selection {
            selected,
            omitted,
            selected_tokens,
            omitted_tokens: self.total - selected_tokens,
        })
    }
}
