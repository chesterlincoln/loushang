use super::*;
use attempts::*;
use lifecycle::*;
use std::{cell::RefCell, collections::BTreeMap, time::Instant};

#[derive(Default)]
struct SourceBook(RefCell<BTreeMap<u64, Proof>>);
impl Reader for SourceBook {
    fn read(&self, s: &Source) -> Result<Proof, Issue> {
        self.0
            .borrow()
            .get(&s.position)
            .filter(|p| &p.source == s)
            .cloned()
            .ok_or(Issue::Missing)
    }
    fn current(&self, _: &WorkId) -> Result<Artifact, Issue> {
        Err(Issue::Missing)
    }
}
impl Supervisor for SourceBook {
    fn certify(&self, h: &Receipt, c: &Command) -> Result<Certificate, Issue> {
        Ok(Certificate {
            head: h.clone(),
            command: c.clone(),
            id: "proof".into(),
            decision: if c.action == Action::Close {
                Decision::CancelSettled
            } else {
                Decision::Ready
            },
        })
    }
}

// 全量实测启用 HW05_MAX_EVENTS=1。每笔同步两个文件，部分本地系统需数分钟。
#[test]
fn full_sequence_of_control_reports_and_links() {
    let large = std::env::var("HW05_MAX_EVENTS").as_deref() == Ok("1");
    let (pauses, attempts, links) = if large {
        (64, 128, 16384u64)
    } else {
        (2, 3, 6)
    };
    let d = Storage::new();
    let (mut b, k) = original();
    let mut j = d.reserve(&mut b, &k).unwrap();
    let src = Evidence::new(SourceBook::default());
    let now = Instant::now();
    let mut h = accept(&mut b, &k);
    let first = store(&mut j, &b, &h);
    let persist = |writer: &mut Journal, b: &Ledger, h: &Receipt| {
        let Ack::Stored(mark) = writer.append(b, h).unwrap() else {
            panic!()
        };
        assert_eq!(mark.sequence, h.sequence());
    };
    let control = |b: &mut Ledger, j: &mut Journal, h: &Receipt, a: Action| {
        let cmd = Command {
            operation: format!("cmd-{}", h.sequence()),
            actor: "manager".into(),
            action: a,
        };
        let Change::Applied(n) = b.control(h, cmd, &src).unwrap() else {
            panic!()
        };
        persist(j, b, &n);
        n
    };
    h = control(&mut b, &mut j, &h, Action::Start);
    for _ in 0..pauses {
        h = control(&mut b, &mut j, &h, Action::Pause);
        h = control(&mut b, &mut j, &h, Action::Resume);
    }
    for n in 1..=links - attempts {
        h = add(&mut b, &h, n);
        persist(&mut j, &b, &h);
    }
    for i in 1..=attempts {
        let effect = format!("e-{i}");
        let a = b
            .attempt(
                &h,
                Attempt {
                    operation: format!("attempt-{i}"),
                    step: "count".into(),
                    actor: "worker".into(),
                    effect: effect.clone(),
                    subject: None,
                },
                &src,
            )
            .unwrap();
        persist(&mut j, &b, &a);
        h = control(&mut b, &mut j, &a, Action::Dispatch(a.clone()));
        let result = if i == attempts {
            h = control(&mut b, &mut j, &h, Action::Cancel);
            Finding::Stopped {
                cancel: h.clone(),
                dispatched: true,
            }
        } else {
            Finding::Failed(Failure::Input)
        };
        let n = links - attempts + i;
        src.reader().0.borrow_mut().insert(
            n,
            Proof {
                source: Source {
                    work: k.work.clone(),
                    origin: origin(),
                    position: n,
                    version: "v1".into(),
                },
                attempt: a.clone(),
                actor: "worker".into(),
                effect,
                subject: None,
                finding: result,
            },
        );
        let link = add(&mut b, &h, n);
        persist(&mut j, &b, &link);
        h = b
            .report(
                &link,
                Report {
                    operation: format!("report-{i}"),
                    attempt: a,
                    link: link.clone(),
                },
                &src,
            )
            .unwrap();
        persist(&mut j, &b, &h);
    }
    h = control(&mut b, &mut j, &h, Action::Close);
    let written = now.elapsed();
    drop(j);
    let [bytes, control] = d.bytes();
    let frame = b.capture(&h).unwrap();
    assert_eq!(bytes, frame.bytes);
    let now = Instant::now();
    let cold = d.open(&k, Some(&first)).unwrap();
    let elapsed = now.elapsed();
    assert_eq!(cold.mark(), &frame.mark);
    let count = cold.history().len();
    assert_eq!(count as u64, 7 + links + 2 * pauses + 3 * attempts);
    if large {
        assert_eq!(count, 16903)
    }
    assert_eq!(
        cold.view().unwrap().lifecycle().phase,
        Phase::Terminal(Outcome::Cancelled)
    );
    println!(
        "events={count} writes={} data_bytes={} control_bytes={} appends_ms={} cold_us={}",
        count - 3,
        bytes.len(),
        control.len(),
        written.as_millis(),
        elapsed.as_micros()
    );
}
