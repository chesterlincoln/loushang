# Loushang Harness 架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/README.md)

`loushang.harness` 是跨产品的基础层，使产品适配器无需依赖其他产品包，便能准备并运行 Agent 工作。

其范围有意保持在产品框架之下，但又比最初的预备运行外观层更广。Harness 负责产品无关的契约、辅助引擎、注册表及生命周期形式，可供 `coding`、`design`、`research`、`ppt`、`cowork`，以及 OEM 提供或配置的 Product 共享。

Harness 可以提供允许显式覆盖的跨产品平台默认值。它不负责领域内容或默认值、产品存储、产品 UI 状态、方法规划、工作事件持久化或 AI 提供商行为。

## 职责边界概览

Harness 可以依赖稳定的 `loushang.agent` 基础构件及现有的 Agent 循环。`loushang.agent` 不得依赖 Harness。产品无关的 `loushang.harness.conversation` 核心既不导入 Agent，也不导入 AI。可选的 `loushang.harness.transcript` 与 `loushang.harness.session` 配置具有狭窄且经过单独测试的 Agent/AI 数据依赖。精确的允许清单记录在 [Agent Transcript 配置边界](agent-transcript-profile-boundary.md) 和 [Session 运行时核心](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-runtime-injection/components/session-runtime-core.md)。

产品无关的 Harness 核心包不得导入：

- `loushang.coding`
- `loushang.design`
- `loushang.research`
- `loushang.ppt`
- `loushang.cowork`
- `loushang.method`
- `loushang.harnesswork` 及其 `loushang.work` 兼容外观
- `loushang.tui`

如果文档规定的契约有所要求，Agent/AI 集成包可以导入稳定的公共 `loushang.agent` 和 `loushang.ai` 能力。集成包不负责提供商注册、凭据、默认模型策略或提供商特定行为，而且 Agent/AI 包不得反向依赖 Harness。每个包精确的依赖许可由该包自身的边界文档和导入测试明确规定。

如果 Harness 契约需要引用 Method、Work、Channel、UI 或产品状态，应该传递不透明 ID、中立元数据或符合协议形式的值。这些值由产品适配器解释。
