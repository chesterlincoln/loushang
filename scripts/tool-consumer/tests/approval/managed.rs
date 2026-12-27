use super::*;
use loushang::{
    agent::Exit,
    ai::Catalog,
    harness::{
        Binding,
        governance::Start,
        managed::{Access, Control, Managed},
        tools::Registration,
    },
};
#[path = "../../offline.rs"]
mod offline;
impl Control for Host {
    fn permits(&self, b: &Binding, a: Access<'_>) -> bool {
        b.session == "demo"
            && b.product == "archive"
            && b.workspace == "private"
            && matches!(
                a,
                Access::Read
                    | Access::Run { recorded: false }
                    | Access::Bind(..)
                    | Access::Publish(_)
            )
    }
}

#[tokio::test]
async fn managed_delegate_and_actual_model_response() {
    let model = Catalog::builtin()
        .unwrap()
        .resolve("deepseek:deepseek-v4-pro")
        .unwrap()
        .clone();
    for refuse in [true, false] {
        let mut h = Host {
            refuse,
            ..Host::default()
        };
        let mut p = Archive::new("甲");
        let (dir, s) = archive::session(&model.id().to_string()).unwrap();
        let b = s.binding().clone();
        let (mut m, mut recovery) =
            Managed::bind(s, &mut p, &mut h, model.clone(), &["archive"]).unwrap();
        let v = m.status().unwrap().selection;
        let selected = m
            .publish(
                &v,
                &[Registration {
                    name: "archive".into(),
                    source: "local".into(),
                    allowed: true,
                }],
            )
            .unwrap();
        let before = wall();
        let result = m
            .start(&selected, "ask", "归档", offline::turn(&model, "one"), None)
            .await
            .unwrap();
        assert!(matches!(result,Start::Finished(report) if report.exit==Exit::Complete));
        drop(m);
        assert!(recovery.take().unwrap().is_none());
        assert_eq!(p.saved.len(), usize::from(!refuse));
        assert_eq!(h.bodies.len(), usize::from(!refuse));
        assert!(
            matches!(h.delivered[0].action,Action::Propose{expires,..} if (before+15..=wall()+16).contains(&expires))
        );
        let s = Session::open(dir.path(), b).unwrap();
        let text = if refuse {
            "已收到拒绝"
        } else {
            "已收到成功"
        };
        assert!(
            s.since(0)
                .unwrap()
                .iter()
                .any(|e| matches!(&e.action,Action::Assistant{text:msg,..} if msg==text))
        );
        drop(s);
        dir.close().unwrap();
    }
}
