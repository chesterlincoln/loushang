# Foreground Stdio Hosted App G14

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/foreground-stdio-hosted-app-g14.md)

## System Context And Responsibility

```text
client process                         foreground application process
Harnesstui Hosted Mux                   explicit Coding composition root
  -> AppClientV1                         -> canonical Coding Session factory
  -> StdioAppClientV1                    -> G13 recoverable AppHost application
  -> framed inherited pipes <-------->  -> AppServerConnectionV1
                                           -> injected AppClientV1
                                           -> AppService -> Product Session
```

`->` denotes a dependency, not ownership transfer. The outer launcher owns
the child process, pipe endpoints and exit status. AppServer accepts injected
byte IO and semantic ports; it neither spawns a process nor constructs an
AppService. The optional AppHost edge orders connection and application
shutdown. Its inherited stdio integration opens the prepared application,
creates the byte transport, and retains partial acquisitions for cleanup if
foreground construction fails. Coding resolves trusted filesystem and profile
inputs before this handoff. Application records never select executable code
or an entrypoint.

The explicit stdio and local Mux commands share the AppHost process exit path.
Each command supplies its own diagnostic labels and reportable error types.
The process runner reserves stdout for protocol or command output and exits
nonzero when cleanup remains pending. The parent still owns terminate and reap.

The inherited pipe pair is the authority boundary: possession is granted by
the parent. G14 has no network listener and makes no remote-user
authentication claim. All messages are still untrusted bounded input.

## Component Identification And Allocation

| Candidate function | Decision / final owner | Excluded responsibility |
| --- | --- | --- |
| Wire values, validation, result variants | keep in AppServer protocol | Session implementation, IO |
| Framing, negotiation, request IDs, dispatch limits | one AppServer connection subsystem | mux policy, recovery, process supervision |
| Async streams and inherited stdio byte transfer | AppServer transport adapters | semantic dispatch, filesystem discovery |
| Connection-before-application settlement | optional AppHost foreground edge | protocol schema, Product construction |
| Settings, exact storage scopes, real Session projection and approvals | Coding outer composition and binding | generic server policy, duplicate Session store |
| Hosted actions and presentation | existing Harnesstui mux subsystem using AppClient | Product imports, application/process ownership |

No new top-level package is needed. Hosting remains a reusable OS mechanism
for a future launcher; this foreground entrypoint does not acquire service or
daemon semantics merely by using stdio. Split byte transport from dispatch
because a future socket adapter must not rewrite the semantic client.

## Dependency Contract

```text
appserver.connection -> appserver.client + appserver.protocol + stdlib
appserver.stdio -> appserver.connection byte ports + stdlib
appserver.remote_client -> appserver.client + protocol + byte ports
apphost foreground edge -> appserver.connection + apphost.application/continuity
apphost stdio integration -> apphost.foreground + appserver.stdio
Coding foreground command -> Coding bindings + AppHost stdio integration + exact-root store
Harnesstui Hosted Mux -> appserver.client + protocol

AppServer -/-> AppService / AppHost / Hosting / Harness / Coding / UI
AppHost core -/-> transport / Product / UI
AppService -/-> AppHost / transport / Product / UI
Hosting -/-> application semantics
```

Existing A0.4 structural ports, embedded Coding/TUI entrypoints, G12 and G13
library activation contracts remain unchanged. New imports are exact optional
edge additions, not exemptions for their entire parent packages.

## Connection Contract

### Wire and negotiation

Each frame has a four-byte unsigned big-endian byte length followed by one
UTF-8 JSON object. The payload is nonempty and at most 1 MiB. Reject zero or
oversized lengths before allocating/reading their body; reject truncated
headers/bodies, invalid UTF-8, duplicate keys, non-finite numbers, excessive
nesting, unknown fields/operations and incompatible versions. Encoding obeys
the same limit. No line splitting, permissive JSON-RPC extension or pickle.

The server sends a versioned `foreground-stdio/v1` ready hello only after G13
recovery and Product composition complete. The client validates it and sends
the exact matching hello before requests. This negotiates the connection
profile as well as the existing `loushang.app/v1` semantic version. Hello has
a finite deadline. It is not a health promise for subsequent operations.

Existing typed requests/responses remain the semantic algebra. Add the
explicit `attachment/read_events` request and bounded event-batch result to
complete the transport-neutral AppClient surface. Polling may return fewer
than the requested limit, including zero. No unsolicited event stream or
second transport mailbox is introduced in G14; AppService remains the owner
of attachment lag and snapshot-required semantics.

### Concurrency, ordering and bounds

Requests carry decimal positive IDs, strictly increasing within a connection
and bounded to 63 bits. Responses may arrive out of order and echo exactly
one admitted ID. Repeated/decreasing IDs are protocol faults, not retries.
The client allocates the ID and writes its frame in one serialization region.
This keeps duplicate protection constant-space.

At most 16 ordinary operations run concurrently; four additional control
slots are reserved for interrupt, interaction response, detach and event
poll. Exhaustion returns a safe unavailable failure without invoking a
semantic operation. Long-running prompt completion must not block control
admission. Admission counters include response writes. No unbounded task,
pending-future or output queue is permitted.

One write serialization owner prevents interleaved frames. Finite write and
settlement deadlines include waiting for that owner, so a peer that stops
reading cannot keep an application alive indefinitely. A connection fault
closes admission and wakes every pending client call with a redacted error.
Unexpected application exceptions become safe unavailable failures; raw
exception text, paths, credentials and stack traces never enter protocol
stdout. Cancellation is not automatically retried. A lost response means an
unknown mutation outcome, not evidence of rollback.

Cancelling one client await does not silently cancel a remote mutation. Its
bounded pending slot remains until the matching response or connection close.
Interrupt is an explicit semantic operation. Snapshot/event batches that
cannot fit the wire limit fail closed; they are never silently truncated and
acknowledged as complete. Transcript projection must bound its public view.

## Foreground Lifecycle

```text
construct explicit owner -> acquire G13 lease -> admit current Product
  -> recover canonical Sessions -> publish complete application
  -> server ready -> peer hello -> concurrent interaction
  -> EOF / protocol fault / write failure / explicit close
  -> fence connection admission -> cancel and settle connection work
  -> G12 service/AppHost/Product settlement -> release G13 lease last
  -> close owned IO -> process exit status
```

EOF is terminal in this profile, including EOF during a prompt. Detaching a
mux is not EOF and does not stop an application. No attachment, in-flight
request, approval or event cursor is persisted. Shutdown failure produces a
nonzero process outcome; it must not claim that cleanup or durable mutation
completed. Ownership is published before any recovery/IO effect and retained
on partial startup failure. Cleanup is bounded and observes every spawned
task. Native blocking stdio adapters must not put uncancellable reads in
asyncio's default executor, whose shutdown could prevent process exit.

The inherited-stdio adapter is an explicit, single-use process-lifetime
claim. It borrows standard descriptors from the foreground command and uses
at most two daemon IO workers, each with a single-job queue. Close fences new
IO and wakes async waiters; an already-blocked native syscall is released by
peer closure or process exit. It does not claim that a parked worker has been
joined. The subprocess exit gate is therefore part of ownership evidence,
not an optional transport smoke test. Reusable client pipes use the separate
asyncio stream adapter and remain owned/reaped by their outer launcher.

The real parent closes child stdin to request graceful shutdown, drains
stdout/stderr, waits a bounded interval and may terminate its own child on
timeout. AppServer itself has no terminate/kill authority. Stdout belongs
exclusively to protocol bytes; diagnostics/help use stderr or run before IO
activation. Windows binary mode must preserve exact bytes.

`apphost.foreground.HostedForegroundRuntimeV1` now implements the optional
connection-before-application edge over a ready G13 runtime and injected IO.
Connection settlement fences byte IO first; inherited descriptors remain
borrowed until the outer process exits. Failed/timed-out cleanup retains the
same owner/task for retry, and application close cannot overtake unfinished
connection work.

## Coding And Harnesstui Integration

### Explicit installed command

`loushang-hosted` is now installed as `loushang.coding.cli.hosted:main`.
It requires `--workspace`, `--application-root`, `--cwd-sessions`, and
`--home-sessions`; `--application-id` defaults to `coding.default`. These are
trusted outer inputs, not new wire fields. The three storage roots must be
separate and non-overlapping; the workspace and application-root parent must
exist. G13 creates the private application leaf or rejects unsafe existing
permissions. This first explicit profile does not redirect existing default
Session roots, migrate legacy transcripts, or select a daemon automatically.

Adding `--describe` returns path-free scope fingerprints and application/Product
identity without acquiring a lease or writing files. An outer launcher can use
that description to construct `SessionOpenSpecV1` without importing Coding into
Harnesstui. The launch arguments stay the same for describe and actual launch.
The stdio mode requires pipes and is not a directly interactive terminal UI.

The installed command uses the existing Product global/project settings paths,
actual Session factory, model selection, tool surface and policy configuration.
It installs interactive approval with a deny fallback, not a headless blanket
grant. Inherited stdout is reserved for framing; incidental Python stdout and
diagnostics are routed to stderr. A cleanup-incomplete result is a nonzero
process exit, not a claim that G13 settlement succeeded. On that fatal path the
outer command exits without entering asyncio's unbounded final cancellation
join; reusable library owners retain their normal retryable close contract.

Admission pins identify one imported installed Product/profile generation for
this process. There is no hot replacement path, Worker launcher, filesystem
sealing claim, or new plugin generation authority. Model response and safe-tool
injection are trusted library-only test seams; the installed argv accepts no
model transport, module or factory name.

The first complete native Product tests found that canonical candidate facts
must be class-defined properties for AppHost's static admission boundary, not
ordinary mutable instance fields. The owner now conforms without weakening
AppHost. Native tests separately verify the installed default command's
help/start/EOF and the real Product's cwd/home recovery using synthetic model
responses. Both use the existing server, client, G13 runtime and Harnesstui
controller. A launcher's ready-wait budget includes cold Product imports and
recovery; the server's finite hello deadline begins only after readiness.

### Product and client responsibilities

The new explicit installed foreground command is a distinct route; existing
`loushang`, `loushang-tui`, SDK and embedded behavior stay the default.
Configuration includes a trusted workspace, exact application continuity
root/key and Product-owned cwd/user-home canonical Session scope bindings.
Client scope fingerprints and Session IDs are selectors, not paths or
authorization grants. They must match admitted scope facts; mismatch fails
closed. Recovery calls the same canonical resume path as normal opening.

The production binding creates a real Coding AgentSession from the claimed
canonical Session candidate, maps public RuntimeEvents/snapshots to bounded
client values, owns the approval request/response correlation, and closes the
Session through its existing lifecycle. G13 records do not replace its
transcript or replay active work. Model, tool and credential choices remain
Product settings, never arbitrary remote factory/module names.

Tests inject only model responses and explicitly safe tool behavior at the
trusted composition seam. A scripted test model is not the installed product
implementation. An installed-entrypoint smoke test and a real subprocess
Session test are both required; a fake service echo alone is insufficient.

Harnesstui's existing Hosted Mux profile receives the transport AppClient.
It does not spawn the server or read Product state. Prove snapshot, streamed
projection, interaction response and interrupt through that same controller,
not a second UI-specific wire API.
