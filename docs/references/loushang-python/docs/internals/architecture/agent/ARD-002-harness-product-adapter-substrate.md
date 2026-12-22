# ARD-002：Harness 产品适配器基础层

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/agent/ARD-002-harness-product-adapter-substrate.md)

## 设计决策

### 共享执行契约

`loushang.harness` 是跨产品的产品适配器基础层。

`loushang.harness.commands` 提供共享的命令值、描述符及目录机制。产品适配器选择命令并保留领域策略。参见 [Session 命令边界](../harness/session-command-pack-boundary.md)。

### 保持 Harness 产品无关

`loushang.harness` 可以定义由产品适配器实现或使用的协议、值对象和协调契约。

它不得负责具体产品行为：

- Coding 工具
- Coding 命令目录、注册表、解析器或执行策略
- 斜杠命令及命令处理器
- 产品提示词装配或产品特有的指令投影；Harness 可以负责可复用的 `AGENTS.md` 发现机制及标准资源约定
- Coding Session 的 JSONL 模式
- 扩展、包或插件策略
- 产品 UI 适配器
- TUI 布局、渲染循环、输入处理或屏幕状态
- 方法规划
- 工作投影或工作事件持久化
- AI 提供商注册表、认证、端点可用性或默认模型存储
- Coding、Design、Research、PPT、Cowork 或其他产品的具体交付物

TUI 包仍然是纯终端 UI 库。产品特有的 TUI 接线属于产品适配器，而不属于 `loushang.tui` 或 `loushang.harness`。

### 保持底层 Agent 边界

`loushang.agent` 仍负责底层 Agent 基础构件、有状态的 `Agent` 外观及 Agent 循环。

`loushang.harness` 可以使用稳定的 Agent 基础构件和现有循环。它不应将有状态的 `Agent` 外观作为产品宿主重新导出，也不应实现第二套 Agent 循环。

### 将 Work 和 Method 与 Harness 分开

`loushang.harnesswork` 和 `loushang.method` 仍是独立的跨产品层。

产品适配器可以进行以下装配：

```text
product adapter -> loushang.harness
product adapter -> loushang.harnesswork
product adapter -> loushang.method   # optional, for structured work
```

`loushang.harness` 不应仅为了暴露产品宿主契约而导入 `loushang.harnesswork` 或 `loushang.method`。如果 Harness 协议需要承载工作运行 ID、方法 ID 或交付物 ID，应该使用不透明标识符或符合协议形式的元数据，而不是依赖这些包。

## 依赖规则

目标依赖方向：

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

禁止的依赖方向：

```text
loushang.agent -> loushang.harness
neutral Harness core -> AI providers
loushang.harness -> product packages, such as loushang.coding / loushang.design / loushang.research / loushang.ppt / loushang.cowork
loushang.harness -> loushang.tui
loushang.harness -> loushang.harnesswork / loushang.method
product adapter -> peer product adapter, unless through an explicit protocol
```

各配置允许使用的狭窄 Agent 和 AI 数据依赖见 [Harness](../harness/README.md)。

默认模型、认证行为、提供商及模型注册表解析、端点可用性均留在 Harness 外部。Harness 可以将选定的模型选项作为运行输入传递，但不负责决定或持久化这些选项。
