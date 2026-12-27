//! Trusted, already bounded observations. These fixtures are never client input.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Scope {
    pub product: &'static str,
    pub project: &'static str,
    pub source: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Grant {
    pub scope: Scope,
    pub viewer: &'static str,
    pub generation: u64,
    pub target: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Denied,
    Stale,
    Corrupt,
    Busy,
    Limit,
    Unavailable,
    Incomplete,
    Conflict,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Hidden,
    Title,
    Inputs,
}

#[derive(Clone, Copy)]
pub enum Entry<'a> {
    Begin(&'a str),
    Committed(&'a str),
    Other,
    Hidden,
    Unverified,
}

#[derive(Clone, Copy)]
pub struct Record<'a> {
    pub product: &'static str,
    pub project: &'static str,
    pub id: &'static str,
    pub title: Option<&'a str>,
    pub version: u64,
    pub visibility: Visibility,
    pub entries: &'a [Entry<'a>],
}

pub struct Host<'a> {
    pub observed_for: Grant,
    pub current: Option<Grant>,
    pub items: Result<&'a [Result<Record<'a>, Error>], Error>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Readable,
    TitleOnly,
    Unverified,
    Duplicate,
}

pub struct Row<'a> {
    grant: Grant,
    index: usize,
    id: &'static str,
    title: Option<&'a str>,
    version: u64,
    state: State,
}

pub struct Listing<'a> {
    rows: Vec<Row<'a>>,
    gaps: Vec<Error>,
}

impl<'a> Listing<'a> {
    pub fn gaps(&self) -> &[Error] {
        &self.gaps
    }
    pub fn rows(&self) -> &[Row<'a>] {
        &self.rows
    }
}

const MAX_ITEMS: usize = 256;

impl<'a> Host<'a> {
    pub fn list(&self, requested: Scope) -> Result<Listing<'a>, Error> {
        let grant = self.current.ok_or(Error::Denied)?;
        if grant.scope != requested || self.observed_for != grant {
            return Err(Error::Denied);
        }
        let items = self.items?;
        let mut candidates = std::collections::BTreeMap::new();
        let mut gaps = Vec::new();
        for (index, item) in items.iter().take(MAX_ITEMS).enumerate() {
            let record = match item {
                Ok(record) => record,
                Err(error) => {
                    gaps.push(*error);
                    continue;
                }
            };
            if record.product != requested.product || record.project != requested.project {
                continue;
            }
            let group = candidates.entry(record.id).or_insert((0, None));
            group.0 += 1;
            if record.visibility != Visibility::Hidden {
                group.1 = Some((index, record));
            }
        }
        if items.len() > MAX_ITEMS {
            gaps.push(Error::Limit);
        }
        let mut rows = Vec::new();
        for (id, (count, visible)) in candidates {
            let Some((index, record)) = visible else {
                continue;
            };
            let state = match (gaps.is_empty(), count, record.visibility) {
                (false, _, _) => State::Unverified,
                (_, 2.., _) => State::Duplicate,
                (_, _, Visibility::Inputs) => State::Readable,
                _ => State::TitleOnly,
            };
            rows.push(Row {
                grant,
                id,
                index,
                state,
                title: if count == 1 { record.title } else { None },
                version: record.version,
            });
        }
        Ok(Listing { rows, gaps })
    }
}

impl State {
    fn check(self) -> Result<(), Error> {
        match self {
            Self::Readable => Ok(()),
            Self::TitleOnly => Err(Error::Denied),
            Self::Unverified => Err(Error::Incomplete),
            Self::Duplicate => Err(Error::Conflict),
        }
    }
}

impl Row<'_> {
    pub fn scope(&self) -> Scope {
        self.grant.scope
    }
    pub fn id(&self) -> &str {
        self.id
    }
    pub fn title(&self) -> Option<&str> {
        self.title
    }
    pub fn state(&self) -> State {
        self.state
    }

    pub fn preview<'a>(
        &self,
        host: &'a Host<'_>,
        selected: &str,
    ) -> Result<impl DoubleEndedIterator<Item = (u64, &'a str)>, Error> {
        if host.current != Some(self.grant) {
            return Err(Error::Denied);
        }
        if selected != self.id {
            return Err(Error::Stale);
        }
        self.state.check()?;
        let list = host.list(self.scope())?;
        if !list.gaps.is_empty() {
            return Err(Error::Incomplete);
        }
        let fresh = list
            .rows
            .iter()
            .find(|r| r.id == self.id)
            .ok_or(Error::Stale)?;
        fresh.state.check()?;
        if fresh.version != self.version {
            return Err(Error::Stale);
        }
        let entries = host.items?[fresh.index]?.entries;
        if entries.iter().any(|e| matches!(e, Entry::Unverified)) {
            return Err(Error::Incomplete);
        }
        Ok(entries
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| match entry {
                Entry::Begin(text) | Entry::Committed(text) => Some((i as u64 + 1, *text)),
                _ => None,
            }))
    }
}
