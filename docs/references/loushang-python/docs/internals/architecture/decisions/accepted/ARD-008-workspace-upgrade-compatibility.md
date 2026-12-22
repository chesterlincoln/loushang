# ARD-008: Preserve Workspace Compatibility Across Upgrades

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-008-workspace-upgrade-compatibility.md)

## Problem And Requirements

The ordinary Coding startup required a new Plugin store fence and refused any
unfenced workspace with prior settings, lifecycle journals or Package members.
Normal earlier use of built-in Plugins creates those members. Upgrading could
therefore prevent an otherwise valid workspace from starting.

`WS-COMPAT-001`: New releases must preserve ordinary startup and continued use
of valid existing workspaces, settings, Plugin choices and Session history.
An internal storage generation must not require users to replace their project,
clear their private home or delete previous state. Future storage changes must
provide a compatible reader/writer or a recoverable migration before replacing
the previous ordinary route. Internal generation names are not user decisions.

`WS-COMPAT-002`: Preserve one storage authority per operation. A published new
store fence must never cause fallback to an old writer, including when that
fence is corrupt or the new store fails to open. Existing permission, corruption,
concurrency and execution-admission checks remain applicable.

## Decision

Coding selects its existing compatible Session route when an unfenced workspace
has prior Plugin settings, lifecycle state or Package members. Detection reads
canonical and effective settings and accounts for effective in-memory overrides.
Fresh workspaces keep automatic Product initialization; fenced workspaces keep
their exact Product owner. Existing source-package CLI commands retain their
old route. Product Wheel installation and explicit fresh-only cutover remain
separate operations; this decision does not convert an old store or enable a
new Worker execution route.

Resume records which storage route was selected. For a compatible workspace it
observes the workspace identity, selected state/data roots and absence of a new
fence without writes. An external cutover invalidates that observation. This
fingerprint is a dependency check; the existing Plugin owner and its pre-fence
process registration still enforce actual execution and cutover exclusion.
