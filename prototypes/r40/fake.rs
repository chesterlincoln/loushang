//! DESIGN ONLY. Fixed scripts stand for private observations. Never execute an argv.
use super::{
    receipt::{Decision, Observation},
    *,
};

mod evidence;

fn run(
    cmd: &Command,
    inputs: &BTreeMap<String, String>,
    cancel: &Cancellation,
    debt: &Cancellation,
    owner: Option<&WorkspaceRoots>,
) -> Option<Observation> {
    let input = inputs.get("task")?;
    let args = cmd.argv.iter().map(String::as_str).collect::<Vec<_>>();
    let name = args.first()?.strip_prefix("/usr/bin/")?;
    let mut observed = initial();
    match args.as_slice() {
        ["/usr/bin/sh", "-c", "exit 126"] => observed.program = exit(126),
        ["/usr/bin/sh", "-c", "exit 127"] => observed.program = exit(127),
        ["/usr/bin/sh", "-c", "exit 143"] => observed.program = exit(143),
        ["/usr/bin/sh", "-c", "kill -TERM $$"] => observed.program = signal(),
        [_] if name == "fixture-wait" && input == "complete" => observed.program = exit(0),
        [_] if name.starts_with("d3-") => {
            evidence::play(&name[3..], &mut observed, cancel, debt, owner)?
        }
        [_] => fixture(name, &mut observed, cancel, debt, owner)?,
        _ => return None,
    }
    Some(observed)
}

fn exit(code: u8) -> Program {
    Program::Started(Some(Termination::Exit(code)))
}
fn signal() -> Program {
    Program::Started(Some(Termination::Signal(15)))
}

fn fixture(
    name: &str,
    o: &mut Observation,
    cancel: &Cancellation,
    debt: &Cancellation,
    owner: Option<&WorkspaceRoots>,
) -> Option<()> {
    use CheckStop::*;
    use LaunchFailure::*;
    match name {
        // Fault injection: inconsistent terminal decision without a launch.
        "fixture-contradiction" => (),
        "true" | "fixture-completed" => o.program = exit(0),
        "false" => o.program = exit(1),
        "ls-review-absent-command" | "fixture-no-interpreter" => {
            o.program = Program::Rejected(NotFound)
        }
        "fixture-no-x" => o.program = Program::Rejected(PermissionDenied),
        "fixture-format" => o.program = Program::Rejected(InvalidFormat),
        "fixture-mount" => o.decision = Decision::Setup(Setup::Isolation),
        "fixture-copy" => o.decision = Decision::Setup(Setup::Snapshot),
        "fixture-pre-cancel" => o.decision = Decision::Stopped(Cancelled),
        "fixture-pre-timeout" => o.decision = Decision::Stopped(Timeout),
        "fixture-timeout" => {
            o.program = exit(0);
            o.decision = Decision::Stopped(Timeout);
        }
        "fixture-ready-zero" | "fixture-ready-one" | "fixture-ready-127" => {
            o.program = Program::Unconfirmed;
            o.stderr.0 = "verification-ready\n".into();
        }
        "fixture-lost-exit" => o.program = Program::Started(None),
        "fixture-drain-error" => {
            o.program = exit(0);
            o.stderr_drained = false;
        }
        "fixture-output" => {
            o.program = exit(1);
            o.stdout = ("x".repeat(65536), true);
            o.stderr.0 = "verification-ready\n".into();
        }
        "fixture-wait" => {
            await_stop(cancel)?;
            o.program = signal();
            o.decision = Decision::Stopped(Cancelled);
        }
        "fixture-late" | "fixture-late-cancel" => {
            if name.ends_with("-cancel") {
                o.decision = Decision::Stopped(Cancelled);
            }
            o.program = exit(0);
            report_debt(debt, owner);
            // Barrier in the scripted backend only: a late control after debt.
            await_stop(cancel)?;
        }
        "fixture-exit-tie"
        | "fixture-rejected-then-stop"
        | "fixture-stop-tie"
        | "fixture-timeout-then-cancel" => evidence::play(name, o, cancel, debt, owner)?,
        _ => stopped(name, o)?,
    }
    Some(())
}

// Neither reaching a time threshold nor finishing a sleep counts as a stop.
fn await_stop(cancel: &Cancellation) -> Option<()> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .ok()?;
    rt.block_on(async {
        tokio::time::timeout(Duration::from_secs(5), cancel.cancelled())
            .await
            .ok()
    })
}

fn stopped(name: &str, o: &mut Observation) -> Option<()> {
    let rest = name.strip_prefix("fixture-")?;
    let (tag, fault) = rest.split_once('-')?;
    o.decision = Decision::Stopped(match tag {
        "cancel" => CheckStop::Cancelled,
        "timeout" => CheckStop::Timeout,
        _ => return None,
    });
    o.program = match fault {
        "unconfirmed" => Program::Unconfirmed,
        "exit-lost" => Program::Started(None),
        "stderr-error" => {
            o.stderr_drained = false;
            exit(0)
        }
        "stdout-error" | "truncated" => {
            o.stdout = ("x".repeat(65536), true);
            o.stdout_drained = fault == "truncated";
            exit(0)
        }
        _ => return None,
    };
    Some(())
}

// A scripted ownership transfer. No directory is created or removed here.
pub(super) struct Remnant {
    pinned: bool,
    retried: std::sync::atomic::AtomicBool,
}

impl Remnant {
    pub(super) fn remove(&self) -> bool {
        self.pinned
            && self
                .retried
                .swap(true, std::sync::atomic::Ordering::Relaxed)
    }
}

type Publication = Option<Result<CheckReceipt, Error>>;

// The old and detailed readers share the same revocation policy, even if neither polls.
pub(super) fn uncertain(result: &Publication) -> bool {
    match result {
        Some(Ok(receipt)) => matches!(receipt.status(), Err(Error::Unknown)),
        _ => true,
    }
}

pub(super) fn observe(
    plan: Plan,
    command: Command,
    inputs: BTreeMap<String, String>,
    cancel: &Cancellation,
    debt: &Cancellation,
    owner: Option<&WorkspaceRoots>,
) -> Publication {
    let case = command.argv.first()?.strip_prefix("/usr/bin/")?;
    let observed = if let Some(binding) = owner {
        if let Some(observed) = gate(binding, cancel, case) {
            observed
        } else if matches!(case, "defer-pinned" | "defer-unpinned") {
            binding.defer(Remnant {
                pinned: case == "defer-pinned",
                retried: false.into(),
            });
            return Some(Err(Error::Unknown));
        } else {
            run(&command, &inputs, cancel, debt, owner)?
        }
    } else {
        run(&command, &inputs, cancel, debt, owner)?
    };
    let cleanup = if debt.is_cancelled() {
        Cleanup::Late
    } else {
        Cleanup::OnTime
    };
    Some(Ok(CheckReceipt::new(plan, command, observed, cleanup)))
}

fn report_debt(debt: &Cancellation, owner: Option<&WorkspaceRoots>) {
    debt.cancel();
    if let Some(binding) = owner {
        binding.lost();
    }
}

fn gate(binding: &WorkspaceRoots, cancel: &Cancellation, case: &str) -> Option<Observation> {
    match case {
        "gate-revoke" => binding.revoke(),
        "gate-cancel" | "gate-fault-cancel" | "gate-fault-both" => cancel.cancel(),
        _ => (),
    }
    let expired = matches!(
        case,
        "gate-expire" | "gate-fault-expire" | "gate-fault-both"
    );
    // A failing root check can itself issue cancellation. Preserve what was
    // already known before it, and sample again at the locked permit boundary.
    let mut cancelled = cancel.is_cancelled();
    let permit = binding.admit(None, || {
        cancelled = cancel.is_cancelled();
        if case.starts_with("gate-fault") {
            return Err(Error::Io);
        }
        Ok(evidence::before_release(cancelled, expired, false))
    });
    let decision = match permit {
        Ok(observed) => observed,
        Err(Error::Conflict) => evidence::before_release(true, expired, false),
        Err(_) => evidence::before_release(cancelled, expired, true),
    };
    if case == "gate-fault-then-cancel" {
        cancel.cancel();
    }
    decision
}

fn initial() -> Observation {
    Observation {
        program: Program::NotAttempted,
        fault: false,
        decision: Decision::Program,
        stdout_drained: true,
        stderr_drained: true,
        stdout: Default::default(),
        stderr: Default::default(),
    }
}
