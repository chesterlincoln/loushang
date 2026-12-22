# ARD-001: Agent Harness and Product Adapter Boundaries

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/agent/ARD-001-agent-harness-and-product-adapters.md)

## Agent 与 Harness

[Agent Loop 决策](../decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)规定循环由 Agent 执行。扩展通过注入的接口参与，Harness 与 Product 复用同一循环。

[Harness 职责](ARD-002-harness-product-adapter-substrate.md)涵盖运行准备、宿主协调、命令、生命周期和诊断。

`loushang.agent` already provides the stable low-level agent runtime surface:

- `Agent`
- `agent_loop`
- agent messages
- agent tools
- agent events
- abort / cancellation primitives

## Decision

### 1. Preserve `loushang.agent` as the stable primitive layer

`loushang.agent` remains the low-level agent runtime package.

It owns:

- agent message, tool, event, and abort primitives
- the stateful `Agent` facade
- the low-level agent loop
- model streaming integration through `loushang.ai`

It must not own:

- coding tools or workspace semantics
- slash commands
- TUI state
- AGENTS.md or product prompt assembly
- package / plugin / extension product policy
- work or method domain projection
- research, ppt, or cowork product semantics

### 2. Use `loushang.harness` as the prepared-run contract

`loushang.harness` owns the prepared agent run contract shared by product
adapters. It depends on `loushang.agent`; `loushang.agent` must not depend on
`loushang.harness`.

The surface is intentionally thin:

```text
AgentRunSpec
AgentRunResult
run_agent(spec)
```

`AgentRunSpec`, `AgentRunResult`, and `run_agent()` are not duplicated as a
second `HarnessRunSpec` layer. They are the single prepared-run contract.

`run_agent()` must reuse the existing low-level loop instead of implementing a
second loop.

### 3. Product adapters

Each product adapter may provide its own:

- tools
- prompts
- commands or product controls
- session / artifact model
- UI and protocol surfaces
- extension policy
- projection back into product state

Product adapters may use `loushang.harness` directly for ordinary agent runs.

### 4. Keep `loushang.harnesswork` as the cross-product work abstraction

`loushang.harnesswork` models work execution facts and projections:

- `WorkOperation`
- `WorkRun`
- `WorkEvent`
- future `ArtifactRef`
- artifact references / work product projections
- work logs
- work projections

It is not a product package and must not depend on `coding`, `research`, `ppt`,
or `cowork`.

Product adapters may write to or project through `work` directly.

Artifact ownership is split across three layers:

```text
method
  defines expected artifacts

work
  records actual artifact references

coding / research / ppt / cowork
  define concrete artifact types and content
```

The first shared work artifact object should be an `ArtifactRef`, not an
abstract `Artifact` base class. Product-specific packages own loading,
rendering, validation, and materialization behavior. If a common behavior
contract becomes necessary later, add an artifact provider protocol instead of
moving product behavior into `work`.

### 5. Optional Method contracts

`loushang.method` describes structured ways to organize work:

- method resources
- `MethodPlan`
- `MethodStep`
- method compile / projection
- method policy hints and gates

Product adapters select Method for structured work. Lightweight turns can use Harness directly.

Use `method` for structured or guided work, such as planning, staged execution,
review gates, or method-specific acceptance criteria. Do not force every
ordinary product turn through `method`.

### 6. Define the dependency direction

Target dependency direction (`A -> B` means `A` may depend on `B`):

```text
loushang.agent.Agent
  -> loushang.agent.agent_loop
  -> loushang.ai

loushang.harness
  -> loushang.agent

product adapters
  -> loushang.harness

loushang.harnesswork
  -> loushang.harness

product adapters
  -> loushang.method   # optional, only for structured work
  -> loushang.harnesswork
```

Forbidden directions:

```text
loushang.agent -> loushang.harness / loushang.coding / work / method / research / ppt / cowork
loushang.harness -> product packages
loushang.harnesswork -> product packages
loushang.harnesswork -> loushang.method
product package -> peer product package, unless through an explicit adapter/protocol
```

### 7. Channel

[Channel](../channel/README.md) carries selected Work and runtime views across protocol boundaries. The Product assembles adapters and owns dispatch. Session internals, UI layout and Method planning remain outside Channel.
