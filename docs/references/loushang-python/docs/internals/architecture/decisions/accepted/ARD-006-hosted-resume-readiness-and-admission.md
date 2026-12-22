# ARD-006: Keep Hosted Resume Readiness Inside One Product Binding

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)

## Decision Question And Drivers

How can a Hosted or LMUX client display a persisted Coding Session before its
current execution environment is ready, while two clients, reconnects, and
service restarts continue to use one canonical Session authority?

The Resume contract
requires Embedded and Hosted to share compatibility and continuation semantics
within their identity scope (RES-FR-04), and requires read-only opening to
produce no authority effect (RES-NFR-01). A pending input must retain its
target Session and payload during preparation, failure, switch, and retry.

Current `apphost/runtime.py` owns canonical process-local live bindings;
`appservice/execution_registry.py` owns accepted executions and a bounded
service-instance submission ledger. `appservice/runtime.py` returns `AckV1`
from `start_turn`; Coding's Product turn port currently returns `None` after
the original operation. `coding/hosted_catalog.py` requires canonical Hosted
identity and does not implicitly adopt ordinary Embedded files. These are
source-current facts, not an existing background activation queue.

## Decision And Exact Scope

Select the third option. AppHost creates
or attaches exactly one canonical live binding for a given Product continuity
identity. A new persisted Session's binding may initially expose Product
identity, read-only history snapshot, readiness status, subscription, and
close, while its execution runtime remains unactivated. Two concurrent clients
await the same scoped factory task. Preparation and later activation are
internal states of that same binding; they do not replace its key, generation,
attachment identity, or final close owner.

AppService consumes a narrow Product projection with history verification,
activation readiness, pending/committed input facts, typed reason codes, and
stable-ID lookup. It retains controller, attachment, and execution admission
ownership and does not import Coding plans, Harness planners, or plugin graph
internals. AppServer owns framing and transport only. Existing live Sessions
attach or reconnect; they do not repeat disk Resume. A client detach does not
itself close the server-side Product Session.

The execution registry retains its `ACCEPTED` and terminal-state ownership.
Preparing is a Product substate, not proof that a message was committed or a
model call started. An Ack-only old client keeps its original operation
completion and error timing; no earlier Ack is reinterpreted as a durable
commit acknowledgement. If a confirmation or retry contract cannot be
represented for that client, admission returns a typed unsupported reason.

The Session snapshot therefore carries a typed submission mode. `legacy` is
the default and retains the original App v1 wire shape; ordinary Sessions keep
their existing `start_turn` path and client-side immediate draft clearing even
when the connection also negotiated execution. A deferred or read-only Resume
binding emits the optional `submissionMode: execution` field only through an
explicit execution profile. A capable client then submits directly through
the stable execution ledger and clears the exact draft only after acceptance.
An older strict decoder fails closed on that new Resume-only snapshot instead
of treating a long-running legacy Ack as stable admission. Platforms outside
the admitted history-first Writer boundary retain their existing legacy same-ID
Hosted recovery and legacy snapshot mode.

New clients generate a stable logical input ID and keep the frozen text until
the Product reports a durable result. Reconnection first queries the Product
authority store for that ID and its model attempt, under current read
authorization. The lookup returns `committed`, `not_committed_verified`,
`unknown`, or `conflict`; service-instance change, missing in-memory ledger,
or unfinished scan cannot imply absence. Only verified absence with unchanged
target ancestry allows re-admission of the same input. Controller takeover
fences mutation by the old controller; the new authorized controller explicitly
queries or settles accepted work.

Client view target and execution target are distinct. Previewing B does not
redirect A's running turn. Pending text belongs to B and remains visibly
unsent; returning to A before B's commit may cancel that pending input under
its lifecycle owner. After B's commit, returning to A changes presentation
only. Snapshot and event projection preserve target Session and generation
fences through A→B→A, detach, reconnect, and failure. A failed `/resume`
candidate keeps the prior active Session and its text ownership.

Hosted same-ID writable continuation requires canonical Hosted identity.
Product-known ordinary Embedded files without that identity may be shown as
readable migration candidates, but this decision does not implicitly adopt
them. Product-unknown or conflicting files are never guessed to be Coding.
