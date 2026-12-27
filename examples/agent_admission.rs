//! Run offline with the default one-way switch or with --lease.
use loushang::{agent::*, ai::*};
use serde_json::Value;
use std::{process::ExitCode, sync::Arc};

struct Offline;
#[async_trait::async_trait]
impl Adapter for Offline {
    fn prepare(&self, _: Request<'_>) -> Result<Value, CallError> {
        Ok(Value::Null)
    }
    async fn send(&self, _: &Value, out: &Output) -> Result<(), CallError> {
        out.emit(Part::Text("九点开馆".into())).await?;
        out.emit(Part::End(Stop::Complete)).await
    }
}

struct Desk {
    authorized: Box<dyn Fn() -> bool + Send>,
    answer: Option<String>,
}
#[async_trait::async_trait]
impl Host for Desk {
    async fn prepare(&mut self, _: u16) -> Result<Sample, Failure> {
        let catalog = CatalogLayers {
            user: &[include_str!("../data/lab.json")],
            project: &[],
        }
        .build()
        .map_err(|_| Failure::Policy)?;
        let model = catalog.resolve("lab/writer").map_err(|_| Failure::Policy)?;
        Ok(Sample {
            model: model.clone(),
            context: Context::user("几点开馆？"),
            options: CallOptions::with_adapter(Offline),
        })
    }
    fn admit_sample(&mut self) -> Result<(), Failure> {
        (self.authorized)().then_some(()).ok_or(Failure::Policy)
    }
    async fn commit(&mut self, reply: &Reply) -> Result<(), Failure> {
        self.answer = Some(reply.text.clone());
        Ok(())
    }
    async fn execute(&mut self, _: &ToolCall, _: &Cancellation) -> Result<Control, Failure> {
        Err(Failure::Policy)
    }
}

fn open_desk(use_lease: bool) -> (Desk, Box<dyn FnOnce()>) {
    let mut desk = Desk {
        authorized: Box::new(|| false),
        answer: None,
    };
    if use_lease {
        let owner = Arc::new(());
        let lease = Arc::downgrade(&owner);
        desk.authorized = Box::new(move || lease.upgrade().is_some());
        (desk, Box::new(move || drop(owner)))
    } else {
        let revoked = Cancellation::new();
        let check = revoked.clone();
        desk.authorized = Box::new(move || !check.is_cancelled());
        (desk, Box::new(move || revoked.cancel()))
    }
}

async fn query(use_lease: bool) -> bool {
    let (mut old, revoke) = open_desk(use_lease);
    revoke();
    let denied = run(&mut old, Limits::default(), Cancellation::new()).await;
    if denied.exit != Exit::Failed(Failure::Policy) || denied.turns != 0 || old.answer.is_some() {
        return false;
    }
    println!("旧资格失效，采样零次");
    let (mut current, close) = open_desk(use_lease);
    let done = run(&mut current, Limits::default(), Cancellation::new()).await;
    close();
    done.exit == Exit::Complete && done.turns == 1 && current.answer.as_deref() == Some("九点开馆")
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let use_lease = match (args.next(), args.next()) {
        (None, None) => false,
        (Some(arg), None) if arg == "--lease" => true,
        _ => {
            eprintln!("可选参数 --lease");
            return ExitCode::from(2);
        }
    };
    if !query(use_lease).await {
        eprintln!("请核对离线配置和回执");
        return ExitCode::FAILURE;
    }
    println!("新资格采样一次\n离线答复，九点开馆");
    ExitCode::SUCCESS
}
