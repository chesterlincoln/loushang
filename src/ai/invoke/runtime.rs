use super::*;
use super::{
    assemble::Assembly,
    validate::{self, Checks},
};
use std::sync::{
    Mutex,
    atomic::{AtomicU16, Ordering},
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
}

struct Receipt {
    id: String,
    attempt: AtomicU16,
    usage: Mutex<Usage>,
    recorder: Option<Arc<dyn Recorder>>,
    trace: Option<mpsc::Sender<Trace>>,
}

impl Receipt {
    fn attempt(&self) -> u16 {
        self.attempt.load(Ordering::Acquire)
    }
    fn log(&self, stage: Stage) {
        if let Some(trace) = &self.trace {
            let _ = trace.try_send(Trace {
                call_id: self.id.clone(),
                attempt: self.attempt(),
                stage,
            });
        }
    }
}

impl ReplyStream {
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
        self.notify(result.as_ref().map(|a| a.reply.stop).map_err(Clone::clone));
        result
    }
    fn notify(&mut self, result: Result<Stop, CallError>) {
        if let Some(receipt) = self.observer.take() {
            receipt.log(Stage::Finished(result.clone()));
            if let Some(recorder) = &receipt.recorder {
                let usage = receipt
                    .usage
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                recorder.finished(Outcome {
                    call_id: &receipt.id,
                    attempts: receipt.attempt(),
                    result,
                    usage: &usage,
                });
            }
        }
    }
}
impl Drop for ReplyStream {
    fn drop(&mut self) {
        if self.observer.is_some() {
            self.signal.cancel();
            self.worker.abort();
            self.notify(Err(CallError::Cancelled));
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
        let progress = match &part {
            Part::Text(s) | Part::Reasoning(s) | Part::Arguments { fragment: s, .. } => {
                !s.is_empty()
            }
            Part::Usage(u) => *u != Usage::default(),
            _ => true,
        };
        let event = assembly.push(part)?;
        let now = self.check()?;
        if progress {
            self.idle_until.send_replace(now + self.idle_limit);
        }
        if let Some(event) = event {
            let permit = match self.events.try_reserve() {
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
            };
            self.check()?;
            if let Event::Usage(u) = &event {
                *self.receipt.usage.lock().map_err(|_| CallError::Protocol)? = u.clone();
            }
            permit.send(event);
        }
        Ok(())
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
    fn prepare(&self) -> Result<Value, CallError> {
        self.adapter.prepare(Request {
            model: &self.model,
            context: &self.ctx,
            generation: &self.opts.generation,
            streaming: self.streaming,
            schema: self.schema.as_ref(),
        })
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
                receipt.log(Stage::Retry);
                time::sleep(Duration::from_millis(50 * u64::from(attempt - 1))).await;
                if cancel.is_cancelled() {
                    return Err(CallError::Cancelled);
                }
                receipt.attempt.store(attempt, Ordering::Release);
                receipt.log(Stage::Preparing);
                deadline = Instant::now() + self.opts.timeout;
                let next = self.prepare();
                check_attempt(&cancel, deadline)?;
                body = Arc::new(next?);
            }
            check_attempt(&cancel, deadline)?;
            if let Some(recorder) = &receipt.recorder {
                let request = Prepared {
                    call_id: &receipt.id,
                    attempt,
                    model: self.model.id(),
                    body: &body,
                };
                let recorded = time::timeout_at(deadline, recorder.record(request)).await;
                check_attempt(&cancel, deadline)?;
                recorded
                    .map_err(|_| CallError::Timeout)?
                    .map_err(|_| CallError::Recording)?;
            }
            check_attempt(&cancel, deadline)?;
            let output = Output {
                prepared: body.clone(),
                state: tokio::sync::Mutex::new(State {
                    assembly: Assembly::default(),
                    failed: None,
                }),
                cancel: cancel.clone(),
                deadline,
                idle_limit: self.opts.idle_timeout,
                idle_until: watch::channel(Instant::now() + self.opts.idle_timeout).0,
                events: events.clone(),
                receipt: receipt.clone(),
            };
            receipt.log(Stage::Sending);
            output.check()?;
            let sent = tokio::select! {biased;
                _=time::sleep_until(deadline)=>return Err(CallError::Timeout),
                _=output.idle()=>return Err(CallError::IdleTimeout),
                result=self.adapter.send(&body,&output)=>result,
            };
            // A single poll may have consumed the whole budget without yielding.
            output.check()?;
            let state = output.state.into_inner();
            if let Some(e) = state.failed {
                return Err(e);
            }
            if sent == Err(CallError::Unavailable)
                && state.assembly.count == 0
                && attempt < self.opts.max_attempts
            {
                continue;
            }
            sent?;
            let result = state
                .assembly
                .finish(&self.model, &self.checks, &self.opts.generation);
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
    let receipt = Arc::new(Receipt {
        id: uuid::Uuid::new_v4().to_string(),
        attempt: AtomicU16::new(1),
        usage: Mutex::default(),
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
    receipt.log(Stage::Preparing);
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
