use continuation::*;

fn main() -> Result<(), Error> {
    let scope = Scope {
        product: 1,
        workspace: 1,
        session: 1,
        branch: 1,
    };
    let input = Input {
        scope,
        actor: 7,
        id: 1,
        parent: 0,
        goal: 2,
        work_id: WorkId(18),
        binding: 4,
        content: "增加用量汇总",
    };
    let mut session = Session::open(scope);
    let first = session.attach(7)?;
    assert!(session.submit(first, input)?);
    let edit = Proposal {
        scope,
        input: 1,
        call: 9,
        fingerprint: 3,
        expires: 100,
    };
    session.propose(first, edit)?;
    session.decide(first, edit, true, 3, 42)?;
    session.recover();
    let current = session.attach(7)?;
    assert!(!session.submit(current, input)?);
    assert_eq!(session.phase(), Phase::Unknown(edit));
    println!("已找到原输入，操作 9 的结果待核实");
    // The original executor has now verified the outcome in its own journal.
    session.settle(edit, Some(Outcome::Completed))?;
    let work = Work {
        product: 1,
        workspace: 1,
        goal: 2,
        work_id: WorkId(18),
        method: 1,
    };
    let mut record = Record::new(work);
    let mut sources = Sources::new();
    let write = Source(scope, 3);
    let check = Source(
        Scope {
            session: 2,
            ..scope
        },
        1,
    );
    let artifact = 42;
    sources.insert(
        write,
        Fact {
            work,
            actor: 7,
            artifact,
            action: Action::Changed,
        },
    );
    record.accept(write, &sources)?;
    assert_eq!(record.assess(&sources, Some(artifact)), Status::Changed);
    sources.insert(
        check,
        Fact {
            work,
            actor: 8,
            artifact,
            action: Action::Checked(write, true),
        },
    );
    record.accept(check, &sources)?;
    assert_eq!(record.assess(&sources, Some(artifact)), Status::Verified);
    println!("已由另一会话独立核验版本 {artifact}");
    assert_eq!(record.assess(&sources, Some(43)), Status::Stale);
    println!("版本 43 需要重新核验");
    Ok(())
}
