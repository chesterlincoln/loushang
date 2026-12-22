# Loushang Hosting Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/README.md)

## Scope

Hosting is the Product-neutral substrate for owning bounded local
child execution. It creates and owns local processes, inherited peer byte
endpoints,
and the atomic lifetime that joins them into one child session.

Hosting is a scope rather than a synonym for a package directory because it
owns OS-facing lifecycle, identity, resource, portability, cancellation, and
failure semantics. Its placement is accepted by
[ARD-002: Hosting Top-Level Placement](../decisions/ARD-002-hosting-top-level-placement.md).

## Owns

- shell-free local process creation and one-owner process lifetime;
- bounded process capacity, stdio mechanics, exit settlement, termination,
  kill fallback, and process-tree reclamation;
- inherited native peer-endpoint creation and exact parent/child handle
  ownership;
- atomic process-plus-endpoint child-session creation and rollback;
- platform-backend selection and explicit unsupported-platform failure;
- neutral observations about resources Hosting actually created and closed.

## Does Not Own

- Product or Plugin selection, trust, admission, installation, or activation;
- Policy, Approval, Authorization, credentials, Sandbox policy, or claims that
  a launch is safe;
- Worker framing, handshake, heartbeat, request correlation, restart, durable
  attempt journals, or domain generation publication;
- tool semantics, LSP semantics, Capability graphs, registries, or management
  read models;
- remote execution, scheduling, daemon discovery, live process adoption, or
  surviving-process reattachment;
- AppServer listener selection, accept loops, transport authentication,
  connection routing, or slow-client policy;
- durable Session state, log retention, trace storage, clipboard, images, or
  Product artifact meaning.

## Direct Actors And Neighboring Scopes

| Actor or scope | Relationship to Hosting |
| --- | --- |
| Harness composition root | initial trusted consumer; supplies admitted requests and owns the security/domain interpretation |
| Harness Sandbox adapter | implements the required preparation/cleanup port; Hosting treats it as mechanism, not proof of safety |
| Harness Worker supervisor | receives a child-session lease and byte transport; retains protocol and restart ownership |
| Cross-Product AppHost | its controller-side launcher may request exact hosting of the complete foreground AppHost executable; target-process composition and application meaning remain outside Hosting |
| Local operating system | creates processes, descriptors/handles, endpoint pairs, exit status, and termination effects |
| Future trusted host scopes | may consume the same ports only after a real use case and parent-level dependency review |
| Plugin author SDK / Worker child | never receives a Hosting owner, raw process host, or endpoint factory |

## Direct Child Components

| ID | Component | Owns |
| --- | --- | --- |
| `HOST-CMP-CONTRACT` | Hosting Contract Model | immutable requests, leases, observations, stable failure categories, and required-port shapes |
| `HOST-CMP-PROCESS` | Process Lifetime Host | process capacity, spawn attachment, stdio, exit convergence, termination, and reclamation |
| `HOST-CMP-ENDPOINT` | Inherited Peer Endpoint Host | parent/child endpoint pairs, handle allowlisting/transfer, byte transport, and endpoint cleanup |
| `HOST-CMP-SESSION` | Child Session Host | the atomic process-plus-endpoint transaction and joint lifetime |
| `HOST-CMP-PLATFORM` | Platform Adapter Set | exact POSIX and Windows mechanics and fail-closed platform selection |

The detailed responsibilities and allowed edges are in
[Component Model](component-model.md). Candidate discovery and refinement are
retained separately as validation evidence rather than treated as the final
model.

## Core Invariants

1. A process, PID, descriptor, address, handshake, or log line never becomes
   Policy, Approval, Sandbox, Plugin, or domain authority.
2. Each OS resource has exactly one live owner and one idempotent close path.
3. Child-session publication is atomic: the caller receives both a running
   process lease and the host endpoint, or receives neither.
4. Only the child endpoint is inheritable, only for the intended spawn; the
   parent endpoint and ambient handles are not inherited.
5. Cancellation never abandons an in-flight spawn, endpoint, process tree, or
   external preparation cleanup.
6. PID alone is never durable identity; v1 does not reattach to a surviving
   process.
7. Native byte transport carries bytes only. Framing and domain meaning remain
   above Hosting.
8. Unsupported or unproven platform behavior fails closed; there is no silent
   TCP, stdio, filesystem-rendezvous, or uncontained fallback.
9. Hosting chooses no user-home, workspace, log, or durable-state root. Any
   unavoidable temporary artifact is caller-rooted, owner-private,
   lease-bound, and removed during cleanup.
10. Hosting observations report only Hosting facts and never synthesize
    security or business evidence owned by a caller.

## Vocabulary And Inherited Principles

- Inherits the [Loushang Architecture Principles](../loushang-architecture-principles.md),
  especially stable substrate, structural security, explicit authority, and
  verification/traceability.
- **Process lease**: the exclusive lifetime capability for one Hosting-owned
  child process; it is not a durable identity or authority grant.
- **Inherited peer endpoint**: a host/child local byte channel transferred only
  to the intended child without service discovery or stdout address
  negotiation. It is not an AppServer listener.
- **Child session**: the atomic Hosting-owned aggregate of one process lease
  and one inherited host peer endpoint. It is not a Harness Session or Worker protocol
  session.
- **Preparation lease**: caller-supplied exact spawn material, final validation,
  and cleanup. Hosting does not reinterpret it as authorization or containment
  proof.

## Composition, Interaction And Dependency

- [System Context](system-context.md) defines logical and physical boundaries,
  trust flows, provided ports, and required ports.
- [Component Model](component-model.md) defines final components, composition,
  main interactions, and intended/forbidden dependencies.
- [Hosted Application Support Boundary](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/key-designs/hosted-application-support-boundary.md)
  defines how embedded, foreground, sidecar, and daemon profiles relate to
  Hosting without moving AppService into this scope.
