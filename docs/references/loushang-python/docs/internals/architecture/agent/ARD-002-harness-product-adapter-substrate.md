# ARD-002: Harness Product Adapter Substrate

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/agent/ARD-002-harness-product-adapter-substrate.md)

## Decision

### Shared execution contracts

`loushang.harness` is the cross-product product-adapter substrate.

`loushang.harness.commands` supplies shared command values, descriptors and catalog mechanisms. Product adapters select commands and retain domain policy. See [Session command boundaries](../harness/session-command-pack-boundary.md).

### Keep harness product-neutral

`loushang.harness` may define protocols, value objects, and coordination
contracts that product adapters implement or consume.

It must not own concrete product behavior:

- coding tools
- coding command catalog, registry, parser, or execution policy
- slash commands and command handlers
- product prompt assembly or product-specific instruction projection; Harness
  may own reusable `AGENTS.md` discovery and standard resource conventions
- coding session JSONL schema
- extension, package, or plugin policy
- product UI adapters
- TUI layout, render loop, input handling, or screen state
- method planning
- work projection or work event persistence
- AI provider registry, auth, endpoint availability, or default-model storage
- concrete artifacts for coding, design, research, ppt, cowork, or other products

The TUI package remains a pure terminal UI library. Product-specific TUI wiring
belongs in the product adapter, not in `loushang.tui` or `loushang.harness`.

### Preserve the low-level agent boundary

`loushang.agent` remains the owner of low-level agent primitives, the stateful
`Agent` facade, and the agent loop.

`loushang.harness` may use stable agent primitives and the existing loop. It
should not re-export the stateful `Agent` facade as a product host and should
not implement a second agent loop.

### Keep work and method separate from harness

`loushang.harnesswork` and `loushang.method` remain separate cross-product layers.

Product adapters may compose:

```text
product adapter -> loushang.harness
product adapter -> loushang.harnesswork
product adapter -> loushang.method   # optional, for structured work
```

`loushang.harness` should not import `loushang.harnesswork` or `loushang.method` just
to expose product host contracts. If a harness protocol needs to carry a work
run id, method id, or artifact id, it should use opaque identifiers or
protocol-shaped metadata instead of depending on those packages.

## Dependency Rules

Target dependency direction:

```text
loushang.agent
  -> loushang.ai

loushang.harness
  -> loushang.agent

product adapters
  -> loushang.harness
  -> loushang.harnesswork
  -> loushang.method   # optional
  -> loushang.ai       # only for product-level helper calls

product TUI adapters
  -> loushang.tui
```

Forbidden directions:

```text
loushang.agent -> loushang.harness
neutral Harness core -> AI providers
loushang.harness -> product packages, such as loushang.coding / loushang.design / loushang.research / loushang.ppt / loushang.cowork
loushang.harness -> loushang.tui
loushang.harness -> loushang.harnesswork / loushang.method
product adapter -> peer product adapter, unless through an explicit protocol
```

See [Harness](../harness/README.md) for the narrow Agent and AI data dependencies allowed by each profile.

Model defaults, auth behavior, provider/model registry resolution, and
endpoint availability stay outside harness. Harness can carry selected model
  options as run inputs, but it does not decide or persist them.
