//! Session replay has already validated order, identities and tool pairing.
use super::{Cancellation, Coordinator, Entry, Fold, Stop};
use crate::harness::{
    Action,
    context::{
        Item,
        reduction::{
            Batch, Failure, FailurePolicy, OverflowPolicy, Prefix, Reducer, Request, Run, Strategy,
        },
    },
};

fn clean(action: &Action) -> bool {
    matches!(
        action,
        Action::Assistant { .. }
            | Action::Observe { failed: false, .. }
            | Action::Propose { .. }
            | Action::Decide { approve: true, .. }
            | Action::Result { failed: false, .. }
    )
}
fn closed(group: &[Entry]) -> bool {
    let [begin, middle @ .., end] = group else {
        return false;
    };
    matches!(begin.action, Action::Begin { .. })
        && matches!(end.action, Action::Finish { success: true, .. })
        && middle.iter().all(|e| clean(&e.action))
}
// Rename starts a protected suffix but cannot displace the latest real turn.
fn groups(log: &[Entry]) -> Vec<Item<usize>> {
    let latest = log
        .iter()
        .rev()
        .find(|entry| matches!(entry.action, Action::Begin { .. }))
        .map(|entry| entry.sequence);
    let mut protected = false;
    let mut items = Vec::new();
    for group in
        log.chunk_by(|_, next| !matches!(next.action, Action::Begin { .. } | Action::Rename { .. }))
    {
        let size = group.len();
        let mut item = Item::new(group[0].sequence.to_string(), size as u64, size);
        protected |= !closed(group);
        item.pinned = protected || latest == Some(group[0].sequence);
        items.push(item);
    }
    items
}

// The reducer sees only group sizes and positions, never the history text.
struct Count;
impl Reducer<usize> for Count {
    async fn reduce(&self, b: Batch<'_, usize>) -> Result<Item<usize>, Failure> {
        Ok(Item::new("earlier", 1, b.items.len()))
    }
}
pub(super) async fn choose(
    log: &[Entry],
    target: u64,
    control: &Coordinator,
    cancel: &Cancellation,
) -> Result<Fold, Stop> {
    let items = groups(log);
    let request = Request {
        items: &items,
        previous: None,
        strategy: Strategy::Rolling { reserve: 1 },
        target,
        reason: "local history",
        failure: FailurePolicy::Raise,
        overflow: OverflowPolicy::Report,
    };
    let plan = control
        .run(request, &Count, cancel)
        .await
        .map_err(Stop::Plan)?;
    match plan {
        Run::Ready(r) => match r.prefix {
            Prefix::None => Ok(Fold::default()),
            Prefix::New(summary) => Ok(Fold {
                records: r.summarized.iter().map(|item| item.content).sum(),
                turns: summary.content,
            }),
            Prefix::Previous(_) => Err(Stop::Invalid),
        },
        Run::Aborted => Err(Stop::Aborted),
        // With every group pinned, the complete log costs less than
        // the pinned log plus a redundant one-position reservation.
        Run::Overflow { required } => Err(Stop::Full(required.min(log.len() as u128))),
        Run::Kept(_) => Err(Stop::Invalid),
    }
}
