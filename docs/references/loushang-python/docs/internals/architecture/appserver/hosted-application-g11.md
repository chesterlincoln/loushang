# Hosted Application G11 In-Process Vertical Slice

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/hosted-application-g11.md)

## Outcome And Boundary

G11 introduces the first useful hosted application semantics without adding an
external listener or changing the default Product path.  An explicitly
constructed Harnesstui Hosted Mux Profile talks through an `AppClient` contract
to an in-process AppService.  AppService coordinates named MuxSpaces and
Product-owned hosted Sessions.  One Coding adapter demonstrates the Product
edge over public Harness Session controls.

```text
explicit Harnesstui Hosted Mux Profile
  -> AppClient
  -> InProcessAppClient
  -> AppService
  -> Product-owned hosted Session adapter
  -> public Harness Session controls

default Coding TUI / Harnesstui Embedded Profile -> unchanged Current path
```

G11 is not an AppServer runtime.  `loushang.appserver.protocol` owns immutable
client-safe values and a strict codec, but no socket, connection, listener,
authentication, framing, byte buffer, or process lifecycle.  The
`InProcessAppClient` is a semantic adapter and does not serialize its calls.

G11 does not activate the G10 Hosting canary for normal Sessions and does not
supersede the G9.3 `RETAIN` decision.  It establishes application semantics
that a separately reviewed G12 foreground AppHost and local IPC adapter may
transport later.

## Requirements

| ID | Requirement |
| --- | --- |
| `G11-R1-EXPLICIT-PROFILE` | Hosted Mux construction is an explicit library choice. Omitted CLI/TUI/SDK use and the Embedded Profile never import, construct, or discover AppService. |
| `G11-R2-TYPED-CONTRACT` | Every admitted operation, result, event, identity, cursor, revision, and error is represented by a closed immutable type. The codec rejects unknown versions, methods, fields, duplicate keys, invalid identifiers, and non-finite or unbounded input. |
| `G11-R3-IDENTITY-DOMAINS` | Product, continuity, Session, MuxSpace, member, attachment, request, event, interaction, cursor, revision, and controller generation remain distinct validated domains. A mux name is a selector and never a path. |
| `G11-R4-PRODUCT-NEUTRAL-SERVICE` | AppService depends only on AppServer protocol/structural ports and injected hosted Session ports. It imports no Product, Harness, AppHost, Hosting, Harnesstui, or TUI implementation. |
| `G11-R5-AGGREGATE-ISOLATION` | Membership mutations serialize per MuxSpace. No process-global lock is held across Product Session I/O or a turn. Independent MuxSpaces and Sessions remain concurrent. |
| `G11-R6-ATTACH-BARRIER` | Attach returns one stable membership revision plus one authoritative snapshot/cursor pair per member, then delivers only events after the corresponding cursor. Concurrent membership change yields a typed retry, never a mixed revision. |
| `G11-R7-BOUNDED-DELIVERY` | Each attachment owns one bounded logical mailbox. Critical overflow marks that attachment lagged and requires a fresh snapshot; it cannot block the Product event source or another attachment. |
| `G11-R8-LIFECYCLE` | Detach closes only attachment delivery and presenter authority. Member removal and Session close are separate operations. Mux close settles attachments before owned Sessions. Close is bounded, idempotent, and cancellation-safe. |
| `G11-R9-PRODUCT-EDGE` | The Coding adapter uses public Harness Session controls plus the immutable public AppHost Session envelope and explicit Product identity. It projects client-safe snapshots/events and exposes no model/provider, locator, tool implementation, path, credential, or raw exception. |
| `G11-R10-PRESENTATION-ISOLATION` | Harnesstui owns only window selection, drafts, focus, scroll state, reducer/controller behavior, and rendering projection. AppService owns no TUI state; widgets perform no service or socket I/O. |
| `G11-R11-COMPATIBILITY` | The Session identity envelope and scope facts are preserved by the Product resolver. G11 tests create/resume selection for cwd and user-home candidates, but make no cross-process restart or downgrade claim. |
| `G11-R12-NO-AUTHORITY-EXPANSION` | Passing G11 grants no AppServer listener, IPC, daemon, Hosting Service Controller, A0.5 launcher, default owner change, Current deletion, multi-client takeover, or live-turn recovery after AppHost crash. |

## Component Ownership

| Component | Owns | Must not own |
| --- | --- | --- |
| `loushang.appserver.protocol` | client-safe values, version, typed errors, strict JSON codec and schema fixture | service dispatch, Product objects, listener/framing, lifecycle |
| `loushang.appserver.client` | transport-neutral AppClient protocol only | sockets, retries, AppService implementation, Product resolution, presentation |
| `loushang.appservice` | MuxSpace registry, per-aggregate coordination, Session owners, logical attachments/mailboxes, attach barrier | transport connections, Product policy, AppHost or OS process lifecycle, UI state |
| `loushang.appservice.client` | in-process AppClient semantic adapter over one injected AppService | serialization, listener/framing, Product resolution, presentation |
| Product hosted adapter | public Product/Harness ports, Product-specific projection, identity-envelope preservation | mux policy, transport, AppHost core changes, presentation |
| `loushang.harnesstui.mux` | hosted window state, reducer, controller, explicit profile factory | Session implementation, AppService construction, sockets, daemon control |
| AppHost | future outer composition of admitted Product Session ports and AppService | App protocol behavior, mux semantics, Product internals |

## Dependency Direction

```text
appserver.protocol -> Python standard library
appserver.client -> appserver.protocol
appservice -> appserver.protocol
appservice.client -> appservice + appserver.client
coding hosted adapter -> appserver.protocol + appservice.ports + public Harness + public AppHost contracts
harnesstui.mux -> appserver.client + appserver.protocol + Harnesstui/TUI presentation
future outer composition -> AppHost + AppService + Product adapter

appserver -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
appservice -/-> AppHost / Hosting / Product / Harness / Harnesstui / TUI
Harness -/-> AppServer / AppService / AppHost / Harnesstui
Hosting -/-> AppServer / AppService / AppHost / Product / Harnesstui
```

The exact hosted Session port is owned by AppService because it expresses the
semantic service's Product requirement.  A0.4's generic `appserver.ports`
bundle remains AppHost composition structure and is not repurposed as a
runtime Session API.  The Coding adapter is the deliberate outer edge allowed
to depend on both the Product/Harness surface and AppService ports. AppHost
core remains unchanged.

## Mux And Session Model

One AppService instance admits exactly one `product_id`.  It owns many named
MuxSpaces.  A name is unique inside that service instance.  One member points
to exactly one hosted Session, and one hosted Session belongs to at most one
MuxSpace in G11.  Member positions are contiguous and service-owned.  Active
window, draft, focus, scroll, and unread presentation flags are client-owned.

G11 supports explicit `create`, `list`, `read`, `attach`, `detach`, `close`,
`member/open`, `member/close`, `session/snapshot`, `turn/start`, `turn/steer`,
`turn/follow_up`, `turn/interrupt`, and `interaction/respond` operations.
Rename, reorder, observers, controller takeover, durable event replay, network
retry idempotency, and cross-Product spaces are deferred.

### Attachment initialization

1. Lock only the selected MuxSpace aggregate and capture its revision/members.
2. Reserve the attachment and its bounded mailbox before exposing snapshots.
3. For each member, obtain the Session owner's current snapshot/cursor.
4. Verify the membership revision is unchanged and publish the complete
   initialization value atomically to the caller.
5. Deliver retained events whose cursor is strictly greater than the member's
   returned cursor.

If history is unavailable, the service raises `SnapshotRequired`.  If the
membership revision changes, it raises `RevisionConflict`.  Neither condition
is hidden by a best-effort partial attachment.

## Lifecycle And Failure Rules

- Session resolvers return independently owned handles; AppService adopts the
  handle before inspecting snapshot or identity state.
- Failed member-open compensates the unpublished handle before returning.
- Registry, MuxSpace and logical attachment admission/settlement change in one
  atomic commit; Product callbacks and owned handles settle outside locks.
- Product callbacks and client callbacks are never invoked while a registry or
  aggregate lock is held.
- Cancellation after ownership adoption completes compensation before it is
  re-raised; incomplete cleanup is a stable typed service error.
- Raw Product exceptions are mapped to stable error codes. Paths, payloads,
  environment, credentials, prompts, model output, and exception strings are
  absent from service error values.

## Threat Model

| Threat | Control |
| --- | --- |
| implicit hosted activation | closed explicit profile factory; Current entrypoint inventory and import guards |
| identity/path confusion | separate validated ID types and selector grammar; no path field in protocol values |
| mixed attach snapshot | per-aggregate revision fence and reserve-before-snapshot barrier |
| slow or abandoned client blocks a Session | bounded nonblocking mailbox; lagged attachment isolation |
| stale attachment mutates a Session | attachment ID and generation are checked on every mutation |
| duplicate or stale event corrupts state | monotonic per-Session cursor and reducer duplicate rejection |
| Product failure leaks secrets | stable closed errors and client-safe projection callbacks |
| cancellation leaks Session/presenter authority | adopted owner, shielded compensation, dependency-ordered close |
| transport or daemon authority appears accidentally | import/AST guards reject socket, subprocess, Hosting and listener owners |
| hosted work changes local TUI | installed-entrypoint and Embedded Profile omission tests |
