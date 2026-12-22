# Hosting H1 Process Lifetime Host

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/process-lifetime-host-h1.md)

## Purpose And Delivery Boundary

H1 implements `HOST-CMP-PROCESS` as a private and fake-backed process-lifetime
owner. It proves ownership and concurrency independently of operating-system
creation details. The implementation is `_process_host.py`; its required
platform seam is `_process_backend.py`. Neither is exported from
`loushang.hosting`, so H1 adds no unproven backend SPI or construction promise
to the H0 public surface.

H1 does not migrate the Current Harness process owner, add a Harness adapter,
or select a real platform backend. It does not implement H3 inherited
endpoints or H4 child sessions. PID values, native handles, spawners,
reservation objects, and backend registration remain absent from the public
contract.

## Ownership Transaction

One start has exactly one task-owned reservation and follows:

```text
capacity -> preparation -> verify -> spawn/attach -> publication
```

Capacity covers both pending reservations and published leases. It is reserved
before invoking caller preparation. The returned preparation lease becomes
Hosting-owned, supplies the exact request, is verified at the final safe point,
and is closed exactly once after the process has settled or start rolls back.

The private spawn contract must synchronously attach a newly created process to
the reservation before another cancellation point. A successful start publishes
one opaque process lease only after the host remains open and the child has not
already exited. Failure, early exit, host-close fencing, or cancellation
publishes nothing and executes the owned rollback before propagating.

## Process Lease State And Convergence

Natural exit has one backend wait owner. It stores one immutable raw
`ProcessExit`, wakes all `wait` and termination observers from that same result,
drains the bounded stderr tail when requested, closes backend-owned process
handles, closes the preparation lease, and only then returns host capacity.

Explicit close and terminate share one task per in-flight operation. Concurrent
callers observe that task; a cancelled caller is delayed by shielding until the
owner task settles. A failed owner task is not cached as if cleanup had
succeeded: the exact lease remains registered and a later close starts one new
retry transaction for only the unsettled owners. Cleanup follows:

```text
terminate -> bounded grace -> kill -> reap -> close handles
```

Tree termination is requested before stdin close so a blocked writer cannot
fence the control path; stdin close still precedes the bounded grace wait.
Failure in stdin close, terminate, kill,
reap, stderr drain, handle close, or preparation close is recorded in a typed
private aggregate and does not skip a later reachable step. A failure
observation contains only the stable public category, never an exception
message or backend payload. Tree ownership has a separate settled latch and
cannot be inferred from finalizer completion or successful handle closure.
Process-handle and preparation cleanup are marked settled only after success;
joined preparation is not released before tree settlement. The host does not
close its backend or enter the closed state while a published lease or rollback
reservation still owns such debt.

## Fixed Bounds

The immutable host limits bound:

- pending plus live processes;
- each stdout/stderr read and stdin write;
- the retained stderr suffix;
- the graceful termination wait; and
- post-exit stderr drain time.

The clock/timeout operation is a private seam, allowing deterministic timeout
tests without a real process or wall-clock delay. Backend process-tree and
post-kill reap guarantees are platform obligations that H2 must prove; H1 does
not disguise an unproven real implementation behind the fake.

## Observations

Observations use the H0 closed schema with component `process`, deterministic
opaque owner IDs, the selected bounded backend ID, lifecycle transition, and
an optional stable failure category. Sink exceptions are isolated from the
state machine. H1 records no argv, cwd, environment, byte content, PID, handle,
security claim, Worker health, or Product meaning.
