use loushang::{
    apphost::{Line, Phase, View},
    clients::*,
};
fn main() {
    let view = View {
        phase: Phase::Pending(7),
        cursor: 7,
        owner: true,
        note_recorded: false,
        status: "待审批".into(),
        draft: String::new(),
        preview: Some("修改 addition.py".into()),
        work: Default::default(),
        lines: vec![Line {
            sequence: 7,
            kind: "proposal".into(),
            text: "修改 addition.py\n-a - b\n+a + b".into(),
        }],
    };
    println!("{}{}", transcript(&view), hint(&view));
    println!("{:?}", parse(":no 7"));
}
