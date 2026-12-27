//! 两个离线宿主共享的单次检索、模型装配和原会话。
use loushang::{
    agent::{Exit, Failure},
    ai,
    harness::{
        Binding, Entry, Session,
        governance::{Interaction, Outcome, Product, Recording, Request, Run, Start, Turn},
        model_input::gate::{Assembly, Mount},
    },
};
use std::{path::Path, time::Duration};

pub const ASSEMBLY: Assembly = Assembly {
    profile: [11; 32],
    mount_profile: [10; 32],
    mount: Mount {
        graph: [8; 32],
        runtime: [9; 32],
        generation: 7,
    },
};

struct Search;
#[async_trait::async_trait]
impl Product for Search {
    fn revision(&self) -> String {
        "v1".into()
    }
    fn instructions(&self) -> String {
        "提取关键词".into()
    }
    fn tools(&self) -> Vec<ai::Tool> {
        vec![]
    }
    fn inspect(&self, _: &ai::ToolCall) -> Request {
        unreachable!()
    }
    async fn perform(
        &mut self,
        _: &ai::ToolCall,
        _: &str,
        _: &ai::Cancellation,
    ) -> Result<Outcome, Failure> {
        unreachable!()
    }
}
#[async_trait::async_trait]
impl Interaction for Search {
    fn committed(&mut self, _: &Entry) {}
    fn text(&mut self, _: &str) {}
    async fn approve(&mut self, _: &Entry) -> Option<bool> {
        unreachable!()
    }
}

pub struct Trip {
    pub model: ai::Model,
    pub session: Session,
}

impl Trip {
    pub fn open(root: &Path) -> Self {
        let model = ai::Catalog::from_json(include_str!("../../data/lab.json"))
            .unwrap()
            .resolve("lab/writer")
            .unwrap()
            .clone();
        let binding = Binding {
            session: "travel".into(),
            product: "search".into(),
            workspace: "tickets".into(),
            model: model.id().to_string(),
        };
        let session = Session::open(root, binding).unwrap();
        Self { model, session }
    }

    pub async fn run(
        &mut self,
        op: &str,
        recording: &mut dyn Recording,
        options: ai::CallOptions,
    ) -> Exit {
        let mut turn = Turn::new(self.model.clone());
        turn.options = options;
        let mut run = Run {
            session: &mut self.session,
            product: &mut Search,
            ui: &mut Search,
            approval_timeout: Duration::from_secs(5),
        };
        let Start::Finished(report) = run
            .start_recorded(op, "高铁票", turn, recording)
            .await
            .unwrap()
        else {
            panic!("unexpected replay")
        };
        report.exit
    }
}
