# Loushang Hosting H5 Default-Dark Harness Worker Adapter

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/harness-worker-adapter-h5.md)

## Purpose And Boundary

H5 lets the Harness Worker supervisor consume an atomic
`ChildSessionHostingPort` without moving Worker meaning into Hosting. It is an
additive migration seam, not PLC9C5 Product activation. The following table records
the original H5 delivery, rather than an absence claim about all later callers.
H5 has three slices:

| Slice | Delivery | Excluded change |
| --- | --- | --- |
| H5a | aggregate `ManagedWorkerSessionLaunchPort`, Current compatibility aggregate, Hosting request/session adapter, and Supervisor `start_session` entrypoint | no production composition, Sandbox authority move, or old entrypoint removal |
| H5b | executable Current-owner versus Hosting-owner compatibility matrix | no claim that missing sealed-descriptor transfer is solved |
| H5c | explicit typed owner selection, pathless diagnostics, no-fallback routing, and sticky future-attempt rollback | no environment-variable activation, mid-start fallback, or default change |

The existing `WorkerSupervisor.start(launch_port, transport, ...)` remains the
Current entrypoint and default behavior. It adapts its separately supplied
process and transport into the aggregate interface internally. At the original
H5 delivery there was no production Product composition: Product, Sandbox, host
RPC and capability-publication callers were outside that slice.

## Current Bounded Adoption: Explicit Operator Query

The earlier explicit Product query already used the Hosting adapter before
[A63](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/worker-product-runtime-convergence.md#26-a63完整单次查询接通原session)
moved its complete lifetime into the existing Session owner. The one accepted
non-Worker Harness consumer is
`loushang.harness.session._worker_operator_query::SelectedWorkerOperatorQuery.query`,
using `HostingManagedWorkerSessionAdapter`. Coding's explicit native CLI query
supplies a selected Product receipt, admitted source, native preparation and
start gate. Session retains the original Supervisor, C5 and Graph coordination
and reverse cleanup; Worker and Hosting remain the mechanism owners.

This path does not instantiate `WorkerHostingActivationV1` or
`WorkerSessionOwnerRouter`. Ordinary startup and the generic H5c default remain
Current. The operator uses its separately reviewed native preparation path;
it does not make H5's general sealed-descriptor transfer representable, replace
required Sandbox evidence, or demonstrate H5c rollout/rollback. A failed operator
attempt follows its original selected-owner cleanup and error handling; it never
switches to another launch owner.

Architecture inspection therefore permits only that existing module's adapter
reference. Other non-Worker consumers, including Activation/Router references in
that same module, remain forbidden. Hosting still cannot import Harness.

## H5a Aggregate Worker Session

`ManagedWorkerSessionLaunchPort.start` returns one
`ManagedWorkerSession` containing all three views needed above the mechanism
boundary:

- immutable `WorkerLaunchEvidenceV1` for the exact admitted attempt;
- `ManagedWorkerProcessControl` for wait, termination, and bounded diagnostics;
- `WorkerFramedTransport` for the existing Worker protocol owner; and
- aggregate `terminate` and `close` operations.

The Current compatibility aggregate retains its existing ownership order. A
launch failure closes its caller-supplied transport before returning. A
terminal Supervisor failure closes the transport, then terminates the Current
process with the existing close fallback. The narrow
`bind_current_worker_session_port` function combines only the launch and
transport capabilities already held by trusted composition; it mints no spawn
or endpoint authority and is single-use.

The Hosting adapter maps only an already-bound `ManagedWorkerLaunchRequestV1`:

| Worker fact | Hosting material |
| --- | --- |
| exact runtime executable | one-element absolute `argv` |
| exact package revision root | absolute `cwd` |
| Worker environment | complete empty environment |
| Worker protocol channel | inherited endpoint with `stdin=CLOSED`, `stdout=DISCARD` |
| diagnostics | explicit `stderr=PIPE` |

The injected `LaunchPreparationPort` remains the caller's capability. The
adapter checks admitted Worker runtime evidence before the transaction and
again at Hosting's final `verify_current` fence. It neither creates approval,
containment, or sealed-executable evidence nor infers a native descriptor from
`argv`. On success the endpoint byte adapter delegates close to the complete
`ChildSessionLease`; it never closes the endpoint ahead of the process.

The Supervisor validates returned aggregate evidence before entering
handshake. Framing, protocol direction, handshake identity, heartbeat,
correlation, journal transitions, restart budget, fencing, and domain
publication remain Harness responsibilities.

## H5b Current Versus Hosting Compatibility Matrix

| Concern | Current owner | H5 Hosting owner | H5 conclusion |
| --- | --- | --- | --- |
| admitted Worker identity and evidence | `ManagedWorkerLaunchPort` | Harness adapter around the session port | equivalent and rechecked |
| mandatory Approval | Process authorization gateway | must be supplied by the injected preparation capability | retained boundary; H5 supplies no generic Product binder |
| required Sandbox containment | owner-minted plan verified by Sandbox | preparation must materialize an equivalent Hosting-consumable launch | **gap remains** |
| sealed executable and bound cwd | private retained POSIX descriptors | Hosting v1 request/backend cannot inherit those Harness descriptors | **not representable; production Hosting owner unavailable** for the Current descriptor route |
| process and protocol transport publication | separately supplied to Supervisor | one atomic `ChildSessionLease` | Hosting is stronger after successful start |
| process-tree cleanup | Current Process Host | H4 platform process owner | equivalent contract, separately proven platform mechanics |
| endpoint cleanup | caller-owned transport | H4 aggregate closes process before endpoint | Hosting is stronger and atomic |
| Worker framing and handshake | Worker Supervisor | same Worker Supervisor | unchanged |
| failure vocabulary | Worker/Process errors | Hosting start errors mapped to stable Worker binding codes | compatible, raw platform text remains hidden |
| default route | Current | only through explicit typed selection | Current remains default |
| rollback | composition replacement | sticky selector affects future attempts only | no double-owner fallback |
| Product/native evidence | separately admitted Product facts | H5 itself supplies none; the explicit operator uses its own native preparation | general migration remains separate work |

The bold gap is intentional and executable. H5 does not pass a mutable path as
a substitute for a sealed executable, use `close_fds=False`, expose a raw
handle, or treat a generic preparation port as Sandbox proof. A later contract
must introduce a separately reviewed opaque preparation capability that both
Hosting's exact platform backend and Sandbox can consume before general
migration of the Current sealed-descriptor route. The separately reviewed
native operator above does not erase this representability gap.

## H5c Selection, Diagnostics, And Rollback

`WorkerHostingActivationV1()` selects `current`. Selecting `hosting` requires
an explicit typed value at trusted composition and an injected Hosting session
port; absence raises `worker_hosting_owner_unavailable`. No environment
variable, config-file lookup, Product-name heuristic, platform heuristic, or
implicit availability probe changes the default.

`WorkerSessionOwnerRouter` snapshots the selected port synchronously before
awaiting start. It never retries the other port after any failure or
cancellation. This prevents one logical attempt from acquiring two processes,
two endpoints, or two cleanup owners.

`rollback_to_current` is idempotent and permanently latches that router to the
Current owner. An attempt that already captured Hosting continues with its
original owner; only later starts observe the incremented selection
generation. Re-enabling Hosting requires construction of a new explicitly
configured router after a new readiness decision.

`WorkerHostingSelectionV1` exposes only version, requested/effective owner,
Hosting availability, rollback state, generation, and one closed diagnostic
code. It contains no executable, cwd, environment, Plugin identity, session
nonce, native handle, exception text, or protocol payload.
