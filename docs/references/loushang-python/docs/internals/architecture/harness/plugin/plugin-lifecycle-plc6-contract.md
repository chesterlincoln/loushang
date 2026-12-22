# Plugin Lifecycle PLC6: `coding.base` Production Contract

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc6-contract.md)

## First principles

1. The Coding Kernel boots without an optional Plugin and makes no claim about
   an absent Tool, Command, Skill, prompt section, process, or Provider.
2. A Composition Set is an inert Product policy request. It cannot install,
   enable, select, admit, publish, refresh, retire, or remove a Plugin.
3. `PluginManagementService` remains the only durable desired-state command
   authority. The existing Plugin selection path consumes one resolved desired
   state; a Composition Set cannot override an explicit disable or removal.
4. Each contribution is published and retired only by its existing exact
   owner: Resource Catalog for Prompt/Skill, Tool owner for Tool definitions,
   and Session Command owner for Command definitions.
5. Package, declaration, owner admission, Product compilation, generation,
   Model Input, and management provenance remain one reconstructible chain.
6. Compatibility adapters may forward reads from the owner projection but may
   not select, merge, register, publish, refresh, or dispose the same object.

## Composition Sets

The Product recognizes exactly three names:

| Set | Flattened request |
| --- | --- |
| `coding-minimal` | Kernel plus mandatory Harness capabilities; no optional Plugin |
| `coding-standard` | minimal plus required `coding.base` and optional `coding.lsp.default` mounted `on_demand` |
| `coding-architecture` | standard plus optional `coding.arch.default` mounted `on_demand` |

Expansion occurs once and produces a canonical, fingerprinted Product request
with the exact expansion chain. It is not persisted as management state and is
not a Runtime Profile. A later Product assembly step intersects the request
with the exact durable management snapshot and available verified package
revisions before the existing selection authority constructs one
`PluginSelection`.

The default Product request is `coding-standard`. `coding-minimal` never
silently falls back to direct built-in registration. Selecting a set does not
self-enable a disabled Plugin. First-party default installation, when needed,
is an idempotent Product bootstrap command submitted through
`PluginManagementService`, not a special selection branch.

## Prompt boundary

The mandatory Kernel retains Product identity, domain goals, project
instruction handling, risk/approval/Sandbox/workspace ceilings, Session and
turn correctness, transcript/compaction/artifact semantics, recovery,
diagnostics, presentation policy, and complete Model Input commit.

Statements that standard Tools can read/write files, edit code, or execute
commands, plus Tool-specific preference text, belong to an admitted
`coding.base` prompt Resource. Tool usage details are still derived from the
selected Tool definitions. The Kernel must remain truthful under
`coding-minimal`, explicit `--no-tools`, disabled `coding.base`, owner admission
failure, and rollback.

PLC6A originally exposed this split as a shadow target while preserving the
compatibility prompt byte-for-byte. PLC6B atomically changed the Catalog-owned
production default to the Kernel and supplies the standard fragment through
the Catalog generation; there is no interval in which both fragments publish.
PLC6E deletes the former Coding rollback selector, so the compatibility Prompt
cannot become a second production writer.
