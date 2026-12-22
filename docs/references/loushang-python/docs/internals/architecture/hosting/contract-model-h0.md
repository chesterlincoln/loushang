# Hosting H0 Contract Model

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/contract-model-h0.md)

## Purpose

H0 creates the dependency-safe seam on which later Hosting resource owners can
be built. It fixes immutable request, result, failure, observation, and port
vocabulary without performing process creation, endpoint creation, filesystem
mutation, environment discovery, or Harness migration.

The implementation is `src/loushang/hosting/contracts.py` and
`src/loushang/hosting/errors.py`. The public surface is exported by
`loushang.hosting`.

## Materialized Launch Contract

`ProcessLaunchRequest` is immutable after construction. Its validation is
lexical and side-effect free:

| Field | Contract |
| --- | --- |
| `argv` | non-empty string sequence; `argv[0]` is an absolute local executable path; no NUL; never a shell string |
| `cwd` | non-empty absolute local path with no NUL; validation does not expand home, resolve symlinks, or inspect the filesystem |
| `effective_environment` | complete sequence of string pairs; names are non-empty, contain neither `=` nor NUL, and are case-fold unique; values contain no NUL |
| `streams` | explicit stdin/stdout/stderr modes; parent-stream inheritance is not representable |

An empty environment is valid and means exactly no environment variables. H0
never merges `os.environ`, resolves `PATH`, expands `~`, consults cwd, or applies
Product defaults. Later platform adapters may reject a request that the local
OS cannot represent; they may not silently weaken it.

## Lease And Port Semantics

- `LaunchPreparationPort.prepare` returns one caller-owned
  `LaunchPreparationLease`. Hosting will own when it verifies and closes that
  lease, but never interprets it as authorization or containment proof.
- `ProcessHostingPort.start` will return one exclusive `ProcessLease` after a
  later Process Lifetime Host publishes the process.
- `ChildSessionHostingPort.start` will return one `ChildSessionLease` containing
  one process lease and one host byte endpoint, or return neither.
- H0 keeps `ChildSessionRequest` construction compatible with any valid
  process request. The H4 Child Session Host rejects unsupported stream
  topology before reserving capacity or acquiring resources; its v1 endpoint
  requires `stdin=CLOSED` and `stdout=DISCARD`, while stderr remains explicit.
- lease protocols expose lifecycle operations but no ownership transfer,
  detach, PID, raw handle, backend selection, or reconnect surface.

These are structural Python protocols. H0 does not use runtime protocol checks
as security or lifecycle evidence.

## Failure And Observation Contract

`HostingFailureCategory` is mechanism-only. A category such as
`preparation_rejected`, `spawn_failed`, or `cleanup_failed` does not claim that
Policy denied an action, Sandbox containment succeeded, a Worker is unhealthy,
or Product publication failed.

`HostingObservation` has a closed schema: component, lifecycle transition,
bounded opaque owner/session/backend identifiers, and an optional typed failure
category. It has no arbitrary mapping, message, environment, command, path,
handle, protocol payload, or caller-domain field. Failed observations require a
failure category; non-failed observations cannot carry one.

An observation sink is optional and non-owning. Later resource owners must
prevent sink failure from changing resource ownership or skipping cleanup.

## Compatibility Rule

The current `loushang.harness.workspace.process` API remains authoritative for
existing consumers. H0 introduces no re-export and changes no Harness runtime
behavior. A later compatibility slice must map fields explicitly, retain
current default-dark Worker gates, and prove equivalent cleanup before any
consumer switches owner.
