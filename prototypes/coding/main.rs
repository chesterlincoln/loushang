//! A client of the in-memory interface. No filesystem or network permissions.
mod session;
use session::{Decision::*, Resolution::*, Session};

fn main() {
    let mut work = Session::new("return a - b");
    let first = work.repair("修复加法").unwrap();
    println!("{first:?} → {:?}", work.decide(first.id, Reject));
    let next = work.repair("修复加法").unwrap();
    println!("{next:?} → {:?}", work.decide(next.id, Allow));
    let test = work.verify().unwrap();
    println!("{test:?} → {:?}", work.decide(test.id, Allow));
    let reopened = work.reopen();
    println!(
        "恢复后 {:?}，文件内容 {}",
        reopened.history(),
        reopened.source()
    );
    let mut work = Session::new("return a - b");
    let edit = work.repair("修复加法").unwrap();
    work.lose_next_receipt();
    work.decide(edit.id, Allow).unwrap();
    let mut work = work.reopen();
    let id = work.unresolved().unwrap();
    println!(
        "操作 {id} 结果未知，已停止。先核对当前内容 {}，再确认或放弃。",
        work.source()
    );
    let judgement = if work.source() == "return a + b" {
        Observed
    } else {
        Abandoned
    };
    work.resolve(id, judgement).unwrap();
    println!(
        "用户核实记录 {:?}，后续验证须单独审批。",
        work.resolution(id)
    );
}

#[cfg(test)]
mod checks {
    use super::*;
    use session::{Error::*, Outcome::*};

    #[test]
    fn refusal_requires_another_request_and_distinct_test_approval() {
        let mut work = Session::new("return a - b");
        let first = work.repair("修复加法").unwrap();
        assert_eq!(work.verify(), Err(Busy));
        assert_eq!(work.decide(first.id, Reject), Ok(Denied));
        assert_eq!(work.source(), "return a - b");
        assert_eq!(work.decide(first.id, Allow), Err(Conflict));
        let fresh = work.repair("修复加法").unwrap();
        assert_eq!(work.decide(fresh.id, Allow), Ok(Edited));
        assert_eq!(work.source(), "return a + b");
        assert_eq!(work.decide(fresh.id, Allow), Ok(Edited));
        assert_eq!(work.history(), [Denied, Edited]);
        let test = work.verify().unwrap();
        assert_eq!(work.decide(test.id, Allow), Ok(Passed));
        assert_eq!(work.reopen().history(), [Denied, Edited, Passed]);
    }

    #[test]
    fn stale_approval_cannot_overwrite_user_edits() {
        let mut work = Session::new("return a - b");
        let edit = work.repair("修复加法").unwrap();
        work.external_edit("user version");
        assert_eq!(work.decide(edit.id, Allow), Ok(Stale));
        assert_eq!(work.source(), "user version");
    }

    #[test]
    fn opening_history_invalidates_pending_decisions() {
        let mut work = Session::new("return a - b");
        let edit = work.repair("修复加法").unwrap();
        let mut resumed = work.reopen();
        assert_eq!(resumed.decide(edit.id, Allow), Err(NoRequest));
        assert_eq!(resumed.source(), "return a - b");
        let test = resumed.verify().unwrap();
        assert_eq!(resumed.decide(test.id, Allow), Ok(Failed));
    }

    #[test]
    fn ambiguous_result_stops_automatic_progress() {
        let mut work = Session::new("return a - b");
        let edit = work.repair("修复加法").unwrap();
        work.lose_next_receipt();
        assert_eq!(work.decide(edit.id, Allow), Ok(Unknown));
        let mut resumed = work.reopen();
        assert_eq!(resumed.decide(edit.id, Allow), Ok(Unknown));
        assert_eq!(resumed.verify(), Err(Unresolved));
        assert_eq!(resumed.history(), [Unknown]);
        assert_eq!(resumed.resolve(edit.id + 1, Observed), Err(NoRequest));
        assert_eq!(resumed.unresolved(), Some(edit.id));
        resumed.resolve(edit.id, Observed).unwrap();
        let mut resumed = resumed.reopen();
        assert_eq!(resumed.resolution(edit.id), Some(Observed));
        assert_eq!(resumed.resolve(edit.id, Abandoned), Err(Conflict));
        assert_eq!(resumed.decide(edit.id, Allow), Ok(Unknown));
        assert_eq!(resumed.history(), [Unknown]);
        let test = resumed.verify().unwrap();
        assert_ne!(test.id, edit.id);
        assert_eq!(resumed.decide(test.id, Allow), Ok(Passed));
    }

    #[test]
    fn abandoning_never_invents_success() {
        let mut work = Session::new("return a - b");
        let test = work.verify().unwrap();
        work.lose_next_receipt();
        work.decide(test.id, Allow).unwrap();
        work.resolve(test.id, Abandoned).unwrap();
        assert_eq!(work.history(), [Unknown]);
        assert_eq!(work.unresolved(), None);
        assert!(work.repair("修复加法").is_ok());
    }
}
