# Agent 会话记录的交互与运行

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-interaction-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-interaction-runtime-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.transcript` 为已经打开的 Agent 会话记录提供以下标准交互能力。

- 导航到所选分支，并从标准用户输入记录和应用输入记录中恢复编辑器文本。
- 执行可取消的分支摘要事务，发送标准摘要事件，保证摘要和标签按顺序持久化，并回放会话上下文。
- 持久化模型和思考选项，解析限定作用域的选择，按确定的顺序循环切换。
- 检查会话记录，包括消息数量、可分叉的候选项、条目文本、近期助手文本、是否存在压缩记录及树的叶节点数量。

这是可选的 Agent/AI 配置。`harness.conversation` 保持中立，不导入 Agent 或 AI 类型。

## 职责归属

Harness 提供：

```text
AgentTranscriptNavigationRuntime
AgentTranscriptSelectionRuntime
AgentTranscriptInspector
CancellationController / CancellationSignal
```

导航运行时在 `AgentTranscriptSession` 上运行。它解决所选的记录，实现叶变更或附加一个标准的分支摘要，然后引用注入的上下文应用。标签仍为附件唯一的注释记录，所以活性叶片可能会通过返回的摘要记录 ID 前进。摘要 start/completion 使用现有的通用运行时事件。

选择运行时存储只稳定模型选择快照和思维水平。它接受 Product-供应 `ModelSelectionCatalog`；Harness 既不发现提供方，也不解决凭据。

巡视员是读取模型。它没有 TUI，RPC，JSON 弹壳，存储根目录或 Product 统计策略。

## 产品绑定

一套 Product 用品：

- 模型目录和模型对象构造；
- model/auth 副作用和模型选择默认值；
- 分支概述 prompt/profile，模型选择，领域细节装饰和错误措辞；
- 扩展前钩子，取消策略，诊断信息和 Product 事件；
- 上下文适用于其 Agent/runtime 状态；
- TUI、RPC、HTML、CLI 和 Work 投影。

Coding 直接将这些端口绑在 `AgentSession` 中；无 Coding 交互控制器位于 Product 回调和 Harness 运行时之间。其 `before_session_tree` 钩子仍为 Coding 所有；钩子结果在持久化前与标准 `BranchSummaryOutput` 实现正常化。

Coding 保留 model/auth 解析，摘要 prompt/profile 选择，代码交付物装饰，扩展语义，诊断信息和 Product 呈现。标准分支总结模型调用，消息序列化，取消以及正常化的输出是 Harness 行为。

## 依赖规则

`harness.transcript` 可以稳定导入的 Agent 消息型别名，`loushang.ai.types`，`loushang.ai.model` 中的纯值对象。它的专用 `summarization` 模块可能额外增加调用，公众 `loushang.ai` 完成接口。不得进行导入 Coding，model/provider 注册表，认证解析，提供商执行或 Product UI 执行。`CancellationController` 位于中性 `harness.runtime` 中，因此分支导航不能在 Agent 循环上获得依赖。
