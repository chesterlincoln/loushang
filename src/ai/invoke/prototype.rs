//! Prototype only: buffers the fake model's events, no real credentials or IO.
use super::*;
use std::collections::VecDeque;
use std::sync::Mutex;

#[derive(Default)]
pub struct Output(Mutex<Vec<Part>>);
impl Output {
    pub async fn emit(&self, part: Part) -> Result<(), CallError> {
        self.0.lock().unwrap().push(part);
        Ok(())
    }
}
pub struct ReplyStream {
    events: VecDeque<Event>,
    result: Option<Result<Reply, CallError>>,
    observer: Option<Arc<dyn Recorder>>,
    cancel: Cancellation,
    usage: Usage,
}
impl ReplyStream {
    pub async fn next(&mut self) -> Option<Event> {
        if self.cancel.is_cancelled() {
            None
        } else {
            self.events.pop_front()
        }
    }
    pub async fn finish(mut self) -> Result<Reply, CallError> {
        let result = if self.cancel.is_cancelled() {
            Err(CallError::Cancelled)
        } else {
            self.result.take().ok_or(CallError::Protocol)?
        };
        self.notify(&result);
        result
    }
    fn notify(&mut self, result: &Result<Reply, CallError>) {
        if let Some(observer) = self.observer.take() {
            observer.finished(Outcome {
                call_id: "mock",
                attempts: 1,
                usage: &self.usage,
                result: result.as_ref().map(|r| r.stop).map_err(Clone::clone),
            });
        }
    }
}
impl Drop for ReplyStream {
    fn drop(&mut self) {
        self.notify(&Err(CallError::Cancelled));
    }
}
async fn run(
    model: &Model,
    ctx: Context,
    opts: CallOptions,
    streaming: bool,
    schema: Option<&Value>,
) -> Result<ReplyStream, CallError> {
    if opts.cancellation.is_cancelled() {
        return Err(CallError::Cancelled);
    }
    let validator = schema
        .map(jsonschema::validator_for)
        .transpose()
        .map_err(|_| CallError::InvalidInput)?;
    let adapter = opts.adapter.ok_or(CallError::Unsupported)?;
    let prepared = adapter.prepare(Request {
        model,
        context: &ctx,
        generation: &opts.generation,
        streaming,
        schema,
    })?;
    let mut events = VecDeque::new();
    let mut usage = Usage::default();
    let result = async {
        if let Some(recorder) = &opts.recorder {
            recorder
                .record(Prepared {
                    call_id: "mock",
                    attempt: 1,
                    model: model.id(),
                    body: &prepared,
                })
                .await
                .map_err(|_| CallError::Recording)?;
        }
        let out = Output::default();
        let sent = adapter.send(&prepared, &out).await;
        let parts = out.0.into_inner().unwrap();
        for p in &parts {
            if let Part::Usage(u) = p {
                usage = u.clone();
            }
        }
        sent?;
        let reply = assemble(model, parts, &mut events)?;
        if let Some(validator) = validator {
            if reply.stop == Stop::Length {
                return Err(CallError::Truncated);
            }
            let value = serde_json::from_str(&reply.text).map_err(|_| CallError::InvalidOutput)?;
            if reply.stop != Stop::Complete || !validator.is_valid(&value) {
                return Err(CallError::InvalidOutput);
            }
        }
        Ok(reply)
    }
    .await;
    Ok(ReplyStream {
        events,
        result: Some(result),
        observer: opts.recorder,
        cancel: opts.cancellation,
        usage,
    })
}
fn assemble(
    model: &Model,
    parts: Vec<Part>,
    events: &mut VecDeque<Event>,
) -> Result<Reply, CallError> {
    let mut text = String::new();
    let mut calls = Vec::new();
    let mut usage = Usage::default();
    let mut tool = None;
    for part in parts {
        match part {
            Part::Text(chunk) => {
                text.push_str(&chunk);
                events.push_back(Event::Text(chunk));
            }
            Part::ToolStart { id, name, index: 0 } => tool = Some((id, name, String::new())),
            Part::Arguments { index: 0, fragment } => {
                let (_, _, ref mut buf) = *tool.as_mut().ok_or(CallError::Protocol)?;
                buf.push_str(&fragment);
                events.push_back(Event::ToolFragment {
                    index: 0,
                    arguments: fragment,
                });
            }
            Part::Usage(u) => {
                usage = u.clone();
                events.push_back(Event::Usage(u));
            }
            Part::End(stop) => {
                if let Some((id, name, buf)) = tool {
                    let Ok(arguments) = serde_json::from_str(&buf) else {
                        return Err(CallError::Protocol);
                    };
                    calls.push(ToolCall {
                        id,
                        name,
                        arguments,
                    });
                }
                let reply = Reply {
                    model: model.id().clone(),
                    text,
                    reasoning: String::new(),
                    calls,
                    usage,
                    stop,
                    cost: None,
                    repairs: 0,
                    images: vec![],
                };
                return Ok(reply);
            }
            _ => return Err(CallError::Unsupported),
        }
    }
    Err(CallError::Protocol)
}

pub async fn stream(
    model: &Model,
    ctx: Context,
    opts: CallOptions,
) -> Result<ReplyStream, CallError> {
    run(model, ctx, opts, true, None).await
}
pub async fn complete(model: &Model, ctx: Context, opts: CallOptions) -> Result<Reply, CallError> {
    run(model, ctx, opts, false, None).await?.finish().await
}
pub async fn complete_structured(
    model: &Model,
    ctx: Context,
    schema: Value,
    opts: CallOptions,
) -> Result<StructuredReply, CallError> {
    let reply = run(model, ctx, opts, false, Some(&schema))
        .await?
        .finish()
        .await?;
    let value = serde_json::from_str(&reply.text).map_err(|_| CallError::InvalidOutput)?;

    Ok(StructuredReply { value, reply })
}
