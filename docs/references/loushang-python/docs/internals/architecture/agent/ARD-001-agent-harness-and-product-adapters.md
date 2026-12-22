# ARD-001：Agent、Harness 和产品适配器的职责边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/agent/ARD-001-agent-harness-and-product-adapters.md)

## Agent 与 Harness

[Agent Loop 决策](../decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)规定循环由 Agent 执行。扩展通过注入的接口参与，Harness 与 Product 复用同一循环。

[Harness 职责](ARD-002-harness-product-adapter-substrate.md)涵盖运行准备、宿主协调、命令、生命周期和诊断。

`loushang.agent` 已提供稳定的底层 Agent 运行时接口：

- `Agent`
- `agent_loop`
- Agent 消息
- Agent 工具
- Agent 事件
- 中止和取消的基础构件

## 设计决策

### 1. 保留 `loushang.agent` 作为稳定的基础构件层

`loushang.agent` 仍是底层 Agent 运行时包。

它负责：

- Agent 消息、工具、事件和中止的基础构件
- 有状态的 `Agent` 外观
- 底层 Agent 循环
- 通过 `loushang.ai` 集成模型流式调用

它不得负责：

- Coding 工具或者工作区语义
- 斜杠命令
- TUI 状态
- AGENTS.md 或产品提示词装配
- 包、插件或扩展的产品策略
- Work 或 Method 的领域投影
- Research、PPT 或 Cowork 产品语义

### 2. 使用 `loushang.harness` 作为预备运行契约

`loushang.harness` 负责各产品适配器共享的 Agent 预备运行契约。它依赖 `loushang.agent`；`loushang.agent` 不得依赖 `loushang.harness`。

接口有意保持轻量：

```text
AgentRunSpec
AgentRunResult
run_agent(spec)
```

`AgentRunSpec`、`AgentRunResult` 和 `run_agent()` 不重复成第二层 `HarnessRunSpec`。它们构成唯一的预备运行契约。

`run_agent()` 必须复用现有的底层循环，而非实现第二套循环。

### 3. 产品适配器

各产品适配器可以分别提供自己的：

- 工具
- 提示词
- 命令或产品控制项
- Session / Artifact 模型
- UI 及协议接口
- 扩展策略
- 向产品状态的反向投影

对于普通 Agent 运行，产品适配器可以直接使用 `loushang.harness`。

### 4. 保留 `loushang.harnesswork` 作为跨产品的工作抽象

`loushang.harnesswork` 对工作执行事实及投影进行建模：

- `WorkOperation`
- `WorkRun`
- `WorkEvent`
- 未来的 `ArtifactRef`
- 交付物引用和工作产物投影
- 工作日志
- 工作投影

它不是产品包，不得依赖 `coding`、`research`、`ppt` 或 `cowork`。

产品适配器可以直接写入 `work` 或通过它生成投影。

交付物的职责分为三个层次：

```text
method
  defines expected artifacts

work
  records actual artifact references

coding / research / ppt / cowork
  define concrete artifact types and content
```

首个共享的工作交付物对象应为 `ArtifactRef`，而不是抽象的 `Artifact` 基类。具体产品包负责加载、渲染、校验和物化行为。如果以后确实需要共同的行为契约，应增加交付物提供方协议，而不是将产品行为移入 `work`。

### 5. 可选的 Method 契约

`loushang.method` 描述结构化的工作组织方式：

- 方法资源
- `MethodPlan`
- `MethodStep`
- 方法编译与投影
- 方法策略提示和关卡

产品适配器为结构化工作选择 Method。轻量轮次可以直接使用 Harness。

使用 `method` 处理结构化或引导式工作，例如规划、分阶段执行、评审关卡或方法特有的验收条件。不要强制每个普通产品轮次都经过 `method`。

### 6. 定义依赖方向

目标依赖方向（`A -> B` 表示 `A` 可以依赖 `B`）：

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

禁止的依赖方向：

```text
loushang.agent -> loushang.harness / loushang.coding / work / method / research / ppt / cowork
loushang.harness -> product packages
loushang.harnesswork -> product packages
loushang.harnesswork -> loushang.method
product package -> peer product package, unless through an explicit adapter/protocol
```

### 7. Channel

[Channel](../channel/README.md) 跨协议边界传递选定的 Work 和运行时视图。Product 装配适配器并负责分发。Session 内部细节、UI 布局和 Method 规划均不属于 Channel。
