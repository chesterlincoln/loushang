use super::{Check, Duty, Error, Field, MAX_ITEMS, Method, Problem, Stage, Support, at, error};
use std::collections::{BTreeMap, BTreeSet};

fn name(s: &str) -> bool {
    s.len() <= 64
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
}

fn text(s: &str) -> bool {
    s.len() <= 2048
        && !s.trim().is_empty()
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

fn check(c: &Check) -> bool {
    name(&c.criterion) && name(&c.evidence)
}

fn limit(len: usize, field: Field, i: usize) -> Result<(), Error> {
    if len > MAX_ITEMS {
        return Err(error(Problem::Limit, field, i));
    }
    Ok(())
}

fn set<T: Ord>(
    items: &[T],
    valid: impl Fn(&T) -> bool,
    field: Field,
    i: usize,
) -> Result<BTreeSet<&T>, Error> {
    limit(items.len(), field, i)?;
    let mut values = BTreeSet::new();
    for (j, item) in items.iter().enumerate() {
        if !valid(item) {
            return Err(at(Problem::Invalid, field, i, j));
        }
        if !values.insert(item) {
            return Err(at(Problem::Duplicate, field, i, j));
        }
    }
    Ok(values)
}

struct Available<'a> {
    duty: Duty,
    capabilities: BTreeSet<&'a String>,
    constraints: BTreeSet<&'a String>,
    checks: BTreeSet<&'a Check>,
}

impl<'a> Available<'a> {
    fn from_support(item: &'a Support, i: usize) -> Result<Self, Error> {
        Ok(Self {
            duty: item.duty,
            capabilities: set(
                &item.capabilities,
                |s| name(s),
                Field::SupportedCapability,
                i,
            )?,
            constraints: set(
                &item.constraints,
                |s| name(s),
                Field::SupportedConstraint,
                i,
            )?,
            checks: set(&item.checks, check, Field::SupportedCheck, i)?,
        })
    }

    fn verify(&self, stage: &Stage, i: usize, duty: Duty) -> Result<(), Error> {
        let valid = match duty {
            Duty::Produce => !stage.outputs.is_empty() && stage.gates.is_empty(),
            Duty::Review => stage.outputs.is_empty() && !stage.gates.is_empty(),
        };
        if !valid || self.duty != duty {
            return Err(error(Problem::WrongDuty, Field::RoleRef, i));
        }
        for (required, available, field) in [
            (&stage.capabilities, &self.capabilities, Field::Capability),
            (&stage.constraints, &self.constraints, Field::Constraint),
        ] {
            set(required, |s| name(s), field, i)?;
            for (j, item) in required.iter().enumerate() {
                if !available.contains(item) {
                    return Err(at(Problem::Unsupported, field, i, j));
                }
            }
        }
        set(
            &stage.gates,
            |g| name(&g.artifact) && check(&g.check),
            Field::Gate,
            i,
        )?;
        for (j, gate) in stage.gates.iter().enumerate() {
            if !self.checks.contains(&gate.check) {
                return Err(at(Problem::Unsupported, Field::Gate, i, j));
            }
        }
        Ok(())
    }
}

fn identifier(value: &str, field: Field, i: usize) -> Result<(), Error> {
    if name(value) {
        Ok(())
    } else {
        Err(error(Problem::Invalid, field, i))
    }
}

pub(super) fn check_method(method: &Method, support: &[Support]) -> Result<(), Error> {
    if method.revision == 0 {
        return Err(error(Problem::Revision, Field::Revision, 0));
    }
    identifier(&method.id, Field::Method, 0)?;
    if !text(&method.purpose) {
        return Err(error(Problem::Invalid, Field::Purpose, 0));
    }
    for (n, field) in [
        (method.roles.len(), Field::Role),
        (method.stages.len(), Field::Stage),
    ] {
        limit(n, field, 0)?;
        if n == 0 {
            return Err(error(Problem::Invalid, field, 0));
        }
    }
    limit(support.len(), Field::Support, 0)?;
    let mut roles = BTreeMap::new();
    for (i, role) in method.roles.iter().enumerate() {
        identifier(&role.id, Field::Role, i)?;
        if !text(&role.responsibility) {
            return Err(error(Problem::Invalid, Field::Responsibility, i));
        }
        if roles.insert(&role.id, role.duty).is_some() {
            return Err(error(Problem::Duplicate, Field::Role, i));
        }
    }
    let mut available = BTreeMap::new();
    for (i, item) in support.iter().enumerate() {
        identifier(&item.role, Field::Support, i)?;
        if available
            .insert(&item.role, Available::from_support(item, i)?)
            .is_some()
        {
            return Err(error(Problem::Duplicate, Field::Support, i));
        }
    }
    for (i, stage) in method.stages.iter().enumerate() {
        identifier(&stage.id, Field::Stage, i)?;
        identifier(&stage.role, Field::RoleRef, i)?;
        set(&stage.after, |s| name(s), Field::After, i)?;
        set(&stage.outputs, |s| name(s), Field::Output, i)?;
        let duty = roles
            .get(&stage.role)
            .ok_or(error(Problem::Unknown, Field::RoleRef, i))?;
        let provider =
            available
                .get(&stage.role)
                .ok_or(error(Problem::Unsupported, Field::RoleRef, i))?;
        provider.verify(stage, i, *duty)?;
    }
    Ok(())
}
