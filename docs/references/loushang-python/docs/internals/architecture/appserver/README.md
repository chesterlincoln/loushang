# Loushang AppServer Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/appserver/README.md)

## First-message model selection (2026-11-17)

The managed connection's read-only `workspace/models` operation
returns the existing `sessionModels` value for a registered Workspace path or
for the global configuration used by a fresh temporary Workspace. The request
holds no Mux or Session authority. AppService delegates the lookup and Coding
resolves the model from its own settings and catalog.

The GUI keeps the choice with the unsent draft. On submission it binds to the
confirmed Session, confirms or applies the choice through the existing Session
controls, and then submits.

## Service Port Names And Legacy Compatibility

Canonical source names adopted in the R2 implementation on 2026-11-09:

| Legacy public type | Canonical import name | Kind |
| --- | --- | --- |
| `AppClientV1` | `AppServicePortV1` | Shared 17-method service Protocol |
| `SessionDiscoveryClientV1` | `SessionDiscoveryPortV1` | Optional discovery Protocol |
| `ExecutionClientV1` | `ExecutionPortV1` | Optional execution Protocol |
| `ResumeInputLookupClientV1` | `ResumeInputLookupPortV1` | Optional Resume lookup Protocol |
| `ManagedMuxCreationClientV1` | `ManagedMuxCreationPortV1` | Optional creation Protocol |
| `ManagedMuxCloseClientV1` | `ManagedMuxClosePortV1` | Optional close/result-read Protocol |
| `appservice.client_scope.AppClientScopeV1` | `appservice.client_scope.ScopedAppServicePortV1` | Concrete application-created authority facade |

Each canonical name is an assignment to the original type object in its
existing module. Old imports, runtime names, Protocol members and exact-type
checks remain compatible. The shared Protocol has no controller or lifecycle
state; the scoped facade implements it while retaining original controller
membership and delivery fencing. AppService still owns semantic operations;
AppServer still owns these Protocol declarations. No scope is split.

The serving connection stores `_service_port`; typed dispatch and foreground
composition name their operation target `service_port`. Public `client=`
parameters, `.client` getters, capability getters and `open_client_scope()`
retain their spellings. Genuine caller facades and remote proxies keep Client
names. The separate `AppServerProductPortsV1` bundle is unchanged.

This delivery improves source vocabulary and serving-path readability. Runtime
reflection and existing exception text can still show legacy Client names.
It changes no method shape, wire value, protocol version, default route,
authentication or accepted-work lifetime.

## Optional Session Reasoning

Coding projects the
current and available levels from its existing Session control. AppService
retains the attached-member and current-model checks. The GUI requests one
of the returned levels and displays the confirmed value.

The execution hello remains byte-compatible by default. An authenticated
execution client can echo the canonical hello with `sessionThinking: true`
and wait for an identical acknowledgement before attaching. Only that
connection can receive the optional `thinking` model metadata and send
`thinkingLevel` on model selection. An older Host closes the augmented
exchange. HarnessGUI retries the original exchange within the same startup
budget before acquiring attachment authority. The original exchange keeps
the two-field model result and model-only selection behavior.

The reviewed decision keeps level resolution in Coding and uses the
existing model selection authority, with an explicit opt-in to protect
strict legacy decoders.

## Automatic GUI Session Titles

GUI-created sessions
use the `gui-new-` and `gui-default-` continuity prefixes. After a successful
execution settles, an unnamed session can schedule a background title request
using a bounded excerpt of the original first user message. The request uses
the selected model and the existing prepared-request barrier, with an
eight-second budget and no tools.

Both requests write Model Input evidence to the same transcript. The
implementation starts title preparation after the primary execution settles
and lets the primary execution publish its outcome immediately. Follow-up
execution and model selection wait for any in-flight title request so their
transcript writes remain ordered. The Hosted Session cancels and joins the
title task on close. The existing metadata writer persists the title and
signals snapshot readers through a status event without adding a transcript row.

An empty session displays `New Session`. Once the first user message is
recorded, live and restored snapshots display a single-line preview of up to
48 characters until the generated title is stored. If title generation fails,
the preview remains visible and the next successful execution can try again
with the original first message.

## Accepted Resume Contract

AppServer retains client framing and transport. Product readiness projections preserve old Ack completion timing and negotiate supported continuation behavior.

The project owner accepted the cross-scope #696 boundaries on 2026-10-12:
[ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md),
[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md), and
[ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md).
Acceptance does not establish writable release or performance readiness.

## Purpose

The contract-only structural Product port bundle remains the A0.4 stable
sibling-owned type at the AppHost hosted composition edge. Its `ports.py`
module owns only `AppServerSessionIdentityV1` and generic
`AppServerProductPortsV1[Session, Work, Projection, Interaction]` values.
G11's sibling `protocol` package and `client.py` add client-safe vocabulary,
without making AppServer an application service or server runtime.

The bundle is immutable and lifecycle-free. Generic parameters preserve the
exact structural ports selected by optional outer AppHost composition; AppHost
neither defines nor invokes their semantic methods. The bundle contains no generic
command dictionary, `Any` payload, Product Runtime handle, close authority,
path, credential, listener, or transport object.

## Boundary

```text
AppService -> loushang.appserver.protocol
apphost.application -> loushang.appserver.client
apphost.hosted -> loushang.appserver.ports + AppHost attachment contracts
Product hosted profile -> Product public API + loushang.appserver.ports
Harnesstui Hosted Profile -> loushang.appserver.client + protocol
appserver.connection -> appserver.client + protocol + message ports
appserver.remote_client -> protocol + message ports
appserver.local -> native IO + record/auth + injected scope/stop ports

loushang.appserver -/-> AppService / AppHost / Harness / Hosting / Product / UI
AppHost core -/-> loushang.appserver
```

Only `apphost.hosted` imports `ports.py` from AppHost. G11's exact hosted
Session input port is AppService-owned because it expresses service semantics,
not AppHost wiring. G11 adds the sibling
protocol and client abstractions without changing that binder. AppService owns
concrete semantic coordination and its in-process client implementation. The
G14 connection edge now accepts foreground stdio lifecycle and framing.
G16's optional local edge now composes authentication and connection-scoped
authority. Product constructs the real Coding deployment without reverse imports;
the installed interactive terminal borrows only the service port. The delivery record
links the accepted platform evidence. The G14 foreground contract is unchanged.

## Invariants

1. Session identity is copied as bounded Product, continuity, and Session
   identifiers and is not an admission or authorization claim.
2. Session and projection ports are required; Work and interaction ports are
   explicitly optional.
3. The bundle owns no close method. Its AppHost profile attachment owns the
   adapter lifetime.
4. AppServer never imports AppHost. The optional AppHost binder is the outward
   composition edge.
5. G11 protocol values and strict codecs contain no request dispatch, listener,
   authentication, framing, transport, AppService, daemon, or Hosting behavior.
