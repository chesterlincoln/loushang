# Standard Session Command Pack Boundary

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-command-pack-boundary.md)

## Decision

The existing owners remain canonical:

| Concern | Canonical owner | Product responsibility |
| --- | --- | --- |
| Command descriptors, catalog lookup, parsing, and dispatch | `harness.commands` | Select commands, add Product commands, and project to a local UI/transport. |
| Ordered dynamic command-source composition | `harness.session.SessionCommandRuntime` | Admit Product, extension, and resource sources with priorities. |
| Typed prompt, maintenance, identity, retry, queue, and abort operations | `harness.session.SessionOperationRuntime` | Choose the admitted capability groups and project results. |
| Session creation, restore, fork, replacement, and disposal transactions | `harness.session.SessionLifecycleRuntime` | Bind store/CWD policy, Product session construction, and transition projection. |
| Transcript branch navigation and optional branch summaries | `harness.transcript.AgentTranscriptNavigationRuntime` | Bind Product summary runner, hook policy, and event projection. |
| Workspace command-tool execution, cancellation, transcript result commit, and context refresh | `harness.session.SessionCommandExecutionRuntime` | Bind tool, workspace, approval, prompt, and result-presentation ports. |
| Standard session command descriptors, argument parsing, and typed result adaptation | `harness.session.command_pack` | Bind existing session/lifecycle/navigation/runtime ports and Product presentation ports. |
| Extension/resource command source projection and dispatch | `harness.session.command_sources` | Bind extension runtime, resource bundle, Coding diagnostics, and Product result projection. |
| JSONL/RPC framing and response delivery | `channel` | Supply a Product RPC schema and result projection. |
| Local command routes, text, clipboard, HTML, and screen behavior | Product and `harnesstui`/`tui` | Select routes, wording, renderer, and terminal integration. |

`harness.session.command_pack` is an optional Agent/session integration
package. It may use stable public Agent and AI value contracts where the
existing session profile already does so. It must not import Coding, resolve a
provider or credential, select a model, own a Product storage policy, or emit
Product RPC/TUI dictionaries.

The target composition is:

```text
STANDARD_SESSION_COMMAND_PACK
  + StandardSessionCommandProfile.select()/without()
  + a Product's existing builtin `CommandRuntimeSource`
  + callbacks bound to session/lifecycle/navigation runtimes
  + unchanged extension and resource command sources
  -> SessionCommandRuntime
  -> Product command-result projection
```

There is one command catalog and one ordered dispatcher: the existing
`harness.commands.CommandCatalog` and `SessionCommandRuntime`. The Product's
existing builtin source delegates only the admitted invocations to the
standard pack, preserving its descriptor order. The pack must not introduce a
second catalog, command registry, source ordering, or fallback dispatch loop.

`harness.session.command_sources` supplies the extension and resource source
adapters. It projects shared descriptors and dispatches only through
Product-bound extension, resource, diagnostic, and result ports; it neither
owns Product errors nor creates a second source-ordering policy.

## Source Classification

The former implementation was concentrated in
`coding.session.builtin_commands` and `coding.session.command_controller`.
Standard session metadata, parsing, typed execution, and neutral result
projection remain exposed through `harness.session.command_pack`. The physical
implementation is split by responsibility under `harness.session.commands`:
`catalog.py` owns identifiers, descriptors, and immutable profiles;
`execution.py` owns typed ports, argument parsing, and dispatch; and
`projection.py` owns neutral result shaping. The compatibility module contains
only explicit re-exports. Generic local command definitions live in
`harness.commands.DEFAULT_LOCAL_COMMANDS_PROFILE`. Coding retains only the
catalog adapter and Product-specific command overlays.

| Current command capability | Wave 3 owner | Product injection or retained owner |
| --- | --- | --- |
| Session snapshot, manual compaction, resource reload | Standard Harness command mechanism | Product supplies snapshot, compaction, and reload ports plus display wording. |
| New, resume, fork, clone, branch, and tree navigation | Standard Harness session-operation adapter | Product supplies lifecycle/navigation ports, accepted arguments, fork interpretation, and result projection. |
| Tool selection and extension inventory | Harness command mechanics only if backed by existing neutral tool/extension ports | Product supplies descriptors, admission policy, display entries, and wording. Do not move Coding renderers. |
| Session name mutation | Standard Harness command mechanism | Product binds session metadata mutation and projects the completed value. |
| Transcript export and import | Standard Harness command mechanism | Product binds HTML/JSONL export and import ports, selects files/storage policy, and projects results. |
| Clipboard copy | Product/TUI boundary | Clipboard backend and assistant-text selection are presentation concerns. |
| Changelog, model, settings, terminal, hotkeys, quit, share | Product local commands | They describe a Product, client, provider, or process policy rather than a reusable session operation. |
| Coding command descriptions, aliases, and legacy output dictionaries | Coding | Harness descriptors use neutral identifiers and availability only. |

The initial shared subset is intentionally conservative:

```text
session, name, export, import, compact, reload, new, resume, fork, clone, branch, tree
```

`tools` and `extensions` may join only when their existing neutral result
contracts can carry structured inventory data without importing Coding. They
must not be admitted merely because other products could display a similarly
named command.

## Shared Contract

The exact names may be refined during implementation, but the contract shape
is fixed.

```text
SessionCommandId
  = session | name | export | import | compact | reload | new | resume | fork | clone | branch | tree

StandardSessionCommandResult
  command_id: SessionCommandId
  disposition: completed | unavailable | invalid_arguments
  value: object | None             # opaque to Harness
  error_code: str | None

StandardSessionCommandPorts
  get_session_info()
  set_session_name(name)
  export_html(path)
  export_jsonl(path)
  import_session(path, cwd)
  compact(instructions)
  reload()
  new_session(options)
  resume_session(reference, options)
  fork_session(record_id, options)
  clone_session()
  navigate_tree(record_id, options)
```

The command pack must treat returned values as opaque and must never serialize them,
inspect dataclass fields, call `repr()`, or assume a Coding result type. A
Product adapter projects that typed value to a transport or TUI representation
after the operation completes. Each callback binds an already-composed
`SessionOperationRuntime`, `SessionLifecycleRuntime`,
`AgentTranscriptNavigationRuntime`, or equivalent Product adapter. The pack
does not recreate their transactional behavior.

Argument handling is a shared mechanical contract:

| Command | Normalized arguments | Validation owned by Harness |
| --- | --- | --- |
| `session`, `reload`, `clone` | none | legacy extra arguments are ignored |
| `name` | optional display name | an empty request clears the name |
| `export` | optional target path | `.jsonl` selects the JSONL export port; otherwise selects HTML |
| `import` | required path, optional CWD | requires a first positional path |
| `compact` | optional `instructions` | preserve an empty request as absent |
| `new` | optional `cwd` | first positional value is the CWD |
| `resume` | required `reference` | requires a first positional value |
| `fork` | optional `record_id` and `position` | no arguments clones the current position; an explicit `position` is `before` or `at` |
| `branch` | required `record_id`, optional `position` | `position` is `before` or `at`; the TUI's empty form opens the historical prompt picker |
| `tree` | required `record_id`, optional summary/label/instruction options | preserves current recognized-option parsing |

The parsed values are still subject to Product acceptance. For example, the
Product decides whether a supplied CWD is usable and whether a record ID is a
valid fork location. Harness only parses and routes the neutral operation.

A selected command whose callback was not bound returns
`disposition="unavailable"` without calling a Product operation. Products
normally select only the command IDs backed by their existing operation,
lifecycle, and navigation capabilities. The result is an explicit adapter
outcome, not a replacement for `SessionOperationAvailability`.

## Profile And Composition

`harness.session.command_pack` exposes an immutable command-ID profile rather
than a global mutable command list:

```text
StandardSessionCommandProfile
  enabled_command_ids: frozenset[SessionCommandId]
  select(ids)
  without(ids)
```

Its methods return immutable copies. Product descriptor metadata remains in
the existing descriptor source for this cutover so the public command list
keeps its current ordering. Extension and resource commands remain separate
runtime sources; the standard pack never mutates a selected Product profile at
runtime.

A Product binds the pack through a small adapter:

```text
CODING_SESSION_COMMAND_PROFILE
  = STANDARD_SESSION_COMMAND_PROFILE
      .select({session, name, export, import, compact, reload, new, resume, fork, clone, branch, tree})

SessionCommandRuntime(
  sources=(
    coding_builtin_source(delegate_standard_commands(profile, ports)),
    coding_extension_command_source(...),
    coding_resource_command_source(...),
  )
)
```

Coding continues to choose names, descriptions, compatibility aliases, source
labels, and handler priorities where those are part of its public surface. A
future Research, Design, or PPT product can bind the same standard pack with
different capabilities and no Coding import.

## Non-Goals

This Wave does not:

- add a universal command language, command persistence, remote-command
  protocol, or a second command registry;
- make Product local UI commands automatically shared because they have common
  names;
- move HTML, clipboard, terminal, changelog, settings, model, authentication,
  provider, or share behavior into Harness;
- change the transcript file format, fork policy, storage backend, or command
  transport schema;
- turn command descriptors into a Product service locator.
