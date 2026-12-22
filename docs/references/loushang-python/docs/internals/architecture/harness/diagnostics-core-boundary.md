# Harness Diagnostics Core Boundary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/diagnostics-core-boundary.md)

## Record Decision

`loushang.harness.diagnostics.types` owns:

- `DiagnosticDraft`;
- `DiagnosticLevel`;
- `DiagnosticPhase`;
- `DiagnosticSource`;
- `DiagnosticRecord`;
- `ErrorReport`;
- `DiagnosticSummary`;
- `DiagnosticsQuery`;
- `StartupCheckResult`;
- `StartupCheck`.

The current level, phase, and source vocabulary moves unchanged. It describes
cross-product diagnostic locations such as startup, resource loading, runtime,
loader, session, policy, tool, provider, model, and agent. Harness carries this
vocabulary but does not decide which product condition should emit a record.

Session, entry, tool-call, source-path, and details fields are opaque
correlation values. Harness stores and filters them without loading a session,
tool, resource, provider, or model implementation.

`DiagnosticDraft` is the immutable, unstamped input to the diagnostic engine.
It carries only a code, message, optional source path, and opaque details.
Phase, source, severity, timestamp, and correlation are supplied when the
engine normalizes the draft into a `DiagnosticRecord`.

## Engine Decision

`loushang.harness.diagnostics.service` owns `DiagnosticsService` and its
mechanisms:

- bounded in-memory record retention;
- stable fingerprint generation;
- duplicate occurrence aggregation;
- record and structured-query filtering;
- last-error report construction;
- diagnostic summary aggregation;
- generic draft normalization and scoped batch recording;
- exception normalization and failure capture;
- caller-supplied startup-check execution and normalization;
- runtime-record clearing.

The engine preserves existing ordering, duplicate identity, timestamp,
capacity, query precedence, summary counting, default startup-check code and
message, and JSON-safe fingerprint behavior. It does not discover or register
checks by itself.

The core engine does not import a producer domain. Resource producers use the
`loushang.harness.resources.diagnostics.resource_diagnostic` factory to place
resource identity and provenance inside a `DiagnosticDraft.details` mapping.
Extension, session, and runtime producers that do not report a resource create
`DiagnosticDraft` directly.

## Coding Adapters

The generic Coding diagnostic facade is removed. Product and extension code
imports records, query values, and `DiagnosticsService` from the canonical
owners in `loushang.harness.diagnostics`; Coding retains only
`harness.diagnostics.serialization` and an observability source-classification
resolver as its product projections. Coding's source-classification resolver
remains Product-owned.

Harness diagnostic symbols are public from the focused
`loushang.harness.diagnostics` subpackage, but are not promoted to top-level
`loushang.harness.__all__`. Coding internal consumers import the focused owner
directly.

## Coding-Owned Behavior

This migration does not move or redesign:

- `harness.diagnostics.serialization` and its existing camelCase RPC/SDK payload shape;
- Coding's observability-source classification, including its `config` to
  `model` policy;
- bootstrap, resource, provider, model, extension, session, policy, exec, or
  tool checks;
- diagnostic emission timing or product severity choices;
- remediation messages supplied by concrete checks;
- session diagnostic filtering/projection bridges;
- CLI, print, RPC, TUI, export, or status-line presentation;
- persisted diagnostic configuration or product defaults.

Products remain responsible for constructing checks, choosing source and phase
values, deciding whether a problem is recoverable, and presenting remediation.

## Dependency Direction

The target direction is:

```text
coding checks / sessions / tools / runtime -> loushang.harness.diagnostics.service
coding serializers                           -> loushang.harness.diagnostics.types
coding observability policy                  -> loushang.harness.diagnostics.observability_bridge
loushang.harness.diagnostics.observability_bridge -> loushang.foundation.observability
loushang.harness.resources.diagnostics     -> loushang.harness.diagnostics.types
```

The diagnostics core (`types` and `service`) must not import coding, method,
work, TUI, AI, agent runtime, provider, observability, or product packages. It
also must not import `loushang.harness.resources`.
`loushang.harness.diagnostics.observability_bridge` is an optional adapter:
it may import observability but must not import a Product. No diagnostic
symbols are added to top-level `loushang.harness.__all__`; the focused
diagnostics subpackage is the canonical public owner.
