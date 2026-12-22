# HAR-PLUG-ARD-001: Retire The Unbound Legacy Restore Execution Stack

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/decisions/accepted/HAR-PLUG-ARD-001-retire-unbound-legacy-restore.md)

## Problem And Options

The source audit found two different legacy concerns. Ordinary unfenced
workspaces still use the materializer and fence-aware Session owner, including
the three current local development directories checked read-only. They are
covered by [ARD-008](../../../../decisions/accepted/ARD-008-workspace-upgrade-compatibility.md).
The global local-data inventory also contains test namespaces; its directory
count is not a count of real users or active workspaces.

Separately, the internal offline-restore coordinator, POSIX/Windows restore
materializers and Linux/Windows isolated legacy-runtime activation adapters
have no production composition. All construction/import consumers of their
execution APIs are tests; none is a Product, CLI, SDK, example or script route.
Snapshot publication and verification *are* production dependencies of fresh
initialization, migration review, backup inspection and pre-fence registration.

| Option | Compatibility and reduction |
| --- | --- |
| Remove the ordinary old materializer immediately | Breaks existing workspaces and Git/Python source behavior; rejected for this slice |
| Keep all legacy code pending a universal migration | Preserves an unbound execution stack with no current Product consumer |
| Retire only the unbound restore execution stack | Removes one complete inactive capability while preserving current startup and snapshot contracts; selected |

## Accepted Change

Remove `PackageOfflineRestoreOwner`, its request/materialization/activation/
result records and ports, the two restore materializers, and both sandbox
legacy-runtime modules. Remove their exclusive tests and the two corresponding
current adversarial manifest rows. The paused Windows full route loses its
explicit retired test-file and manifest-case arguments; triggers, jobs and
platforms are unchanged.

Retain snapshot records in `snapshot_records.py`, rooted platform helpers in
`posix_snapshot_io.py` and `windows_snapshot_io.py`, and update their consumers.
Retained records keep their existing names, version, field sets, fingerprint
algorithm and canonical bytes. Retained I/O operations keep their existing
native calls, identity checks, budgets and exception behavior. No forwarding
modules preserve the removed internal execution APIs.

Ordinary workspace selection, materialization, settings compatibility,
Plugin choices, transcripts, epoch fencing, pre-fence registration and
existing backup files retain their owners and behavior. No real workspace is
converted, rewritten or deleted by this delivery. General automatic conversion
of arbitrary old workspaces remains outside the accepted implementation.

## Consequences And Historical Contracts

The PLC9B4c3a/b/c and PLC9B4c5 execution portions of the old PLC9B contract are
retired by this decision. Their prior implementation and native results remain
historical evidence in Git; they no longer describe a shipped restore API.
Snapshot evidence/publication obligations from those slices remain effective.
Existing `offline_restore` diagnostic enum values remain wire-compatible and
do not advertise an executable Product command.

Reintroducing isolated old-runtime execution would require an actual Product
use case, ownership and a separate accepted design. A universal old-workspace
migration must first cover existing sources, settings, interrupted operations,
concurrency and recoverability before replacing ARD-008's ordinary old owner.
