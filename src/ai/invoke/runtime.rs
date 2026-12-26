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
    sync::mpsc,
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

/// Borrowed by one send future. An adapter must propagate emission errors.
pub struct Output {
    prepared: Arc<Value>,
    state: tokio::sync::Mutex<State>,
    events: mpsc::Sender<Event>,
    receipt: Arc<Receipt>,
    progress: Mutex<Instant>,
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
        let progress = match &part {
            Part::Text(s) | Part::Reasoning(s) | Part::Arguments { fragment: s, .. } => {
                !s.is_empty()
            }
            Part::Usage(u) => *u != Usage::default(),
            _ => true,
        };
        let event = match state.assembly.push(part) {
            Err(e) => {
                state.failed = Some(e.clone());
                return Err(e);
            }
            Ok(event) => event,
        };
        if progress {
            *self.progress.lock().map_err(|_| CallError::Protocol)? = Instant::now();
        }
        if let Some(event) = event {
            if let Event::Usage(u) = &event {
                *self.receipt.usage.lock().map_err(|_| CallError::Protocol)? = u.clone();
            }
            self.events
                .send(event)
                .await
                .map_err(|_| CallError::Cancelled)?;
        }
        Ok(())
    }
    async fn idle(&self, limit: Duration) {
        loop {
            let deadline = *self.progress.lock().unwrap_or_else(|e| e.into_inner()) + limit;
            if Instant::now() >= deadline {
                return;
            }
            time::sleep_until(deadline).await;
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
    ) -> Result<Answer, CallError> {
        for attempt in 1..=self.opts.max_attempts {
            if attempt > 1 {
                receipt.log(Stage::Retry);
                time::sleep(Duration::from_millis(50 * u64::from(attempt - 1))).await;
                receipt.attempt.store(attempt, Ordering::Release);
                receipt.log(Stage::Preparing);
                deadline = Instant::now() + self.opts.timeout;
                body = Arc::new(self.prepare()?);
            }
            if self.opts.cancellation.is_cancelled() {
                return Err(CallError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(CallError::Timeout);
            }
            if let Some(recorder) = &receipt.recorder {
                let request = Prepared {
                    call_id: &receipt.id,
                    attempt,
                    model: self.model.id(),
                    body: &body,
                };
                time::timeout_at(deadline, recorder.record(request))
                    .await
                    .map_err(|_| CallError::Timeout)?
                    .map_err(|_| CallError::Recording)?;
            }
            if self.opts.cancellation.is_cancelled() {
                return Err(CallError::Cancelled);
            }
            if Instant::now() >= deadline {
                return Err(CallError::Timeout);
            }
            let output = Output {
                prepared: body.clone(),
                state: tokio::sync::Mutex::new(State {
                    assembly: Assembly::default(),
                    failed: None,
                }),
                progress: Mutex::new(Instant::now()),
                events: events.clone(),
                receipt: receipt.clone(),
            };
            receipt.log(Stage::Sending);
            let sent = tokio::select! {biased;
                _=time::sleep_until(deadline)=>return Err(CallError::Timeout),
                _=output.idle(self.opts.idle_timeout)=>return Err(CallError::IdleTimeout),
                result=self.adapter.send(&body,&output)=>result,
            };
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
            return state
                .assembly
                .finish(&self.model, &self.checks, &self.opts.generation);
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
            result=call.drive(body,deadline,receipt,tx)=>result,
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
