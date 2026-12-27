//! 仅供离线黑盒测试的合成输入。两个分支故意共用原库与会话。
use loushang::{
    ai,
    harness::{
        Binding,
        model_input::{Projection, gate::Site},
    },
    harnesswork::{
        Admission, Ledger, Origin, Scope, Step, WorkId,
        rebuild::{Frame, Readback},
    },
    production::handoff::Sample,
};
use serde_json::json;

fn scope() -> Scope {
    Scope {
        product: "reports".into(),
        workspace: "lab".into(),
    }
}

fn origin(branch: u8) -> Origin {
    Origin {
        store: "archive".into(),
        session: "notes".into(),
        branch: format!("branch-{branch}"),
    }
}

pub fn accepted_frame() -> Frame {
    let mut ledger = Ledger::new(scope()).unwrap();
    let receipt = ledger
        .accept(Admission {
            operation: "accept".into(),
            work: WorkId {
                scope: scope(),
                id: "weekly".into(),
            },
            target: "report".into(),
            revision: 1,
            batch: "batch-1".into(),
            method: "draft".into(),
            method_revision: 1,
            binding: "snapshot-1".into(),
            steps: vec![Step {
                id: "write".into(),
                role: "writer".into(),
            }],
            origins: vec![origin(1), origin(2)],
        })
        .unwrap();
    ledger.capture(&receipt).unwrap()
}

pub fn accepted() -> Readback {
    let frame = accepted_frame();
    Readback::open(&frame.mark, &frame.bytes).unwrap()
}

fn model() -> ai::Model {
    ai::Catalog::from_json(include_str!("../../data/lab.json"))
        .unwrap()
        .resolve("lab/writer")
        .unwrap()
        .clone()
}

pub fn sample(branch: u8, site: u8) -> Sample {
    let origin = origin(branch);
    let Scope { product, workspace } = scope();
    // 合成 ReplyAnchor v1，仅验证关联。真实宿主从 Sampling 保留原件。
    let reply = serde_json::from_value(json!({
        "format": 1,
        "prefix": {"format": 1, "through": 3, "digest": vec![site; 32]},
        "operation": format!("1da22b00-9cd6-45ff-a36a-{site:012x}")
    }))
    .unwrap();
    Sample {
        binding: Binding {
            session: origin.session.clone(),
            product,
            workspace,
            model: model().id().to_string(),
        },
        origin,
        source: [branch; 32],
        site: Site::new([site; 32]).unwrap(),
        begin: 1,
        round: 1,
        product_revision: "v1".into(),
        reply,
    }
}

pub fn input(call: &str, attempt: u16, prompt: &str, body: &str) -> Projection {
    let model = model();
    Projection::capture(
        ai::Request {
            model: &model,
            context: &ai::Context::user(prompt),
            generation: &ai::Generation::default(),
            streaming: false,
            schema: None,
        },
        ai::Prepared {
            model: model.id(),
            call_id: call,
            attempt,
            body: &json!({"text": body}),
        },
    )
    .unwrap()
}
