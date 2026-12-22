# 产品运行时核心

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-runtime-core-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/product-runtime-core-boundary.md)（机器辅助翻译）

## 职责归属堆栈

运行时依赖方向如下。

```text
Product adapter
  -> loushang.harness.host          # optional RPC/channel/mode adapter
  -> loushang.harness.session       # Agent-session composition
  -> loushang.harness.runtime       # lifecycle, queue, retry, transitions
  -> loushang.harness.events        # immutable facts and ordered delivery

loushang.harness.session -> loushang.agent -> loushang.ai
```

相关数据契约由实际负责它们的下层模块定义，Harness 不重复定义。

- `loushang.foundation.json` 定义跨层使用的严格 JSON 值类型及其组合规则。
- `loushang.ai.json_codec` 负责 AI 消息、内容片段、用量及助手事件的 JSON 编解码。
- `loushang.ai.model.ModelSelection` 定义稳定的模型引用。
- `loushang.ai.auth` 定义可直接用于请求的凭据类型，并负责根据凭据生成请求头。
- `loushang.agent.json_codec.AgentMessageJsonCodec` 将 AI 消息与产品注册的自定义消息编解码器组合起来。
- `loushang.agent.tool_output.ToolOutputProjector` 负责将原始工具结果投影为会话记录、事件、钩子及诊断预览所需的视图。

AI 不导入 Agent、Harness 或 Product。Agent 不导入 Harness 或 Product。Harness 不导入 AI 或 Product。

## Harness Runtime 职责归属

`loushang.harness.runtime` 负责：

- `ProductRuntimeBindings`，供扩展和面向宿主的运行时接口使用、与具体 Product 无关的能力记录；
- `RuntimeBindingState` 和代次作用域 `RuntimeBindingLease` 对象；
- `BoundProductRuntimeContext` 和 `UnboundProductRuntimeContext`，包括蛇-case/Pi 型别名，保守的不可用行为，不透明 UI 委派，tool/source 传播以及可选的回调处理；
- `SessionTransitionHost`，拥有当前不透明会话槽位，重排状态转换序列化，invalidation/disposal 排序，激活重装以及幂等的当前会话处置；
- `CoalescingScheduler`，拥有延迟调度，待请求合并，取消，同步回退和确定性排水行为。

绑定刷新位于一个代次内。一个被捕获的上下文看到替换的绑定值，直到其状态被明确无效。无效化使得旧的上下文与产品供给的过期诊断失败，而新捕获的上下文仍然可用。

Session 替换保留此顺序：

```text
prepare candidate
  -> emit product before-release/shutdown callback for previous session
  -> invalidate captured runtime contexts
  -> dispose previous session
  -> publish candidate as current
  -> activate candidate runtime
  -> rebind product/channel surfaces
```

候选项准备失败离开前一个会话流。激活或重组的失败在候选项成为当前值后进行传播，匹配被接受的 Coding 契约。并发替换操作是序列化的；回调可以安全地重新进入相同的状态转换作用域。

A206 将完整的由 Session 负责的 Product 工厂交付，绑定的释放和应用程序拥有的借用放在现有的软件包 Product 本地轮运行时家族中。Coding 保留名义数据类别和 storage/selection 策略；固定工厂程序直接使用原原生工厂和选择能力。见 [工厂职责归属](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/key-designs/session-product-factory-ownership-convergence.md) 序列清理，Windows 注册表标识和绑定本地校验。

## 产品职责

Coding 和未来 Product 适配器保留：

- 产品目标、领域语言、完成标准、提示词和技能内容；
- 领域共享的工具包的工具和激活特异性；
- 模型选择、提供商注册、认证错误呈现、risk/approval 默认值和配置 fields/defaults；
- 上下文显要，准确的 compaction/summary 提示词和交付物语义；
- 会话记录 header/custom 记录模式和编解码器、会话路径、命名、保留、import/clone 决策和 Product query/summary 字段；通用仓库、tree/fork、回放、目录和查询机制位于 Harness；
- 具体扩展 events/decisions，诊断信息 classification/remediation，命令，控制器 policy/adapters，UI 上下文和呈现。共享的控制器状态机和生命周期顺序在 Harness 中实时。

Coding 的 `ExtensionRuntimeBindings` 现在只有 `ProductRuntimeBindings` 的带类型的专业。其扩展上下文类为零逻辑命名适配器比 Harness 上下文。`AgentSessionRuntime` 供应产品回调到 `SessionTransitionHost` 和导航事务，同时保留每架 Coding 特有会话决策和投影。`AgentTranscriptDirectoryRuntime` 拥有可重复使用的目录查询，索引刷新，并联结其消耗的刷新调度。

## 不涉及的范围

Harness 运行时没有：

- 执行第二个 Agent 循环或 model/provider 注册表；
- 改为凭据，选择一个模型或生成缺失的认证指导；
- 序列化 Product 会话记录记录，选择 Product 存储根目录或选择存储后端；
- 定义产品提示词、技能、工具默认值、交付物、命令或 UI；
- 解释 Coding 会话 shutdown/start 事件，cwd 恢复，fork/import 选项，诊断信息代码或索引内容。Harness 可以进行一个不透明导入文件，但 Product 选择它是否以及如何成为一个会话。

交付物生命周期在普遍化时仍然是一个 Work 问题。Product 交付物语义仍保留在每个 Product 中。
