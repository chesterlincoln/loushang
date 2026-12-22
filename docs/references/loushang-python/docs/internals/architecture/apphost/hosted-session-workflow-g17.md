# Explicit Hosted Session Workflow G17

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/hosted-session-workflow-g17.md)

## System And Subsystem Boundaries

Arrows mean dependencies, not ownership transfer:

```text
Coding client composition -> AppHost optional launcher + Harnesstui shell
AppHost launcher -> Hosting public process/preparation + AppServer byte/client
Harnesstui -> AppClient + optional SessionDiscoveryClient + generic TUI
AppService -> AppServer values + injected Product discovery/resolver ports
Coding server composition -> canonical catalog + resolver + AppHost application

AppServer -/-> Hosting / AppService / AppHost / Product / UI
AppService -/-> transport / AppHost / Hosting / Product / UI
Harnesstui -/-> Hosting / AppHost / Product / AppService / filesystem discovery
AppHost core -/-> optional launcher / Product / UI
```

| Responsibility | Sole owner | Collaborators / non-owners |
| --- | --- | --- |
| execution workspace, Session roots, executable/environment admission | Product outer composition | never chosen by wire input or UI |
| canonical discovery and compatibility classification | existing Product Session catalog | Harness supplies bounded transcript reads; no new index |
| discovery snapshots, pagination and client lifetime | AppService | injected Product read port; no path interpretation |
| request/response codec and negotiated capability enforcement | AppServer | values and borrowed semantic port only |
| picker state, scope label, safe rendering and action intent | Harnesstui | receives pathless scopes and borrowed capabilities |
| foreground launch-attempt and settlement ownership | optional AppHost launcher | Hosting owns process mechanics; AppServer owns protocol reader |
| detachable application lifetime and continuity | existing G16/G13 owners | disconnect is neither application stop nor persisted-turn replay |

No source file gains an entire sibling-package import exemption. The A0.5
launcher gets the exact optional imports accepted by G15; facades stay lazy.

## G17.1 Scope And Discovery Contract

The request identifies Product, `SessionScopeV1` and the exact admitted scope
fingerprint, a page limit in 1..64 and an optional opaque continuation. `cwd`
and `user_home` retain their existing wire values. `global` is a UI alias for
the admitted `user_home` root, not an all-filesystems query or a union with
cwd. Users switch scopes explicitly; the client never silently merges them.
The scope fingerprint and Product must match server-admitted facts before any
directory IO. Missing directories produce an empty complete result; unreadable
or invalid roots produce a redacted unavailable error, not an empty success.

`sessions/list` returns an immutable page of pathless candidate values:
canonical Session identity (including source scope/fingerprint), bounded title,
compatibility and availability enums. It also returns a snapshot ID, optional
continuation and `complete`, whose meaning is **the underlying discovery scan
was exhaustive**, not that this happens to be the last page. A last page can
therefore have no continuation and `complete=false`. The UI must say so.

Only verifiable canonical identities become selectable rows. Unsupported
compatibility stays visible but disabled. Legacy Embedded transcripts without
Hosted identity metadata are not implicitly adopted. Malformed, ambiguous or
unverifiable entries never become guessed resume targets; omitted/unavailable
evidence must remain visible as a bounded count/status, not raw filenames or
exception text. Duplicate canonical identities are unavailable, not deduplicated
into apparently valid authority. Order is deterministic within each snapshot;
fallback titles use a short canonical identity, not a filesystem basename.

When `complete=false`, all observed candidates have availability `unverified`
and are disabled: a duplicate identity may exist beyond the scan budget, and
the retained strict resolver cannot establish authority. Display explicitly
that directory verification is incomplete. No G17 path bypasses that strict
resolver to make a partial row selectable. Omission counts are bounded lower
bounds with a separate exactness flag; an unvisited directory tail is unknown,
not zero omitted entries. Counts must not imply an exhaustive total.

`HostedSessionDiscoveryPortV1` is an optional injected AppService port. It
returns one bounded candidate snapshot (at most 256 candidates), completeness
and omission facts for an admitted scope; it does not construct a Session or
retain a second durable index. Product binds this port to its existing catalog.
The existing strict routing query stays strict: discovery must not accidentally
make an incomplete canonical scan authoritative for routing or creation.

Product discovery shares the existing 256-candidate / 32 MiB read ceilings,
and all header enrichment participates in those budgets. No full-transcript
read is added for a title. Bounded synchronous catalog IO must not run in the
UI or protocol event loop. The Product read operation has explicit retained
task ownership if offloaded: cancelling an await must not release its slot or
allow replacement IO while the original worker still runs. Cold caches,
oversized directories, malformed headers and concurrent transcript changes
are required tests, not assumptions of fast local storage.

The discovery-only read uses nonblocking shared-lock acquisition; contention
is visible unavailable/incomplete evidence. It must not call the current
blocking `load_agent_transcript_header` path from a background thread. Each
scan has a five-second monotonic work deadline and a cooperative stop flag,
checked before enumeration/read/lock attempts and between candidates. Do not
retry a contested lock inside the scan. The worker accepts immutable admitted
paths and returns immutable observations; it never acquires an asyncio catalog
lock or updates the live routing cache. A retained worker-completion handle,
not a cancelled asyncio wrapper, owns the scan slot until actual completion.
Filesystem syscalls cannot be forcibly stopped in-process; at deadline fence
publication, retain any actual worker debt, and report cleanup incomplete if
the worker cannot settle within the application budget. Existing command fatal
nonzero exit / parent reaping semantics remain the final escalation, not a
claim of clean shutdown. No overlapping replacement worker is allowed.

### Snapshot Lifetime And Bounds

- AppService owns a discovery view per semantic client. The legacy in-process
  client has one view; every G16 client scope has its own view. No transport
  connection identity enters AppService.
- At most two scope snapshots per client and 256 candidates per snapshot;
  local deployment's existing eight-client limit bounds the aggregate.
- One in-flight discovery scan per client, with an application-wide bound of
  two Product scans. Reject pressure with `operation_unavailable`; discovery
  uses ordinary slots, never reserved interrupt/approval/stop capacity.
- Snapshot lifetime is 60 seconds on a monotonic clock. Continuations are
  unguessable bounded opaque handles bound server-side to client, deployment
  generation, scope, snapshot and next offset. They are not paths or executable
  authority. Each snapshot stores at most 256 continuation positions.
- Explicit refresh replaces only that scope's snapshot. Reusing a valid cursor
  is read-idempotent; changing page size does not skip candidates. Wrong-client,
  wrong-scope, expired, replaced or prior-deployment cursors fail explicitly
  with `snapshot_required`; they never silently restart enumeration.
- Client close fences new queries, drops completed views and prevents late
  publication. Pending Product work remains owned and joins application
  settlement before Product owners are released; no detached task leak.

### Resume Is A Separate Admission

The picker turns an available row into the existing explicit
`MuxMemberOpenV1` / `SessionOpenSpecV1` intent; it does not pass a path or grant
new authority. Product re-resolves the current candidate through the canonical
owner, verifies Product/continuity/Session/scope/compatibility, and uses the
existing runtime claim/fence. Snapshot freshness is not a promise that the
transcript has not changed. Normal transcript appends need not be rejected
merely because the display snapshot is older.

Missing selected identity is `not_found`; invalid scope or current unreadable,
ambiguous or incompatible candidate is `session_unavailable`; expired browsing
state is `snapshot_required`. Errors remain distinguishable and redacted.
Cached live Session reuse must not bypass request identity/scope validation.
No failed or lost open response is automatically resubmitted. Refreshing mux
membership is safe observation, not retry permission.

Add an exact typed, closed `HostedSessionResolutionErrorV1` at the injected
AppService port with `missing` / `unavailable` classifications. Only a complete,
successful canonical lookup may produce `missing`. AppService maps those exact
port failures to `not_found` / `session_unavailable`; unknown exceptions remain
redacted unavailable, and cancellation is propagated rather than reclassified.
This explicitly replaces the current catch-all resolver-error mapping for
typed failures only. Installed Product composition supplies its exact admitted
scope set independently to the resolver, whether discovery is enabled or not;
optional discovery reuses that same set. The resolver checks Product/scope/
fingerprint before enumeration, including on direct identity `/resume`, not
merely after a binding lease has been constructed. Legacy library construction
without discovery remains supported and is not implicitly given new scope
authority by exposing the optional port.

### Optional Capability And Wire Compatibility

Keep `AppClientV1`'s required structural surface unchanged. Add a separate
`SessionDiscoveryClientV1` contract, explicitly supplied to the shell only
after composition/connection admission establishes availability. New service
clients may implement both. An absent Product discovery port is a supported
legacy configuration and returns `operation_unavailable` without effects.

Preserve byte-exact G14/G16 legacy hellos: `foreground-stdio/v1` and
`local-detachable/v1`. New closed profiles
`foreground-stdio-discovery/v1` and `local-detachable-discovery/v1` advertise
the additional operation while keeping the existing application value version
and ordinary/control budgets. Codec recognition does not grant a profile the
operation: both outbound calls and inbound dispatch enforce the selected
profile. Legacy profiles reject discovery before Product access.

G17 foreground composition explicitly selects the discovery profile for both
the admitted child command and launcher. Existing `loushang-hosted` invocation
without selection retains its legacy profile. G16 `serve --session-discovery`
is an explicit opt-in; omission keeps the old record and hello. Its private
authenticated record carries the exact optional capability tuple; the record
digest binds that capability to the live instance. New clients read both old
and new records and select the corresponding closed hello. Old clients reject
the new opt-in record before connection/mutation; they continue to use old
servers unchanged. No fallback reconnect, downgrade or retry after effects.

Local transport authentication remains `local-detachable/v1`; the discovery
profile is an application hello extension, not new cryptography. The closed
record capability tuple is either the existing tuple or that exact tuple plus
`session_discovery`. Authentication's record digest binds the selected tuple.

| Local configuration | Record profile / authentication domain | Semantic APP hello | STOP |
| --- | --- | --- | --- |
| legacy/default | `local-detachable/v1` / unchanged | `local-detachable/v1` | existing authenticated STOP/ACK, no APP hello |
| discovery opt-in | `local-detachable/v1` / unchanged; new capability in authenticated digest | `local-detachable-discovery/v1` | same STOP/ACK and reserved capacity, no APP hello |

The connection constructor derives its semantic profile from the authenticated
record facts, never ambient client flags. Record schema, challenge/MAC transcript
and legacy serialization stay byte-compatible when discovery is omitted.
Capability/profile tampering and cross-profile APP handshakes fail before
Product dispatch; the new opt-in STOP path is independently covered.

Required matrix: old client/legacy server unchanged; new client/legacy server
retains text/mux and disables picker; new/new opt-in enables picker; old client/
new opt-in fails closed; new client with unsupported capability never sends a
discovery request. Unknown fields, operation/profile mismatches and changed
authenticated capability records remain errors.

## G17.2 Picker And Interaction

### Reviewed Presentation Budget And State Ownership

The architecture review approved one new `harnesstui/mux/session_picker.py`
module with a 450-line cap and a 950-line cap (previously 850) for the exact
existing shell/terminal/tasks/screen group. The G11 semantic controller group's
600-line cap is unchanged. The picker is explicitly inventoried and receives
the same no-filesystem/process/reverse-import checks as the shell.

One serialized query runner belongs to the existing ShellActions owner. Scope
changes and refresh coalesce into one latest pending request; they do not
launch competing scans. Dismissal fences publication without pretending that
the outstanding borrowed query has settled. Shell close fences publication and
joins the runner under the existing absolute cleanup budget.

Editor instances are retained by `(mux_space_id, member_id, session_id)`, only
for current members (at most the protocol's 128). Removed/replaced identities
are pruned and shell close releases the cache. Reattachment/reordering alone
does not clear editor history. Rebinding input uses a new public InputRouter,
not a write to its private target. Each editor retains the existing 16-entry
undo/redo bounds and 20-entry kill ring; the 1 MiB current-draft aggregate is
not a claim that all editing history together occupies at most 1 MiB.

The existing shell receives a borrowed optional discovery client. F3 opens the
picker without touching the composer; `/sessions <cwd|user_home|global>` is an
additional command entry. Arrows/Enter select,
Escape dismisses, scope switching and next-page/refresh are explicit. A picker
request is asynchronous and generation-fenced so dismissal, scope changes,
refresh and shell close cannot publish stale rows or revive authority.

Opening the modal preserves per-member composer drafts, scroll and local
selection. Selection resolves stable row identity, never a stale positional
index. Disabled, incomplete, empty, expired and unavailable states are visible.
Submission requires an explicit user action and the existing membership fence.
Scope/page/refresh actions are handled inside the modal, not by overwriting a
draft with another slash command. The F3 path preserves composer text, cursor,
selection and undo state as well as every member draft/scroll. Slash-command
submission retains existing command-consumption semantics; it is not claimed
to preserve the command itself as a draft.
Concurrent approvals/interrupt and local window navigation remain responsive;
modal handling precedes general Tab/window navigation. Untrusted titles pass
the shared terminal-control sanitizer and display-width truncation.

Existing explicit identity `/resume` remains supported; omitting identity can
open the picker rather than guessing the latest Session. Unsupported image
paste remains rejected before capture/read/persistence. Neither picker nor
launcher adds an attachment store, log directory or global cache.

## G17.3 Foreground Ownership And Entry

Implement the G15 A0.5 design, not a second version of Hosting. The separate
installed `loushang-hosted-tui` Product command admits the complete installed
executable, shell-free argv, environment, execution workspace and exact Session/
application roots. The complete child entry is fixed by Product composition;
there is no CLI factory/module injection or RPC executable selection.
The admitted Python/installed executable is not claimed as sealed execution.

Publish an AppHost launch-attempt owner before preparation/spawn. It retains
Hosting's process lease, pipe adapter, bounded stderr tail, AppServer client,
startup and close tasks until settlement. The shell borrows only the semantic
clients and pathless scopes. Startup's 30-second absolute budget includes
imports and G13 recovery; process-alive is not ready. Take the terminal only
after ready and mux attachment, and always restore it on every exit path.

One absolute 20-second close budget includes at most 10 seconds graceful EOF,
then Hosting termination/reaping. Cancel local action waiters; bounded logical
detach failure never prevents EOF. Settle the protocol reader before handing
stdout drain to the process owner, keep stderr draining, and respect Hosting's
read/write bounds including the four-byte frame header. One writer owns all
chunks of a frame. Graceful-cutoff termination is driven by the same launch
owner independently of detach, EOF, blocked stdin writer, reader or stream
close completion. A stuck graceful step cannot consume the force/reap phase.
If the protocol reader is still outstanding, terminate first and join it in
the remaining absolute budget; never start a concurrent drain reader. Tests
must prove one termination request still occurs at the cutoff under blocked
partial-frame writes and cancellation-resistant readers.
Concurrent close joins the same operation; expiry retains
exact retryable cleanup debt. Forced exit is not clean semantic shutdown.
An explicit later retry can grant a new budget; ordinary repetition cannot.

The outer Product command makes deployment semantics visible: foreground quit
ends its child; local detach leaves the independent application/accepted work
alive. G16 stop stays a separate explicit command. No automatic backgrounding,
supervisor installation, orphan adoption or active-turn replay is introduced.

### G17.3 Implementation Boundary Check

The architecture follow-up accepts an optional async settlement callback in the
terminal runner: Product composition binds it to the launch owner's close,
which adopts one UI-detach callable without importing UI. Default/G16 callers
retain the existing shell-owned cleanup. The same selected settlement strategy
must also cover `shell.start()` failure: its current automatic five-second
close followed by a separate launcher twenty-second close would violate the
single budget. Do not remove automatic cleanup for independent library callers.

Publish the first detach binding, close task, absolute deadline and independent
force watchdog before awaiting any cleanup. Repeated close joins the same
operation; it cannot replace the detach binding or renew the budget. An explicit
cleanup retry must not resend an unknown logical detach or restart an expired
graceful window; retain and reuse outstanding termination/cleanup tasks. A normal
child exit avoids forced termination. Startup/attach failure, cancellation and
terminal-entry failure must reach this same owner, with terminal restoration
before settlement whenever the terminal was acquired.

The launch attempt adopts a dedicated ProcessHostingPort before start, so its
close can reclaim even a reservation whose lease has not returned. With no
published lease, immediately publish and retain host.close rather than waiting
for startup first: Hosting needs that close to cancel/reclaim the outstanding
reservation. Each startup await must retain a returned resource before checking
the closing fence, so a late lease cannot be discarded. It borrows
LaunchPreparationPort, not ownership of a shared preparation service. Transfer
stdout to a raw drain only after RemoteAppClient.close succeeds **and the
retained startup/hello task has actually settled and cannot publish another
reader**. Lifecycle review found a P1 in the weaker close-only condition:
RemoteAppClient.start performs hello IO in the caller task before registering
its response reader, so close can succeed while a cancellation-resistant hello
read still owns stdout. Close must fence late-ready publication synchronously,
retain that startup task and wait for actual settlement before any reader
handoff. On failure retain ownership and terminate at the independent cutoff
before attempting settlement again. No private reader-field
inspection or concurrent drain is an acceptable substitute. These are concrete
implementation constraints, not launcher or native acceptance evidence.

The architecture reviewer approved one optional `apphost/launcher.py` with a
550-line cap for the launch/client owner and its private pipe bridge together.
The exact allowed cross-package imports are Hosting public contracts and
AppServer client, framing, remote client and protocol values. AppHost core and
facade stay default-dark; no private Hosting backend, Product, AppService or UI
dependency is added. Implementing A0.5 must update the old no-launcher assertion,
exact optional-module inventory and G15/G17 inventories, not relax core gates.
