use super::{Error, Field, Problem, Stage, at, error};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone)]
struct Node {
    pending: usize,
    successors: Vec<usize>,
    ancestors: u128,
}

fn connect(stages: &[Stage]) -> Result<Vec<Node>, Error> {
    let mut ids = BTreeMap::new();
    for (i, stage) in stages.iter().enumerate() {
        if ids.insert(&stage.id, i).is_some() {
            return Err(error(Problem::Duplicate, Field::Stage, i));
        }
    }
    let mut nodes = vec![Node::default(); stages.len()];
    for (i, stage) in stages.iter().enumerate() {
        nodes[i].pending = stage.after.len();
        for (j, name) in stage.after.iter().enumerate() {
            let &parent = ids
                .get(name)
                .ok_or(at(Problem::Unknown, Field::After, i, j))?;
            nodes[parent].successors.push(i);
        }
    }
    Ok(nodes)
}

fn sort(nodes: &mut [Node]) -> Result<Vec<usize>, Error> {
    let mut ready: BTreeSet<_> = nodes
        .iter()
        .enumerate()
        .filter_map(|(i, n)| (n.pending == 0).then_some(i))
        .collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(i) = ready.pop_first() {
        order.push(i);
        // check_method 已限制阶段总数。只在前置全部处理完毕时传播祖先集合。
        let inherited = nodes[i].ancestors | (1u128 << i);
        for next in std::mem::take(&mut nodes[i].successors) {
            let child = &mut nodes[next];
            child.ancestors |= inherited;
            child.pending -= 1;
            if child.pending == 0 {
                ready.insert(next);
            }
        }
    }
    if let Some(i) = nodes.iter().position(|n| n.pending != 0) {
        return Err(error(Problem::Cycle, Field::After, i));
    }
    Ok(order)
}

struct Output {
    stage: usize,
    item: usize,
    covered: bool,
}

fn coverage(stages: &[Stage], nodes: &[Node]) -> Result<(), Error> {
    let mut outputs = BTreeMap::new();
    for (i, stage) in stages.iter().enumerate() {
        for (j, name) in stage.outputs.iter().enumerate() {
            let output = Output {
                stage: i,
                item: j,
                covered: false,
            };
            if outputs.insert(name, output).is_some() {
                return Err(at(Problem::Duplicate, Field::Output, i, j));
            }
        }
    }
    for (i, stage) in stages.iter().enumerate() {
        for (j, gate) in stage.gates.iter().enumerate() {
            let output =
                outputs
                    .get_mut(&gate.artifact)
                    .ok_or(at(Problem::Unknown, Field::Gate, i, j))?;
            if nodes[i].ancestors & (1u128 << output.stage) == 0 {
                return Err(at(Problem::Unordered, Field::Gate, i, j));
            }
            output.covered = true;
        }
    }
    if let Some(missing) = outputs.values().find(|x| !x.covered) {
        return Err(at(
            Problem::Unchecked,
            Field::Output,
            missing.stage,
            missing.item,
        ));
    }
    Ok(())
}

pub(super) fn order(stages: &[Stage]) -> Result<Vec<usize>, Error> {
    let mut nodes = connect(stages)?;
    let order = sort(&mut nodes)?;
    coverage(stages, &nodes)?;
    Ok(order)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_nodes_match_all_permutations() {
        // 4 点无自环图共 12 条可能的边。独立枚举 24 种次序，作为排序与祖先关系的判据。
        let mut permutations = Vec::new();
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        let order = [a, b, c, d];
                        if order.into_iter().collect::<BTreeSet<_>>().len() == 4 {
                            permutations.push(order);
                        }
                    }
                }
            }
        }
        assert_eq!(permutations.len(), 24);
        let edges: Vec<_> = (0..4)
            .flat_map(|i| (0..4).filter(move |&j| i != j).map(move |j| (i, j)))
            .collect();
        for bits in 0..4096 {
            let mut nodes = vec![Node::default(); 4];
            for (k, &(from, to)) in edges.iter().enumerate() {
                if bits & (1 << k) != 0 {
                    nodes[from].successors.push(to);
                    nodes[to].pending += 1;
                }
            }
            let valid: Vec<_> = permutations
                .iter()
                .filter(|order| {
                    let mut seen = Vec::new();
                    for &i in *order {
                        if nodes[i].successors.iter().any(|j| seen.contains(j)) {
                            return false;
                        }
                        seen.push(i);
                    }
                    true
                })
                .collect();
            let result = sort(&mut nodes);
            if let Some(&first) = valid.first() {
                assert_eq!(result.unwrap(), *first, "图 {bits}");
                // 在每个合法全序中 i 都在 j 之前，当且仅当 i 是 j 的祖先。
                for &(i, j) in &edges {
                    let must_precede = valid.iter().all(|order| {
                        order.iter().position(|&x| x == i) < order.iter().position(|&x| x == j)
                    });
                    assert_eq!(
                        nodes[j].ancestors & (1u128 << i) != 0,
                        must_precede,
                        "图 {bits}，{i} → {j}"
                    );
                }
            } else {
                assert_eq!(result.unwrap_err().problem, Problem::Cycle, "图 {bits}");
            }
        }
    }
}
