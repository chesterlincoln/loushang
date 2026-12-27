use super::monitor::{Delivery, Update};
use super::*;
use super::{
    assemble::Assembly,
    validate::{self, Checks},
};
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{self, Instant},
};

/// A bounded stream. Always finish it to confirm the terminal result.
#[must_use]
pub struct ReplyStream {
    events: mpsc::Receiver<Event>,
    worker: JoinHandle<Result<Answer, CallError>>,
    signal: Cancellation,
    observer: Option<Arc<Receipt>>,
    monitor: CallMonitor,
}

struct Receipt {
    observations: transport::Observations,
    id: String,
    monitor: CallMonitor,
    delivery: Delivery,
    recorder: Option<Arc<dyn Recorder>>,
    trace: Option<mpsc::Sender<Trace>>,
}

impl Receipt {
    fn progress(&self, stage: Stage) {
        self.log(Update {
            stage,
            worker_joined: false,
        });
    }

    fn log(&self, update: Update) {
        self.delivery
            .publish(&self.monitor, self.trace.as_ref(), update);
    }
}
impl ReplyStream {
    /// Share progress without sharing the response, credentials or control rights.
    pub fn monitor(&self) -> CallMonitor {
        self.monitor.clone()
    }
    /// None means no more deltas. Call finish even on EOF to check the result.
    pub async fn next(&mut self) -> Option<Event> {
        tokio::select! {biased;
            _=self.signal.cancelled()=>None,
            event=self.events.recv()=>event,
        }
    }
    pub async fn finish(self) -> Result<Reply, CallError> {
        self.confirm().await.map(|a| a.reply)
    }
    async fn confirm(mut self) -> Result<Answer, CallError> {
        while self.next().await.is_some() {}
        let result = (&mut self.worker).await.unwrap_or(Err(CallError::Protocol));
        let result = if self.signal.is_cancelled() {
            Err(CallError::Cancelled)
        } else {
            result
        };
        self.notify(Some(
            result.as_ref().map(|a| a.reply.stop).map_err(Clone::clone),
        ));
        result
    }
    // Only a completed join supplies a result. Drop never infers one.
    fn notify(&mut self, joined: Option<Result<Stop, CallError>>) {
        if let Some(receipt) = self.observer.take() {
            let mut attempts = receipt.observations.seal();
            let worker_joined = joined.is_some();
            let result = joined.unwrap_or(Err(CallError::Cancelled));
            receipt.log(Update {
                stage: Stage::Finished(result.clone()),
                worker_joined,
            });
            if let Some(recorder) = &receipt.recorder {
                let snapshot = receipt.monitor.snapshot();
                attempts.truncate(usize::from(snapshot.attempt));
                recorder.finished_with_transport(
                    Outcome {
                        call_id: &receipt.id,
                        attempts: snapshot.attempt,
                        result,
                        usage: &snapshot.usage,
                    },
                    &attempts,
                );
            }
        }
    }
}
impl Drop for ReplyStream {
    fn drop(&mut self) {
        if self.observer.is_some() {
            self.signal.cancel();
            self.worker.abort();
            self.notify(None);
        }
    }
}

struct State {
    assembly: Assembly,
    failed: Option<CallError>,
}

fn check_attempt(cancel: &Cancellation, deadline: Instant) -> Result<Instant, CallError> {
    let now = Instant::now();
    if cancel.is_cancelled() {
        Err(CallError::Cancelled)
    } else if now >= deadline {
        Err(CallError::Timeout)
    } else {
        Ok(now)
    }
}

/// Borrowed by one send future. Await every emission in order and propagate errors.
pub struct Output {
    attempt: u16,
    media: content::OutputMedia,
    prepared: Arc<Value>,
    state: tokio::sync::Mutex<State>,
    events: mpsc::Sender<Event>,
    receipt: Arc<Receipt>,
    cancel: Cancellation,
    deadline: Instant,
    idle_limit: Duration,
    idle_until: watch::Sender<Instant>,
}

impl Output {
    /// Report one firsthand observation during this send. Repeating the same
    /// fact is harmless. Different facts, explicit Unknown or Conflict, and
    /// status codes outside 100..=999 permanently mark this attempt Conflict.
    /// Reports after terminal sealing are ignored, including races with drop.
    /// Does not emit a part, change deadlines, authorize a retry or wait for a reader.
    pub fn report_transport(&self, fact: Transport) {
        self.receipt.observations.report(self.attempt, fact);
    }

    pub(in crate::ai) fn is_frozen(&self, body: &Value) -> bool {
        std::ptr::eq(self.prepared.as_ref(), body)
    }
    pub async fn emit(&self, part: Part) -> Result<(), CallError> {
        let mut state = self.state.lock().await;
        if let Some(err) = &state.failed {
            return Err(err.clone());
        }
        // If the adapter abandons an in-flight publication, fail closed.
        state.failed = Some(CallError::Protocol);
        let result = self.accept(&mut state.assembly, part).await;
        state.failed = result.as_ref().err().cloned();
        result
    }
    fn check(&self) -> Result<Instant, CallError> {
        let now = check_attempt(&self.cancel, self.deadline)?;
        if now >= *self.idle_until.borrow() {
            Err(CallError::IdleTimeout)
        } else {
            Ok(now)
        }
    }

    async fn accept(&self, assembly: &mut Assembly, part: Part) -> Result<(), CallError> {
        self.check()?;
        let progress = advances(&part);
        let publish = self.media.check(&part)?;
        let event = assembly.push(part)?;
        let now = self.check()?;
        if !publish {
            // Count heartbeats against the block budget and never retry them.
            return Ok(());
        }
        if progress {
            self.idle_until.send_replace(now + self.idle_limit);
        }
        match event {
            Some(event) => self.publish(event).await,
            None => Ok(()),
        }
    }

    async fn publish(&self, event: Event) -> Result<(), CallError> {
        let permit = self.reserve().await?;
        self.check()?;
        if let Event::Usage(u) = &event {
            self.receipt.monitor.usage(u);
        }
        permit.send(event);
        Ok(())
    }

    async fn reserve(&self) -> Result<mpsc::Permit<'_, Event>, CallError> {
        Ok(match self.events.try_reserve() {
            Ok(permit) => permit,
            Err(mpsc::error::TrySendError::Closed(_)) => return Err(CallError::Cancelled),
            Err(mpsc::error::TrySendError::Full(_)) => {
                // The consumer, not the provider, now controls progress.
                // Keep the total limit armed and preserve unspent idle time.
                let paused = self.check()?;
                let remaining = self.idle_until.send_replace(self.deadline) - paused;
                let permit = self
                    .events
                    .reserve()
                    .await
                    .map_err(|_| CallError::Cancelled)?;
                self.idle_until.send_replace(Instant::now() + remaining);
                permit
            }
        })
    }

    async fn idle(&self) {
        let mut updates = self.idle_until.subscribe();
        loop {
            let deadline = *updates.borrow_and_update();
            tokio::select! {
                biased;
                _=updates.changed()=>continue,
                _=time::sleep_until(deadline)=>return,
            }
        }
    }
}

fn advances(part: &Part) -> bool {
    match part {
        Part::Text(s) | Part::Reasoning(s) | Part::Arguments { fragment: s, .. } => !s.is_empty(),
        Part::Usage(u) => *u != Usage::default(),
        _ => true,
    }
}

struct Invocation {
    model: Model,
    ctx: Context,
    opts: CallOptions,
    streaming: bool,
    schema: Option<Value>,
    checks: Checks,
    adapter: Arc<dyn Adapter>,
}

impl Invocation {
    fn request(&self) -> Request<'_> {
        Request {
            model: &self.model,
            context: &self.ctx,
            generation: &self.opts.generation,
            streaming: self.streaming,
            schema: self.schema.as_ref(),
        }
    }

    fn prepare(&self) -> Result<Value, CallError> {
        self.adapter.prepare(self.request())
    }

    async fn record(
        &self,
        receipt: &Receipt,
        attempt: u16,
        body: &Value,
        cancel: &Cancellation,
        deadline: Instant,
    ) -> Result<(), CallError> {
        check_attempt(cancel, deadline)?;
        if let Some(recorder) = &receipt.recorder {
            let prepared = Prepared {
                call_id: &receipt.id,
                attempt,
                model: self.model.id(),
                body,
            };
            let commit = recorder.record_attempt(self.request(), prepared);
            let recorded = time::timeout_at(deadline, commit).await;
            check_attempt(cancel, deadline)?;
            recorded
                .map_err(|_| CallError::Timeout)?
                .map_err(|_| CallError::Recording)?;
        }
        check_attempt(cancel, deadline)?;
        Ok(())
    }

    async fn retry(
        &self,
        receipt: &Receipt,
        previous: u16,
        cancel: &Cancellation,
    ) -> Result<(Arc<Value>, Instant), CallError> {
        receipt.progress(Stage::Retry);
        time::sleep(monitor::retry_delay(previous)).await;
        if cancel.is_cancelled() {
            return Err(CallError::Cancelled);
        }
        receipt.progress(Stage::Preparing);
        let deadline = Instant::now() + self.opts.timeout;
        let next = self.prepare();
        check_attempt(cancel, deadline)?;
        Ok((Arc::new(next?), deadline))
    }

    // None permits only the next in-call retry, before any output.
    async fn transmit(&self, output: Output) -> Result<Option<Assembly>, CallError> {
        output.receipt.progress(Stage::Sending);
        output.check()?;
        let sent = tokio::select! {biased;
            _=time::sleep_until(output.deadline)=>return Err(CallError::Timeout),
            _=output.idle()=>return Err(CallError::IdleTimeout),
            result=self.adapter.send(&output.prepared,&output)=>result,
        };
        // A single poll may have consumed the whole budget without yielding.
        output.check()?;
        let state = output.state.into_inner();
        if let Some(e) = state.failed {
            return Err(e);
        }
        if sent == Err(CallError::Unavailable)
            && state.assembly.count == 0
            && output.attempt < self.opts.max_attempts
        {
            return Ok(None);
        }
        sent?;
        Ok(Some(state.assembly))
    }

    async fn drive(
        self,
        mut body: Arc<Value>,
        mut deadline: Instant,
        receipt: Arc<Receipt>,
        events: mpsc::Sender<Event>,
        cancel: Cancellation,
    ) -> Result<Answer, CallError> {
        for attempt in 1..=self.opts.max_attempts {
            if attempt > 1 {
                (body, deadline) = self.retry(&receipt, attempt - 1, &cancel).await?;
            }
            self.record(&receipt, attempt, &body, &cancel, deadline)
                .await?;
            let output = Output {
                attempt,
                media: content::OutputMedia::for_model(&self.model),
                prepared: body.clone(),
                state: tokio::sync::Mutex::new(State {
                    assembly: Assembly::new(&self.checks, &self.opts.generation.tool_choice),
                    failed: None,
                }),
                cancel: cancel.clone(),
                deadline,
                idle_limit: self.opts.idle_timeout,
                idle_until: watch::channel(Instant::now() + self.opts.idle_timeout).0,
                events: events.clone(),
                receipt: receipt.clone(),
            };
            let Some(assembly) = self.transmit(output).await? else {
                continue;
            };
            let result = assembly.finish(&self.model, &self.checks, &self.opts.generation);
            check_attempt(&cancel, deadline)?;
            return result;
        }
        Err(CallError::Unavailable)
    }
}

fn start(
    model: &Model,
    mut ctx: Context,
    opts: CallOptions,
    streaming: bool,
    schema: Option<Value>,
) -> Result<ReplyStream, CallError> {
    if opts.cancellation.is_cancelled() {
        return Err(CallError::Cancelled);
    }
    let runtime = tokio::runtime::Handle::try_current().map_err(|_| CallError::Unsupported)?;
    let checks = validate::options(model, &mut ctx, &opts, streaming, schema.as_ref())?;
    if let Some(adapter) = &opts.adapter
        && ctx
            .messages
            .iter()
            .any(|m| matches!(m, Message::AssistantText(_)))
        && !adapter.supports_assistant_text()
    {
        return Err(CallError::Unsupported);
    }
    let adapter: Arc<dyn Adapter> = match opts.adapter.clone() {
        Some(a) => a,
        None => Arc::new(crate::ai::HttpAdapter::from_env(model)?),
    };
    let id = uuid::Uuid::new_v4().to_string();
    let monitor = CallMonitor::new(&id, opts.max_attempts);
    let receipt = Arc::new(Receipt {
        observations: transport::Observations::new(opts.max_attempts),
        id,
        monitor: monitor.clone(),
        delivery: Delivery::default(),
        recorder: opts.recorder.clone(),
        trace: opts.trace.clone(),
    });
    let deadline = Instant::now() + opts.timeout;
    let signal = opts.cancellation.child_token();
    let call = Invocation {
        model: model.clone(),
        ctx,
        opts,
        streaming,
        schema,
        checks,
        adapter,
    };
    let body = Arc::new(call.prepare()?);
    let (tx, events) = mpsc::channel(16);
    receipt.progress(Stage::Preparing);
    let observer = Some(receipt.clone());
    let cancel = signal.clone();
    let worker = runtime.spawn(async move {
        tokio::select! {biased;
            _=cancel.cancelled()=>Err(CallError::Cancelled),
            result=call.drive(body,deadline,receipt,tx,cancel.clone())=>result,
        }
    });
    Ok(ReplyStream {
        events,
        worker,
        signal,
        observer,
        monitor,
    })
}

/// Start an asynchronous call on the current Tokio runtime.
pub async fn stream(
    model: &Model,
    ctx: Context,
    opts: CallOptions,
) -> Result<ReplyStream, CallError> {
    start(model, ctx, opts, true, None)
}
/// Request a non-streamed response. Streaming support is not required.
pub async fn complete(model: &Model, ctx: Context, opts: CallOptions) -> Result<Reply, CallError> {
    start(model, ctx, opts, false, None)?.finish().await
}
/// Only a complete and validated JSON answer can succeed.
pub async fn complete_structured(
    model: &Model,
    ctx: Context,
    schema: Value,
    opts: CallOptions,
) -> Result<StructuredReply, CallError> {
    let answer = start(model, ctx, opts, false, Some(schema))?
        .confirm()
        .await?;
    Ok(StructuredReply {
        value: answer.value,
        reply: answer.reply,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_empty_part_resumes_with_only_unspent_idle_time() {
        let (events, mut rx) = mpsc::channel(1);
        events.try_send(Event::Text("full".into())).unwrap();
        let deadline = Instant::now() + Duration::from_secs(600);
        let remaining = Duration::from_secs(30);
        let output = Output {
            attempt: 1,
            media: content::OutputMedia {
                text: true,
                image: false,
            },
            prepared: Arc::new(Value::Null),
            events,
            cancel: Cancellation::new(),
            deadline,
            state: tokio::sync::Mutex::new(State {
                assembly: Assembly::default(),
                failed: None,
            }),
            idle_limit: Duration::from_secs(300),
            idle_until: watch::channel(Instant::now() + remaining).0,
            receipt: Arc::new(Receipt {
                observations: transport::Observations::new(1),
                id: "test".into(),
                monitor: CallMonitor::new("test", 1),
                delivery: Delivery::default(),
                recorder: None,
                trace: None,
            }),
        };
        let pending = output.emit(Part::Text(String::new()));
        tokio::pin!(pending);
        tokio::select! {biased;
            result=&mut pending=>panic!("expected backpressure, got {result:?}"),
            _=std::future::ready(())=>{}
        }
        assert_eq!(*output.idle_until.borrow(), deadline);
        rx.recv().await.unwrap();
        pending.await.unwrap();
        let left = *output.idle_until.borrow() - Instant::now();
        assert!(!left.is_zero() && left <= remaining);
    }
}
