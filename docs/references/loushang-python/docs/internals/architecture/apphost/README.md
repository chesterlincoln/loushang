# Loushang AppHost Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/README.md)

## Accepted Resume Contract

AppHost retains one canonical Product binding and its final close owner. Resume readiness is an internal Product state within that binding.

The project owner accepted the cross-scope #696 boundaries on 2026-10-12:
[ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md),
[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md), and
[ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md).
Acceptance does not establish writable release or performance readiness.

## Scope

AppHost is the Product-neutral process-local composition root for admitted
Products. It gives the logical Platform Host one physical owner without making
Harness, Hosting, AppServer, AppService, or a concrete Product own the others.

AppHost is a sibling Architecture Scope and initially remains in the main
`loushang` distribution. A separate distribution requires independent demand
and a later packaging decision.

## Target

The accepted target adds, by separately reviewed slices:

1. an immutable admitted Product/profile catalog and explicit router;
2. request-bound, revision-pinned Session candidate routing and explicit
   Product-owned compatibility import;
3. one canonical live Product Runtime binding per Session identity;
4. orthogonal embedded delivery-profile composition; and
5. optional hosted and serialized-launch adapters.

A203 places complete shared client connection configuration in the existing
optional `client_preferences` owner, reusing the original Harness Config atomic
writer. The preference SQLite table and connection JSON/serialization lock keep
their separate existing protocols. Code retains request/platform policy and
public reexports; this adds no core facade or runtime construction. See the
[accepted connection-state design](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/client-connection-state-convergence.md).

A205 adds complete same-object managed command run/close/probe/native retirement
within the optional integration family. Existing managed owners retain actual IO;
Code keeps qualification, selection, presentation and UI/Runner bindings. No new
core facade, command instance or Task engine is introduced. See the
[managed lifetime design](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/managed-command-lifecycle-convergence.md).

## Owns

- AppHost Product/profile contract vocabulary;
- immutable admitted catalog projection and explicit Product routing;
- canonical process-local Product Runtime binding identity and lifetime;
- deployment-profile selection and binding;
- process-level admission fencing and ordered Product Runtime release; and
- optional outward hosted/launcher adapters when separately accepted.

## Does Not Own

- Product kernels, Product policy, prompts, tools, resources, or presentation;
- Harness Runtime Profile, Capability, Plugin, Session, Transcript, Blob, Work,
  Policy, Approval, or Sandbox implementations;
- cwd, home, `$LOUSHANG_HOME`, Session store, or filesystem discovery;
- AppServer listener, transport, connection, authentication, or framing;
- AppService membership, subscription, presenter, or aggregate semantics;
- Hosting process, endpoint, containment, or service-instance mechanisms;
- UI rendering, clipboard/image capture, logs, traces, or artifact storage; or
- implicit Product selection or same-attempt owner fallback.

## Dependency Boundary

```text
Product package integration -> AppHost contracts
AppHost core -> Python standard library

Coding G8 integration -> AppHost public facade + Coding/Harness Worker values

AppHost catalog/router -> AppHost contracts + injected Product ports
A0.3 embedded profile -> AppHost contracts + injected Product/profile ports
A0.4 hosted binder -> AppHost contracts + AppServer structural port bundle
future launcher -> AppHost serialized values + Hosting contracts

AppHost optional Harness integration -> public Harness owner + AppHost contracts
Hosting / AppServer / AppService -/-> AppHost
AppHost core -/-> Harness / Hosting / AppServer / AppService / concrete Product
AppHost optional application -> AppService + AppServer client contract
```

Optional edges may not be introduced through the core facade merely for
convenience. Concrete Product imports occur only in trusted outer composition,
after Product/OEM admission, never through a derived module name.

## Core Invariants

1. Every route carries an explicit `product_id`; AppHost never guesses or
   silently falls back.
2. A Session Identity Envelope is routing input, not authority. The selected
   Product validates the finally claimed candidate and continuity before
   factory effect. New Sessions begin from an explicit Product request and the
   canonical Session owner mints and atomically establishes their identity.
3. AppHost receives path-free candidate references. Discovery owners choose
   cwd/user-global scopes and retain exact source revisions.
4. Create and resume have different first linearization points. Resume derives
   its complete binding key from the envelope before registry lookup. Create
   first looks up an existing idempotency record. If absent, it pins the
   explicit current Product and performs create-if-absent; then it branches on
   the newly known key. An existing compatible binding closes any provisional
   current pin and joins only its retained generation; a fenced binding fails;
   only an absent binding may validate/build using the current compatible pin.
5. Catalog generations are immutable. Replacement fences new pins while old
   Session bindings retain their exact admission/content generation.
6. Product identity and delivery profile are orthogonal.
7. Exactly one live binding owns a Product Runtime for one
   `(product_id, continuity_id, session_id)` key; profile/mux attachments are
   leases over a non-owning profile view, not runtime owners.
8. Python factories and live handles never cross a process boundary.
9. Cleanup evidence is owner-specific: Product detach, AppServer drain,
   Hosting process exit, and durable Session persistence cannot synthesize one
   another.
10. A0.1 performs validation only. A0.2 may invoke only admission, Session
    candidate, Product validator, importer, and cleanup ports; it never invokes
    a Product factory or profile factory. Only A0.3's private runtime path may
    invoke them.
11. The optional Harness integration receives exact source bindings from outer
    composition.
    It never derives a path from cwd/home scope, treats a candidate token as a
    path, or creates a second Session index.
12. The Coding-owned G8 adapter joins PLC9C5 Product/native Worker activation
    to AppHost without moving Worker policy into AppHost; the route remains
    default-dark.
13. The optional Harness integration seals at most 8 MiB from one no-follow
    descriptor. It accepts only an unchanged pre/post full stat snapshot and
    claimed reads use immutable bytes rather than the descriptor or path.
14. Failed unpublished Router cleanup remains Router-owned and retryable;
    `settle_pending_cleanup` and Router close join it without exposing owners.
15. The optional Harness integration independently fences its own calls and
    adopts every raw canonical candidate before projection validation. Rejected
    returns remain adapter-owned until `settle_pending_cleanup` or adapter close
    joins their successful settlement; the Router need never observe the raw
    return.
16. A POSIX descriptor owner relinquishes its descriptor number before calling
    `close(2)`. A post-effect or otherwise ambiguous close error is recorded as
    cleanup evidence, but that integer is never retried because the kernel may
    already have released and reused it.
17. Canonical delegation is default-dark and bounded to eight concurrent
    provider calls. Before starting another call, the adapter drains prior
    unpublished cleanup debt; unresolved debt rejects the call before the
    provider runs. Together, the fence and limit bound retained malformed raw
    owners without weakening adopt-before-validation.
18. An existing live key validates and attaches only through its retained
    generation bundle. Catalog replacement cannot redirect it to a new
    validator, runtime factory, or profile factory.
19. Runtime close precedes release of its Product/profile generation bundle.
    An unresolved dependent closer fences every prerequisite owner; retry
    resumes at the exact debt rather than synthesizing release.
20. A0.4 carries AppServer-owned typed structural ports but does not call them.
    Port behavior, logical detach, protocol, listener, and transport ownership
    remain outside AppHost.
21. Main promotion, explicit route activation, omitted-owner change, and
    Current-owner deletion are separate decisions. None is inferred from
    another, and a valid G9 retention decision may keep Current.
22. G10 may activate only through the exact installed canary command. Its
    ephemeral identity cannot read or write user Sessions, and a successful
    canary cannot authorize normal-session migration or Current deletion.
23. G12 hosted create carries optional requested continuity and discovery
    scope in the existing create-if-absent request. Router checks both against
    the canonical projection before a Product factory effect; callers that omit
    the fields retain the A0 create contract.
24. The optional G12 application owner fences and closes AppService before
    AppHost Runtime shutdown, then settles Product-factory construction debt.
    It is absent from the core facade and grants no transport or process owner.
