//! K04 组合预检原型。只供同一作用域的受信宿主使用，无加载和批准能力。
use super::harness::plugins::author::{Artifact, Pin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Builtin,
    Local,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Product,
    Workspace,
}

#[derive(Clone, Copy)]
pub struct Pick<'a> {
    pub artifact: &'a Artifact,
    pub origin: Origin,
    pub layer: Layer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Aggregate,
    Ordered,
    Exclusive,
}

/// 产品对本次选择独立核准的完整目标。不要从待核来件生成。
#[derive(Clone, Copy)]
pub struct Permit<'a> {
    pub pin: &'a Pin,
    pub origin: Origin,
    pub layer: Layer,
    pub capability: &'a str,
    pub abi: u32,
    pub rank: Option<u16>,
}

pub struct Slot<'a> {
    pub name: &'a str,
    pub mode: Mode,
    pub permits: &'a [Permit<'a>],
}

pub struct Binding<'a> {
    pub slot: &'a str,
    pub mode: Mode,
    pub permit: Permit<'a>,
}

pub struct Preview<'a> {
    pub packages: Vec<Pick<'a>>,
    pub bindings: Vec<Binding<'a>>,
}

/// 位置均指本次输入，包内下标采用 K01 原序。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site(pub usize, pub usize);

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Limit,
    Slot(usize),
    DuplicatePackage(usize, usize),
    NoCapability(usize),
    Name(Site, Site),
    Missing(Site),
    Cycle(Vec<usize>),
    Denied(Site),
    Version(Site),
    DependencyVersion(Site, Site),
    Revision(Site),
    Unselected { slot: usize, permit: usize },
    Ambiguous(Site),
    Exclusive(Site, Site),
}

use std::collections::{BTreeMap, BTreeSet};

pub fn resolve<'a>(picks: &[Pick<'a>], slots: &[Slot<'a>]) -> Result<Preview<'a>, Error> {
    if picks.len() > 64 || slots.len() > 64 {
        return Err(Error::Limit);
    }
    check_slots(slots)?;
    let order = dependencies(picks)?;
    let bindings = assign(picks, slots)?;
    Ok(Preview {
        packages: order.into_iter().map(|i| picks[i]).collect(),
        bindings,
    })
}

fn valid_name(name: &str) -> bool {
    (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn check_slots(slots: &[Slot<'_>]) -> Result<(), Error> {
    let mut names = BTreeSet::new();
    let mut remaining = 2048usize;
    for (i, slot) in slots.iter().enumerate() {
        remaining = remaining
            .checked_sub(slot.permits.len())
            .ok_or(Error::Limit)?;
        if !valid_name(slot.name) || !names.insert(slot.name) {
            return Err(Error::Slot(i));
        }
        if slot.permits.iter().any(|p| {
            p.rank.is_some() != (slot.mode == Mode::Ordered)
                || p.pin.id.len() > 64
                || p.capability.len() > 129
        }) {
            return Err(Error::Slot(i));
        }
    }
    Ok(())
}

fn dependencies(picks: &[Pick<'_>]) -> Result<Vec<usize>, Error> {
    let mut roots = BTreeMap::new();
    let mut names = BTreeMap::new();
    for (i, pick) in picks.iter().enumerate() {
        let m = pick.artifact.manifest();
        if let Some(first) = roots.insert(&m.id, i) {
            return Err(Error::DuplicatePackage(first, i));
        }
        if m.capabilities.is_empty() {
            return Err(Error::NoCapability(i));
        }
        for (j, c) in m.capabilities.iter().enumerate() {
            let site = Site(i, j);
            if let Some((first, _)) = names.insert(c.id.as_str(), (site, c.abi)) {
                return Err(Error::Name(first, site));
            }
        }
    }
    let edges = required_providers(picks, &names)?;
    let mut ready = Vec::new();
    for &root in roots.values() {
        visit(root, &edges, &mut Vec::new(), &mut ready)?;
    }
    Ok(ready)
}

fn required_providers(
    picks: &[Pick<'_>],
    names: &BTreeMap<&str, (Site, u32)>,
) -> Result<Vec<Vec<usize>>, Error> {
    let mut edges = vec![vec![]; picks.len()];
    for (i, pick) in picks.iter().enumerate() {
        for (j, d) in pick.artifact.manifest().dependencies.iter().enumerate() {
            let (provider, abi) = names.get(d.id.as_str()).ok_or(Error::Missing(Site(i, j)))?;
            if *abi != d.abi {
                return Err(Error::DependencyVersion(Site(i, j), *provider));
            }
            edges[i].push(provider.0);
        }
    }
    Ok(edges)
}

// 最多 64 个包，按包名遍历根，按冻结依赖原序深入。只回报真正闭环的路径。
fn visit(
    i: usize,
    edges: &[Vec<usize>],
    path: &mut Vec<usize>,
    ready: &mut Vec<usize>,
) -> Result<(), Error> {
    if ready.contains(&i) {
        return Ok(());
    }
    if let Some(start) = path.iter().position(|&item| item == i) {
        path.push(i);
        return Err(Error::Cycle(path[start..].to_vec()));
    }
    path.push(i);
    for &next in &edges[i] {
        visit(next, edges, path, ready)?;
    }
    path.pop();
    ready.push(i);
    Ok(())
}

fn assign<'a>(picks: &[Pick<'a>], slots: &[Slot<'a>]) -> Result<Vec<Binding<'a>>, Error> {
    let mut permits = BTreeMap::<_, Vec<_>>::new();
    for (s, slot) in slots.iter().enumerate() {
        for (n, p) in slot.permits.iter().enumerate() {
            permits
                .entry((p.pin.id.as_str(), p.capability))
                .or_default()
                .push((s, n));
        }
    }
    let mut exclusive = BTreeMap::new();
    let mut bindings = Vec::new();
    for (i, pick) in picks.iter().enumerate() {
        let m = pick.artifact.manifest();
        for (j, c) in m.capabilities.iter().enumerate() {
            let site = Site(i, j);
            let matches = permits
                .remove(&(m.id.as_str(), c.id.as_str()))
                .ok_or(Error::Denied(site))?;
            let &[(s, n)] = matches.as_slice() else {
                return Err(Error::Ambiguous(site));
            };
            let slot = &slots[s];
            let permit = slot.permits[n];
            check(*pick, c.abi, permit, site)?;
            if slot.mode == Mode::Exclusive
                && let Some(first) = exclusive.insert(s, site)
            {
                return Err(Error::Exclusive(first, site));
            }
            bindings.push(Binding {
                slot: slot.name,
                mode: slot.mode,
                permit,
            });
        }
    }
    if let Some((slot, permit)) = permits.into_values().flatten().min() {
        return Err(Error::Unselected { slot, permit });
    }
    bindings.sort_by_key(|b| (b.slot, b.permit.rank, b.permit.capability));
    Ok(bindings)
}

fn check(pick: Pick<'_>, abi: u32, p: Permit<'_>, site: Site) -> Result<(), Error> {
    let actual = pick.artifact.pin();
    if p.pin.release != actual.release || p.pin.sha256 != actual.sha256 {
        return Err(Error::Revision(site));
    }
    if p.abi != abi {
        return Err(Error::Version(site));
    }
    if p.origin != pick.origin || p.layer != pick.layer {
        return Err(Error::Denied(site));
    }
    Ok(())
}
