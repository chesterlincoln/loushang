use loushang::{
    agent::{Failure, InputKind},
    ai::Message,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Notice,
    Unit,
    Old,
    Next,
}

impl Item {
    fn input(self) -> (InputKind, &'static str) {
        match self {
            Self::Notice => (InputKind::Mailbox, "已复核"),
            Self::Unit => (InputKind::Steering, "注明单位"),
            Self::Old => (InputKind::Steering, "按箱计"),
            Self::Next => (InputKind::FollowUp, "生成标题"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Queued,
    Withdrawn,
    Committed,
}

// 四个固定身份。保留收据，重投不能复活已撤回项。
#[derive(Default)]
pub struct Inbox(Vec<(Item, Stage)>);

impl Inbox {
    pub fn offer(&mut self, item: Item) -> Result<Stage, Failure> {
        if let Some((_, stage)) = self.0.iter().find(|(id, _)| *id == item) {
            return Ok(*stage);
        }
        if self.0.contains(&(Item::Next, Stage::Committed)) {
            return Err(Failure::Policy);
        }
        self.0.push((item, Stage::Queued));
        Ok(Stage::Queued)
    }

    pub fn withdraw(&mut self, item: Item) -> bool {
        if item == Item::Notice {
            return false;
        }
        let Some(entry) = self.0.iter_mut().find(|e| **e == (item, Stage::Queued)) else {
            return false;
        };
        entry.1 = Stage::Withdrawn;
        true
    }

    pub(super) fn deliver(
        &mut self,
        kind: InputKind,
        log: &mut Vec<Message>,
    ) -> Result<bool, Failure> {
        let Some(index) = self
            .0
            .iter()
            .position(|(id, stage)| *stage == Stage::Queued && id.input().0 == kind)
        else {
            return Ok(false);
        };
        // 判空之后到达的当前任务输入不能随切换一起带走。
        if kind == InputKind::FollowUp
            && self
                .0
                .iter()
                .any(|(id, stage)| *stage == Stage::Queued && *id != Item::Next)
        {
            return Err(Failure::Policy);
        }
        let (id, stage) = &mut self.0[index];
        log.push(Message::User(id.input().1.into()));
        *stage = Stage::Committed;
        Ok(true)
    }
}
