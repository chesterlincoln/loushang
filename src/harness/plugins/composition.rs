//! 预检同一产品、工作区、主体和策略下的完整选择。仅供获准读原件的宿主使用。
//! 宿主先独立核准具体来源、配置和可开放的槽位，再用 [resolve] 比对本次选件。
//! 不传递权限，不执行实现，不改变在线状态。
use super::{
    MAX_PACKAGES,
    author::{Artifact, Pin},
    valid,
};
use std::collections::{BTreeMap, BTreeSet};

const MAX_SLOTS: usize = 64;
const MAX_PERMITS: usize = 2048;

/// 宿主核实的包来源类别，不能替代具体来源记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Builtin,
    Local,
}

/// 此次整包选择由哪一层配置指定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Product,
    Workspace,
}

/// 已核原件和实际来源。宿主保管输入下标与真实来源的对应关系。
#[derive(Clone, Copy)]
pub struct Pick<'a> {
    pub artifact: &'a Artifact,
    pub origin: Origin,
    pub layer: Layer,
}

/// 聚合按能力名列示，有序按 rank 再按能力名排序，独占最多一项。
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

/// 受信产品开放的位置。仅 Ordered 要求每项都提供 rank，其他模式禁止指定。
pub struct Slot<'a> {
    pub name: &'a str,
    pub mode: Mode,
    pub permits: &'a [Permit<'a>],
}

/// 完整匹配的一项贡献，只用于查阅。
pub struct Binding<'a> {
    pub slot: &'a str,
    pub mode: Mode,
    pub permit: Permit<'a>,
}

/// 包按依赖就绪顺序，贡献按槽名和槽内规则排序。此视图可构造，不作准入证据。
pub struct Preview<'a> {
    pub packages: Vec<Pick<'a>>,
    pub bindings: Vec<Binding<'a>>,
}

/// 包下标和包内能力下标。Missing 和 DependencyVersion 的首个位置指依赖项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Site(pub usize, pub usize);

/// 下标均从零开始，按原输入回查。Cycle 的首尾为同一个包。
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

/// 同步核对整组选择，最多 64 个包、64 个槽和 2048 项预期。
/// 每项能力和预期必须一一对应。失败后核对来源和报错位置，修正整组再试。
pub fn resolve<'a>(picks: &[Pick<'a>], slots: &[Slot<'a>]) -> Result<Preview<'a>, Error> {
    if picks.len() > MAX_PACKAGES || slots.len() > MAX_SLOTS {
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

fn check_slots(slots: &[Slot<'_>]) -> Result<(), Error> {
    let mut names = BTreeSet::new();
    let mut remaining = MAX_PERMITS;
    for (i, slot) in slots.iter().enumerate() {
        remaining = remaining
            .checked_sub(slot.permits.len())
            .ok_or(Error::Limit)?;
        if !valid(slot.name) || !names.insert(slot.name) {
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
    let mut path = Vec::new();
    for &root in roots.values() {
        visit(root, &edges, &mut path, &mut ready)?;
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
    // 同一键下保留原位置。重复预期在对应能力处报错，未匹配者按输入顺序定位。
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
