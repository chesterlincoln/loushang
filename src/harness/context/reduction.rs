//! One authorized, in-memory compaction attempt. No model or storage access.
//! The host must validate the purpose, destination and history before reducing
//! and recheck authorization, dependencies, version and actual cost before use.
use super::{Bundle, Item, Order, Outcome};
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
pub use tokio_util::sync::CancellationToken as Cancellation;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strategy {
    Recent,
    Rolling { reserve: u64 },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailurePolicy {
    Keep,
    Raise,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverflowPolicy {
    Report,
    Raise,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Unavailable,
    Rejected,
    InvalidSummary,
    OverReserve,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Busy,
    Invalid,
    Source(super::Error),
    Overflow { required: u128 },
    Failed(Failure),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "reduction: {self:?}")
    }
}
impl std::error::Error for Error {}
/// Borrow one authorized version. A previous summary is separate and
/// precedes all items. Supply a non-sensitive reason with 1..=128 bytes.
pub struct Request<'a, T> {
    pub items: &'a [Item<T>],
    pub previous: Option<&'a Item<T>>,
    pub strategy: Strategy,
    pub target: u64,
    pub reason: &'a str,
    pub failure: FailurePolicy,
    pub overflow: OverflowPolicy,
}
/// Exactly one batch in source order. It may be empty when only the old
/// summary needs rewriting. No pinned groups are passed to the reducer.
pub struct Batch<'a, T> {
    pub items: &'a [&'a Item<T>],
    pub previous: Option<&'a Item<T>>,
    pub max_output: u64,
    pub reason: &'a str,
    pub cancel: Cancellation,
}
/// A reducer must be safe to drop at any await. Start external work only
/// after polling and checking cancellation. Own any necessary cleanup.
/// Return a fresh, ungrouped, unpinned item with a positive actual estimate.
/// Use an owned payload (such as String) when generating new text.
pub trait Reducer<T> {
    fn reduce(&self, batch: Batch<'_, T>) -> impl Future<Output = Result<Item<T>, Failure>> + Send;
}
/// Explicitly disallow summarization, e.g. for a recent-only preview.
pub struct NoSummary;
impl<T: Sync> Reducer<T> for NoSummary {
    async fn reduce(&self, _: Batch<'_, T>) -> Result<Item<T>, Failure> {
        Err(Failure::Rejected)
    }
}
pub enum Prefix<'a, T> {
    None,
    Previous(&'a Item<T>),
    New(Item<T>),
}
/// A candidate only. Kept, summarized and omitted partition the input.
/// Do not treat omissions as an approved history or a summary as authority.
pub struct Proposal<'a, T> {
    pub prefix: Prefix<'a, T>,
    pub kept: Vec<&'a Item<T>>,
    pub summarized: Vec<&'a Item<T>>,
    pub omitted: Vec<&'a Item<T>>,
    pub tokens: u64,
}
#[must_use]
pub enum Run<'a, T> {
    Ready(Proposal<'a, T>),
    Aborted,
    Kept(Failure),
    Overflow { required: u128 },
}
#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Planning,
    Reducing,
    Checking,
}
/// Share one coordinator per session. Distinct instances do not interlock.
#[derive(Default)]
pub struct Coordinator(AtomicU8);

struct Lease<'a> {
    state: &'a AtomicU8,
    cancel: Cancellation,
}

impl Drop for Lease<'_> {
    fn drop(&mut self) {
        self.cancel.cancel();
        self.state.store(0, SeqCst);
    }
}

impl Coordinator {
    /// Diagnostic snapshot only. Short synchronous phases may be missed.
    pub fn status(&self) -> Status {
        match self.0.load(SeqCst) {
            0 => Status::Idle,
            1 => Status::Planning,
            2 => Status::Reducing,
            _ => Status::Checking,
        }
    }

    /// Acquire on first poll. Busy wins over pre-cancellation. No retry,
    /// checkpoint or notification is started. Cancellation is cooperative
    /// and wins over a result observed in the same poll.
    pub async fn run<'a, T: Sync, R: Reducer<T> + Sync>(
        &self,
        request: Request<'a, T>,
        reducer: &R,
        signal: &Cancellation,
    ) -> Result<Run<'a, T>, Error> {
        self.0
            .compare_exchange(0, 1, SeqCst, SeqCst)
            .map_err(|_| Error::Busy)?;
        let lease = Lease {
            state: &self.0,
            cancel: signal.child_token(),
        };
        if lease.cancel.is_cancelled() {
            return Ok(Run::Aborted);
        }
        let result = self.attempt(&request, reducer, &lease.cancel).await;
        if lease.cancel.is_cancelled() {
            return Ok(Run::Aborted);
        }
        match result {
            Ok(proposal) => Ok(Run::Ready(proposal)),
            Err(Error::Failed(f)) if request.failure == FailurePolicy::Keep => Ok(Run::Kept(f)),
            Err(Error::Overflow { required }) if request.overflow == OverflowPolicy::Report => {
                Ok(Run::Overflow { required })
            }
            Err(e) => Err(e),
        }
    }

    async fn attempt<'a, T: Sync, R: Reducer<T> + Sync>(
        &self,
        r: &Request<'a, T>,
        reducer: &R,
        cancel: &Cancellation,
    ) -> Result<Proposal<'a, T>, Error> {
        let (mut plan, reserve) = r.plan()?;
        if let Some(max_output) = reserve {
            self.0.store(2, SeqCst);
            let batch = Batch {
                items: &plan.summarized,
                previous: r.previous,
                max_output,
                reason: r.reason,
                cancel: cancel.clone(),
            };
            // Delay even the creation of the reducer's future until after
            // checking the signal. The caller rechecks it on every return.
            let answer = tokio::select! {
                biased;
                _=cancel.cancelled()=>return Err(Error::Failed(Failure::Unavailable)),
                result=async {reducer.reduce(batch).await}=>result,
            };
            self.0.store(3, SeqCst);
            let summary = answer.map_err(Error::Failed)?;
            if !r.valid_prefix(&summary) || r.previous.is_some_and(|p| p.id == summary.id) {
                return Err(Error::Failed(Failure::InvalidSummary));
            }
            plan.prefix = Prefix::New(summary);
        }
        self.0.store(3, SeqCst);
        // Count the actual result, independently of the reservation. Never
        // salvage an overrun by discarding another group or the new prefix.
        let prefix = match &plan.prefix {
            Prefix::None => 0,
            Prefix::Previous(v) => v.estimated,
            Prefix::New(v) => v.estimated,
        };
        // Kept is a subset of a checked bundle.
        let kept: u64 = plan.kept.iter().map(|item| item.estimated).sum();
        plan.tokens = fit(r.target, kept, prefix)?;
        if reserve.is_some_and(|limit| prefix > limit) {
            return Err(Error::Failed(Failure::OverReserve));
        }
        Ok(plan)
    }
}

fn fit(target: u64, items: u64, prefix: u64) -> Result<u64, Error> {
    let required = u128::from(items) + u128::from(prefix);
    if required > u128::from(target) {
        return Err(Error::Overflow { required });
    }
    Ok(required as u64)
}

impl<'a, T> Request<'a, T> {
    fn valid_prefix(&self, x: &Item<T>) -> bool {
        super::valid(&x.id)
            && !x.pinned
            && x.group.is_none()
            && x.estimated > 0
            && !self.items.iter().any(|i| i.id == x.id)
    }

    // The optional reservation denotes exactly one required reduction,
    // including the case where only a previous summary must be replaced.
    fn plan(&self) -> Result<(Proposal<'a, T>, Option<u64>), Error> {
        if !super::valid(self.reason) || matches!(self.strategy, Strategy::Rolling { reserve: 0 }) {
            return Err(Error::Invalid);
        }
        let source = Bundle::new(self.items).map_err(Error::Source)?;
        if self.previous.is_some_and(|x| !self.valid_prefix(x)) {
            return Err(Error::Invalid);
        }
        let prior = self.previous.map_or(0, |p| p.estimated);
        let mut proposal = Proposal {
            prefix: self.previous.map_or(Prefix::None, Prefix::Previous),
            kept: Vec::new(),
            summarized: Vec::new(),
            omitted: Vec::new(),
            tokens: 0,
        };
        if fit(self.target, source.total, prior).is_ok() {
            proposal.kept.extend(self.items);
            return Ok((proposal, None));
        }
        match self.strategy {
            Strategy::Recent => {
                fit(self.target, source.required, prior)?;
                let Outcome::Packed(view) = source.pack(self.target - prior, Order::Recent) else {
                    return Err(Error::Invalid);
                };
                proposal.kept = view.selected;
                proposal.omitted = view.omitted;
                Ok((proposal, None))
            }
            Strategy::Rolling { reserve } => {
                let mut remaining = self.target - fit(self.target, source.required, reserve)?;
                // Stop at the first gap. Pinned groups on either side of it
                // stay in place and are never offered to the reducer.
                let mut cut = 0;
                for group in source.groups.iter().rev().filter(|g| !g.pinned) {
                    if group.cost > remaining {
                        cut = group.members.end;
                        break;
                    }
                    remaining -= group.cost;
                }
                for group in &source.groups {
                    let output = if group.pinned || group.members.start >= cut {
                        &mut proposal.kept
                    } else {
                        &mut proposal.summarized
                    };
                    output.extend(&self.items[group.members.clone()]);
                }
                Ok((proposal, Some(reserve)))
            }
        }
    }
}
