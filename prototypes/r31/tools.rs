//! 单个会话的选择原型。没有模型、执行器、授权或存储。
use std::sync::Arc;

#[derive(Clone)]
pub struct Registration {
    pub name: String,
    pub source: String,
    pub allowed: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Duplicate,
    Limit,
    Stale,
}

pub enum Change<'a> {
    Enable(&'a str),
    Disable(&'a str),
    Reset(&'a str),
    Only(&'a [&'a str]),
    ResetAll,
}

#[derive(Clone, Default, PartialEq)]
struct Intent {
    only: bool,
    on: Vec<String>,
    off: Vec<String>,
}

#[derive(Clone)]
struct State {
    defaults: Vec<String>,
    intent: Intent,
    table: Vec<Registration>,
    revision: u64,
}

#[derive(Clone)]
pub struct View(Arc<State>);

impl View {
    pub fn revision(&self) -> u64 {
        self.0.revision
    }
    pub fn registered(&self) -> &[Registration] {
        &self.0.table
    }
    pub fn defaults(&self) -> &[String] {
        &self.0.defaults
    }
    pub fn enabled(&self) -> &[String] {
        &self.0.intent.on
    }
    pub fn disabled(&self) -> &[String] {
        &self.0.intent.off
    }
    pub fn only(&self) -> bool {
        self.0.intent.only
    }

    pub fn allowed(&self) -> Vec<&str> {
        self.registered()
            .iter()
            .filter(|r| r.allowed)
            .map(|r| r.name.as_str())
            .collect()
    }

    pub fn requested(&self) -> Vec<&str> {
        let mut names = Vec::new();
        if !self.only() {
            for name in self.defaults() {
                if !self.disabled().contains(name) {
                    names.push(name.as_str());
                }
            }
        }
        for name in self.enabled() {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        names
    }

    pub fn active(&self) -> Vec<&str> {
        let allowed = self.allowed();
        self.requested()
            .into_iter()
            .filter(|name| allowed.contains(name))
            .collect()
    }
}

fn validate(name: &str) -> Result<(), Error> {
    if !(1..=64).contains(&name.len())
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
    {
        return Err(Error::Invalid);
    }
    Ok(())
}

fn unique(names: &[&str]) -> Result<Vec<String>, Error> {
    if names.len() > 128 {
        return Err(Error::Limit);
    }
    let mut result = Vec::new();
    for &name in names {
        validate(name)?;
        if !result.iter().any(|n| n == name) {
            result.push(name.to_owned());
        }
    }
    Ok(result)
}

impl Intent {
    fn apply(&mut self, change: Change<'_>) -> Result<(), Error> {
        use Change::*;
        match change {
            ResetAll => *self = Self::default(),
            Only(names) => {
                self.on = unique(names)?;
                self.off.retain(|name| !self.on.contains(name));
                self.only = true;
            }
            Enable(name) | Disable(name) | Reset(name) => {
                validate(name)?;
                set(&mut self.on, name, matches!(change, Enable(_)));
                set(&mut self.off, name, matches!(change, Disable(_)));
            }
        }
        if self.on.len() + self.off.len() > 128 {
            return Err(Error::Limit);
        }
        Ok(())
    }
}

fn set(names: &mut Vec<String>, name: &str, wanted: bool) {
    if !wanted {
        names.retain(|n| n != name);
    } else if !names.iter().any(|n| n == name) {
        names.push(name.to_owned());
    }
}

pub struct Selection(View);

impl Selection {
    pub fn new(defaults: &[&str]) -> Result<Self, Error> {
        Ok(Self(View(Arc::new(State {
            defaults: unique(defaults)?,
            intent: Intent::default(),
            table: Vec::new(),
            revision: 0,
        }))))
    }

    pub fn view(&self) -> View {
        self.0.clone()
    }

    fn current(&self, expected: &View) -> Result<&State, Error> {
        if !Arc::ptr_eq(&self.0.0, &expected.0) {
            return Err(Error::Stale);
        }
        Ok(&self.0.0)
    }

    pub fn publish(&mut self, expected: &View, table: &[Registration]) -> Result<View, Error> {
        let current = self.current(expected)?;
        if table.len() > 128 {
            return Err(Error::Limit);
        }
        for (i, row) in table.iter().enumerate() {
            validate(&row.name)?;
            validate(&row.source)?;
            if table[..i].iter().any(|r| r.name == row.name) {
                return Err(Error::Duplicate);
            }
        }
        let mut next = current.clone();
        next.table = table.to_vec();
        self.commit(next)
    }

    pub fn edit(&mut self, expected: &View, change: Change<'_>) -> Result<View, Error> {
        let current = self.current(expected)?;
        let mut next = current.clone();
        next.intent.apply(change)?;
        if next.intent == current.intent {
            return Ok(self.view());
        }
        self.commit(next)
    }

    fn commit(&mut self, mut next: State) -> Result<View, Error> {
        next.revision = next.revision.checked_add(1).ok_or(Error::Limit)?;
        self.0 = View(Arc::new(next));
        Ok(self.view())
    }
}
