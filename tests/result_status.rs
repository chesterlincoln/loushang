#[path = "../examples/result_status/desk.rs"]
mod support;
use loushang::harnesswork::{attempts::*, lifecycle::*, *};
use loushang::result_status::*;
use support::*;

#[test]
fn replacement_with_closed_success() -> Result<(), Error> {
    let desk = Desk::complete()?;
    let p = desk.src.reader();
    let before = read(&desk.ledger, &desk.head, &desk.src)?;
    assert_eq!(before.delivery, Delivery::Confirmed);
    *p.current.borrow_mut() = Ok(Artifact {
        version: "other".into(),
        ..artifact()
    });
    let history = View::replay(&desk.head, desk.ledger.history(desk.head.work())?)?;
    assert_eq!(
        history.lifecycle().phase,
        Phase::Terminal(Outcome::Completed)
    );
    assert_eq!(
        desk.ledger.inspect(&desk.head, &desk.src),
        Err(Error::Outdated)
    );
    let after = read(&desk.ledger, &desk.head, &desk.src)?;
    assert_eq!(after.delivery, Delivery::Withheld);
    assert_eq!(after.inspection, Inspection::Outdated);
    assert_eq!(after.state, before.state);
    assert_eq!(after.execution, before.execution);
    assert_eq!(p.queries.get(), 1);
    Ok(())
}

#[test]
fn closed_needs_independent_exact_confirmation() -> Result<(), Error> {
    let desk = Desk::complete()?;
    let other = Desk::complete()?;
    let p = desk.src.reader();
    let proof = p.receipt.borrow().clone().unwrap().unwrap();
    let foreign = other
        .src
        .reader()
        .receipt
        .borrow()
        .clone()
        .unwrap()
        .unwrap();
    assert_eq!(proof.close.work(), foreign.close.work());
    assert_eq!(proof.close.sequence(), foreign.close.sequence());
    let observe = || read(&desk.ledger, &desk.head, &desk.src);
    for (input, expected) in [
        (Ok(None), Delivery::Absent),
        (Err(Issue::Busy), Delivery::Unclear(Issue::Busy)),
        (
            Ok(Some(Confirmation {
                close: foreign.close,
                ..proof.clone()
            })),
            Delivery::Mismatch,
        ),
        (
            Ok(Some(Confirmation {
                check: foreign.check,
                ..proof.clone()
            })),
            Delivery::Mismatch,
        ),
        (
            Ok(Some(Confirmation {
                artifact: Artifact {
                    version: "old".into(),
                    ..artifact()
                },
                ..proof.clone()
            })),
            Delivery::Mismatch,
        ),
        (Ok(Some(proof)), Delivery::Confirmed),
    ] {
        *p.receipt.borrow_mut() = input;
        let report = observe()?;
        assert_eq!(report.inspection, Inspection::Current);
        assert_eq!(report.delivery, expected);
        assert_eq!(report.head, desk.head);
    }
    assert_eq!(p.queries.get(), 6);
    assert_eq!(observe()?.delivery, Delivery::Confirmed);
    assert_eq!(
        desk.ledger.history(desk.head.work())?.len() as u64,
        desk.head.sequence() + 1
    );
    Ok(())
}
#[test]
fn origin_errors_recover_without_replaying_execution() -> Result<(), Error> {
    let desk = Desk::complete()?;
    let p = desk.src.reader();
    let saved = desk.ledger.history(desk.head.work())?.to_vec();
    let observe = || read(&desk.ledger, &desk.head, &desk.src);
    for issue in ISSUES {
        *p.current.borrow_mut() = Err(issue);
        let snapshot = observe()?;
        assert_eq!(
            snapshot.inspection,
            Inspection::Unknown(Error::Evidence(issue))
        );
        assert_eq!(snapshot.delivery, Delivery::Withheld);
        assert_eq!(snapshot.state.phase, Phase::Terminal(Outcome::Completed));
    }
    *p.current.borrow_mut() = Ok(artifact());
    let mut first = p.proofs.borrow_mut().remove(0);
    assert_eq!(
        observe()?.inspection,
        Inspection::Unknown(Error::Evidence(Issue::Missing))
    );
    let prior = first.actor.clone();
    first.actor = "other".into();
    p.proofs.borrow_mut().insert(0, first);
    assert_eq!(observe()?.inspection, Inspection::Unknown(Error::Mismatch));
    assert_eq!(p.queries.get(), 0);
    p.proofs.borrow_mut()[0].actor = prior;
    assert_eq!(observe()?.delivery, Delivery::Confirmed);
    assert_eq!(desk.ledger.history(desk.head.work())?, saved);
    Ok(())
}
#[test]
fn cut_and_reader_must_belong_to_original() -> Result<(), Error> {
    let mut desk = Desk::open()?;
    let old = desk.head.clone();
    desk.produce()?;
    let empty = Ledger::new(desk.head.work().scope.clone())?;
    assert_eq!(read(&empty, &desk.head, &desk.src), Err(Error::UnknownWork));
    let mut other = Desk::open()?;
    other.produce()?;
    for (head, src, expected) in [
        (&old, &desk.src, Error::History),
        (&other.head, &desk.src, Error::History),
        (&desk.head, &other.src, Error::Foreign),
    ] {
        assert_eq!(read(&desk.ledger, head, src), Err(expected));
    }
    Ok(())
}
fn initial_production() -> Result<Desk, Error> {
    let mut d = Desk::open()?;
    let started = read(&d.ledger, &d.head, &d.src)?;
    assert_eq!(started.execution, Progress::Idle);
    assert_eq!(started.inspection, Inspection::NoLatestReport);
    d.produce()?;
    let made = read(&d.ledger, &d.head, &d.src)?;
    assert_eq!(made.delivery, Delivery::Withheld);
    assert_eq!(made.inspection, Inspection::Current);
    Ok(d)
}

#[test]
fn pending_and_late_pass_after_cancel() -> Result<(), Error> {
    let mut d = initial_production()?;
    let observe = |d: &Desk| read(&d.ledger, &d.head, &d.src);
    let intent = d.begin(Some(d.head.clone()))?;
    d.control(Action::Cancel)?;
    let pending = observe(&d)?;
    assert_eq!(pending.execution, Progress::Pending(intent.clone()));
    assert_eq!(pending.state.dispatched, Some(intent.clone()));
    assert_eq!(pending.state.phase, Phase::Cancelling(d.head.clone()));
    assert_eq!(pending.inspection, Inspection::NoLatestReport);
    d.finish(
        intent,
        Finding::Checked {
            artifact: artifact(),
            verdict: Verdict::Passed,
        },
    )?;
    let late = observe(&d)?;
    assert!(matches!(
        late.execution,
        Progress::Observed(
            _,
            Finding::Checked {
                verdict: Verdict::Passed,
                ..
            }
        )
    ));
    assert_eq!(late.delivery, Delivery::Withheld);
    d.control(Action::Close)?;
    let close = observe(&d)?;
    assert_eq!(close.state.phase, Phase::Terminal(Outcome::Cancelled));
    assert_eq!(close.execution, late.execution);
    assert_eq!(close.inspection, Inspection::Current);
    assert_eq!(close.delivery, Delivery::Withheld);
    assert_eq!(d.src.reader().queries.get(), 0);
    Ok(())
}

#[test]
fn failed_execution_is_not_a_rejected_artifact() -> Result<(), Error> {
    for (finding, status) in [
        (Finding::Failed(Failure::Execution), Inspection::ReportsOnly),
        (Finding::Failed(Failure::Input), Inspection::ReportsOnly),
        (
            Finding::Checked {
                artifact: artifact(),
                verdict: Verdict::Rejected,
            },
            Inspection::Current,
        ),
    ] {
        let mut d = Desk::open()?;
        d.produce()?;
        let intent = d.begin(Some(d.head.clone()))?;
        d.finish(intent, finding.clone())?;
        let expected = Progress::Observed(d.head.clone(), finding);
        d.control(Action::Close)?;
        let report = read(&d.ledger, &d.head, &d.src)?;
        assert_eq!(report.state.phase, Phase::Terminal(Outcome::Failed));
        assert_eq!(report.execution, expected);
        assert_eq!(report.inspection, status);
        assert_eq!(report.delivery, Delivery::Withheld);
        assert_eq!(d.src.reader().queries.get(), 0);
    }
    Ok(())
}

#[test]
fn visible_session_is_independent_of_the_selected_work() -> Result<(), Error> {
    use loushang::{apphost as app, harness::work};
    let mut d = Desk::open()?;
    d.produce()?;
    let intent = d.begin(Some(d.head.clone()))?;
    d.finish(
        intent,
        Finding::Checked {
            artifact: artifact(),
            verdict: Verdict::Passed,
        },
    )?;
    let expected = read(&d.ledger, &d.head, &d.src)?;
    assert_eq!(expected.state.phase, Phase::Running);
    assert_eq!(expected.inspection, Inspection::Current);
    assert_eq!(expected.delivery, Delivery::Withheld);
    assert_eq!(d.src.reader().queries.get(), 0);
    let mut view = app::View {
        cursor: 1,
        phase: app::Phase::Idle,
        status: "通过".into(),
        lines: vec![app::Line {
            sequence: 1,
            kind: "assistant".into(),
            text: "verified".into(),
        }],
        draft: String::new(),
        owner: false,
        note_recorded: false,
        preview: None,
        work: work::Work {
            stage: work::Stage::Verified,
            ..Default::default()
        },
    };
    for phase in [
        app::Phase::Idle,
        app::Phase::Running,
        app::Phase::Pending(2),
        app::Phase::Stopping,
        app::Phase::Unresolved,
        app::Phase::Fault,
        app::Phase::Closed,
    ] {
        view.phase = phase.clone();
        let (session, work) = (activity(&view), read(&d.ledger, &d.head, &d.src)?);
        assert_eq!(session.phase, phase);
        assert_eq!(session.cursor, 1);
        assert_eq!(work, expected);
        view.lines.clear();
        view.work = work::Work::default();
        view.status = "failed".into();
    }
    assert_eq!(d.src.reader().queries.get(), 0);
    Ok(())
}
#[test]
fn reports_come_from_the_configured_sessions() -> Result<(), Error> {
    let desk = Desk::complete()?;
    let history = desk.ledger.history(desk.head.work())?;
    let trace: Vec<_> = history
        .iter()
        .filter_map(|e| {
            if let Event::Linked(link) = e.event() {
                assert_eq!(&link.source.work, desk.head.work());
                Some((
                    link.step.as_str(),
                    link.source.origin.session.as_str(),
                    link.source.position,
                ))
            } else {
                None
            }
        })
        .collect();
    let review = match std::env::var("ORIGINS").as_deref() {
        Ok("solo") | Err(std::env::VarError::NotPresent) => ("reviewer", "writing", 2),
        Ok("split") => ("reviewer", "reading", 1),
        _ => return Err(Error::Invalid),
    };
    assert_eq!(trace, [("author", "writing", 1), review]);
    let snapshot = read(&desk.ledger, &desk.head, &desk.src)?;
    assert_eq!(snapshot.delivery, Delivery::Confirmed);
    drop(desk);
    assert_eq!(snapshot.state.phase, Phase::Terminal(Outcome::Completed));
    Ok(())
}

const ISSUES: [Issue; 7] = [
    Issue::Missing,
    Issue::Busy,
    Issue::Denied,
    Issue::Corrupt,
    Issue::Unconfirmed,
    Issue::TimedOut,
    Issue::Unsupported,
];

#[test]
fn unresolved_confirmation_cannot_reuse_a_prior_success() -> Result<(), Error> {
    let d = Desk::complete()?;
    let p = d.src.reader();
    let refresh = || read(&d.ledger, &d.head, &d.src);
    let before = refresh()?;
    assert_eq!(before.delivery, Delivery::Confirmed);
    let original = p.receipt.borrow().clone();
    for issue in ISSUES {
        *p.receipt.borrow_mut() = Err(issue);
        let snapshot = refresh()?;
        assert_eq!(snapshot.inspection, Inspection::Current);
        assert_eq!(snapshot.delivery, Delivery::Unclear(issue));
        assert_eq!(snapshot.execution, before.execution);
    }
    *p.receipt.borrow_mut() = original;
    assert_eq!(refresh()?, before);
    assert_eq!(p.queries.get(), ISSUES.len() + 2);
    Ok(())
}

#[test]
fn control_and_reader_binding_start_together() -> Result<(), Error> {
    let mut d = Desk::accepted()?;
    let other = Desk::open()?;
    let read_other = |d: &Desk| read(&d.ledger, &d.head, &other.src);
    // 启用前还没有绑定，零尝试也没有任何报告可核。
    let first = read_other(&d)?;
    assert_eq!(first.state.phase, Phase::Unmanaged);
    assert_eq!(first.inspection, Inspection::NoLatestReport);
    assert_eq!(first.delivery, Delivery::Withheld);
    d.control(Action::Start)?;
    assert_eq!(read_other(&d), Err(Error::Foreign));
    d.produce()?;
    d.control(Action::Pause)?;
    let paused = read(&d.ledger, &d.head, &d.src)?;
    assert_eq!(paused.state.phase, Phase::Paused);
    assert_eq!(paused.inspection, Inspection::Current);
    assert_eq!(paused.delivery, Delivery::Withheld);
    for src in [&other.src, &d.src] {
        assert_eq!(src.reader().queries.get(), 0);
    }
    Ok(())
}

#[test]
fn stopped_attempt_keeps_its_actual_cancellation() -> Result<(), Error> {
    let mut d = Desk::open()?;
    let intent = d.begin(None)?;
    d.control(Action::Cancel)?;
    let stopped = Finding::Stopped {
        cancel: d.head.clone(),
        dispatched: true,
    };
    d.finish(intent, stopped.clone())?;
    let report = d.head.clone();
    d.control(Action::Close)?;
    let snapshot = read(&d.ledger, &d.head, &d.src)?;
    assert_eq!(snapshot.execution, Progress::Observed(report, stopped));
    assert_eq!(snapshot.state.phase, Phase::Terminal(Outcome::Cancelled));
    assert_eq!(snapshot.inspection, Inspection::ReportsOnly);
    assert_eq!(snapshot.delivery, Delivery::Withheld);
    assert_eq!(d.src.reader().queries.get(), 0);
    assert_eq!(d.src.reader().versions.get(), 0);
    Ok(())
}

fn fill_history(d: &mut Desk) -> Result<(), Error> {
    for _ in 0..64 {
        d.control(Action::Pause)?;
        d.control(Action::Resume)?;
    }
    for _ in 0..128 {
        d.produce()?;
    }
    // 填满普通交接位置，不再申请尝试或派发。
    let first = d.src.reader().proofs.borrow()[0].source.clone();
    for i in 129..=16384 {
        d.head = d.ledger.link(
            &d.head,
            Link {
                operation: format!("other-{i}"),
                step: "author".into(),
                source: Source {
                    position: i,
                    version: format!("note-{i}"),
                    ..first.clone()
                },
            },
        )?;
    }
    Ok(())
}

#[test]
fn full_history_checks_all_reports_and_the_version_once() -> Result<(), Error> {
    let mut d = Desk::open()?;
    fill_history(&mut d)?;
    d.control(Action::Cancel)?;
    d.control(Action::Close)?;
    let p = d.src.reader();
    p.reads.set(0);
    p.versions.set(0);
    assert_eq!(d.ledger.history(d.head.work())?.len(), 16903);
    let result = read(&d.ledger, &d.head, &d.src)?;
    assert_eq!(result.state.phase, Phase::Terminal(Outcome::Cancelled));
    assert_eq!(result.inspection, Inspection::Current);
    assert_eq!(result.delivery, Delivery::Withheld);
    assert_eq!(p.reads.get(), 128);
    assert_eq!(p.versions.get(), 1);
    assert_eq!(p.queries.get(), 0);
    Ok(())
}
