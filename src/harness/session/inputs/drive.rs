//! The first writer and its admitted queue stay together until the run ends.
use super::{Binding, Change, Checkpoint, Error, Lane, Receipt, Record, Request, Session, View};
use crate::{
    agent::{Failure, InputKind, Report},
    ai::Cancellation,
    harness::{
        Action, SessionDirectory,
        governance::{Interaction, Product, Recording, Run, Turn},
    },
};
use std::{sync::Arc, time::Duration};

/// Unique writer for a newly admitted first turn. Dropping it releases the
/// writer without interrupting the turn or proving the outcome of any call.
pub struct Queued {
    session: Session,
    gate: Gate,
    spent: bool,
}
struct Gate {
    mark: Checkpoint,
    permit: Box<dyn Fn(&Request) -> bool + Send>,
}

/// Called by a trusted host with an exclusive intent in a registered source.
/// The bounded, non-reentrant save callback must independently retain the
/// initial checkpoint before publication. Do not retry an uncertain outcome.
/// Verify and retain the first history proof separately before driving.
/// Serialize each change with permit, control transfers and disclosure.
pub fn create_first_with_inputs(
    directory: &SessionDirectory,
    binding: &Binding,
    op: &str,
    prompt: &str,
    permit: impl Fn(&Request) -> bool + Send + 'static,
    save: impl FnOnce(&Checkpoint) -> Result<(), Error>,
) -> Result<Queued, Error> {
    crate::harness::storage::validate(binding)?;
    let mut view = View::empty(binding.clone())?;
    let bytes = Arc::make_mut(&mut view.file).encode()?;
    let mark = view.checkpoint();
    let mut session = directory.queued_root(binding, op, prompt, &bytes, || save(&mark))?;
    let gate = Gate {
        mark,
        permit: Box::new(permit),
    };
    gate.current(&mut session)?;
    Ok(Queued {
        session,
        gate,
        spent: false,
    })
}

impl Gate {
    fn current(&self, session: &mut Session) -> Result<View, Error> {
        let view = session.inputs()?;
        if view.checkpoint() != self.mark {
            return Err(Error::Stale);
        }
        Ok(view)
    }
    fn change(&mut self, session: &mut Session, request: Request) -> Result<Receipt, Error> {
        if !(self.permit)(&request) {
            return Err(Error::Denied);
        }
        let view = self.current(session)?;
        let receipt = session.change_inputs(&view, request.clone())?;
        let after = session.inputs()?;
        after.verify_prefix(&self.mark)?;
        if !confirmed(&view, &after, &request, receipt) {
            return Err(Error::Stale);
        }
        self.mark = after.checkpoint();
        Ok(receipt)
    }
}

fn confirmed(before: &View, after: &View, request: &Request, receipt: Receipt) -> bool {
    after.find(&request.id).is_some_and(|record| {
        record.position == receipt.position
            && &record.request == request
            && record.leaf == before.leaf()
            && record.turn == before.turn()
    })
}

/// Short-lived admission access. Does not confer session or execution rights.
pub struct Inbox<'a> {
    session: &'a mut Session,
    gate: &'a mut Gate,
}
impl Inbox<'_> {
    /// Same policy as [Queued::change]. Preserve the updated checkpoint
    /// before acknowledging. Return Storage from collect on uncertainty.
    pub fn change(&mut self, request: Request) -> Result<Receipt, Error> {
        self.gate.change(self.session, request)
    }
    pub fn checkpoint(&self) -> &Checkpoint {
        &self.gate.mark
    }
}

impl Queued {
    pub fn session(&self) -> &Session {
        &self.session
    }
    pub fn checkpoint(&self) -> &Checkpoint {
        &self.gate.mark
    }
    /// Admit a frozen request or targeted withdrawal, never start work.
    /// Store the new checkpoint and receipt independently. On ambiguous
    /// publication stop using this writer and inspect the original intent.
    pub fn change(&mut self, request: Request) -> Result<Receipt, Error> {
        if self.spent {
            return Err(Error::State);
        }
        self.gate.change(&mut self.session, request)
    }
    /// Drive the already admitted Begin exactly once, on a storage worker.
    /// Collect ready requests without waiting at editable boundaries.
    /// Authorize the original record against current authority at selection.
    /// Use Interaction to confirm progress and latch loss of storage or control.
    /// Check the real recipient and permission at each actual attempt.
    /// An outer error freezes the budget until reconciled. Never replay.
    pub async fn drive(
        mut self,
        product: &mut dyn Product,
        ui: &mut dyn Interaction,
        approval_timeout: Duration,
        turn: Turn,
        collect: impl FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send,
        authorize: impl FnMut(&Record) -> Result<(), Failure> + Send,
    ) -> Result<(Report, View), Failure> {
        self.drive_inner(
            product,
            ui,
            approval_timeout,
            turn,
            None,
            collect,
            authorize,
        )
        .await
    }

    /// Drive the first Begin with a separate recording policy per sample.
    ///
    /// The first poll spends this writer, even on error or cancellation.
    /// Supplying a fixed recorder in Turn is an error. Admit new requests
    /// only through the Inbox while driving. Reuse cannot start another turn.
    ///
    /// Run on a storage worker. Keep the original authority independently.
    /// Cancel with the original token and wait for completion. Even on error,
    /// retire the recorder and reconcile all preparations, the original queue
    /// and the session before releasing this writer. Never retry an uncertain
    /// effect. Dropping the future cannot wait for a blocking recorder.
    #[expect(
        clippy::too_many_arguments,
        reason = "same explicit controls as Queued::drive plus the recording policy"
    )]
    pub async fn drive_recorded(
        &mut self,
        product: &mut dyn Product,
        ui: &mut dyn Interaction,
        approval_timeout: Duration,
        turn: Turn,
        recording: &mut dyn Recording,
        collect: impl FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send,
        authorize: impl FnMut(&Record) -> Result<(), Failure> + Send,
    ) -> Result<(Report, View), Failure> {
        self.drive_inner(
            product,
            ui,
            approval_timeout,
            turn,
            Some(recording),
            collect,
            authorize,
        )
        .await
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "shared implementation of the two public entry points"
    )]
    async fn drive_inner(
        &mut self,
        product: &mut dyn Product,
        ui: &mut dyn Interaction,
        approval_timeout: Duration,
        turn: Turn,
        recording: Option<&mut dyn Recording>,
        mut collect: impl FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send,
        mut authorize: impl FnMut(&Record) -> Result<(), Failure> + Send,
    ) -> Result<(Report, View), Failure> {
        self.claim(&turn, &recording)?;
        let mut run = Run {
            session: &mut self.session,
            product,
            ui,
            approval_timeout,
        };
        run.ui.verify()?;
        run.validate_turn(&turn)?;
        let prompt = first_prompt(run.session)?;
        let delivery = Delivery {
            gate: &mut self.gate,
            collect: &mut collect,
            authorize: &mut authorize,
        };
        delivery.verify(run.session)?;
        let report = run
            .drive(1, &prompt, turn, recording, Some(delivery))
            .await?;
        let view = self
            .gate
            .current(run.session)
            .map_err(|_| Failure::Storage)?;
        run.ui.verify()?;
        Ok((report, view))
    }

    // Spend the writer before any fallible check, callback or suspension.
    fn claim(
        &mut self,
        turn: &Turn,
        recording: &Option<&mut dyn Recording>,
    ) -> Result<(), Failure> {
        if std::mem::replace(&mut self.spent, true)
            || (recording.is_some() && turn.options.recorder.is_some())
        {
            return Err(Failure::Policy);
        }
        Ok(())
    }
}

fn first_prompt(session: &Session) -> Result<String, Failure> {
    let [first] = session.since(0).map_err(|_| Failure::Storage)? else {
        return Err(Failure::Policy);
    };
    let Action::Begin { prompt } = &first.action else {
        return Err(Failure::Policy);
    };
    Ok(prompt.clone())
}

pub(in crate::harness) struct Delivery<'a> {
    gate: &'a mut Gate,
    collect: &'a mut (dyn FnMut(&mut Inbox<'_>) -> Result<(), Failure> + Send),
    authorize: &'a mut (dyn FnMut(&Record) -> Result<(), Failure> + Send),
}
impl Delivery<'_> {
    pub(in crate::harness) fn verify(&self, session: &mut Session) -> Result<View, Failure> {
        self.gate.current(session).map_err(|_| Failure::Storage)
    }
    fn collect_ready(&mut self, run: &mut Run<'_>) -> Result<View, Failure> {
        (self.collect)(&mut Inbox {
            session: run.session,
            gate: self.gate,
        })?;
        run.ui.verify()?;
        self.verify(run.session)
    }
    pub(in crate::harness) fn receive(
        &mut self,
        run: &mut Run<'_>,
        kind: InputKind,
        cancel: &Cancellation,
    ) -> Result<Option<(u64, String)>, Failure> {
        let lane = Lane::try_from(kind).map_err(|_| Failure::Policy)?;
        let view = self.collect_ready(run)?;
        if lane == Lane::FollowUp && view.next(Lane::Steering).is_some() {
            return Err(Failure::Policy);
        }
        let Some(item) = view.next(lane) else {
            return Ok(None);
        };
        (self.authorize)(item)?;
        run.ui.verify()?;
        if cancel.is_cancelled() {
            return Err(Failure::Cancelled);
        }
        self.commit(run.session, &view, item).map(Some)
    }
    fn commit(
        &self,
        session: &mut Session,
        view: &View,
        item: &Record,
    ) -> Result<(u64, String), Failure> {
        let Change::Submit { text, .. } = &item.request.change else {
            return Err(Failure::Policy);
        };
        let sequence = session
            .commit_input(view, &item.request)
            .map_err(|_| Failure::Storage)?;
        let after = self.verify(session)?;
        if after.committed().last() != Some((sequence, item)) || after.leaf() != sequence {
            return Err(Failure::Storage);
        }
        Ok((sequence, text.clone()))
    }
}
