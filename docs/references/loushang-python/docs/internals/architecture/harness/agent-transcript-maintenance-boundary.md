# Agent 会话记录的维护

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-maintenance-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-maintenance-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.transcript` 拥有一个开口 Agent 会话记录周围的标准维护机制：

- 上下文令牌从稳定的 Agent/AI 消息值提取和估计；
- 上下文窗口核算，reserve/percentage 阈值，过期检查点检测和阈值决策；
- 标准压缩结果、计划、准备、状态、生命周期、检查点提交、常见运行时事件和溢出恢复保护机制；
- Agent 消息序列化 + 标准压缩，轮次前缀和分支概括执行通过公共 AI 完成接口；
- 分支增量选择、分支 -- -- 简易正常化，取消和会话记录 -- -- 简易事件订单；
- 重试分类，retry/backoff/cancellation/waiter 生命周期，活式失败辅助清除，常见重试事件。

实现保持了这些职责的物理凝聚力：`transcript.context_usage` 拥有 Agent 消息和检查点感知上下文核算，`transcript.maintenance` 拥有压缩决策和生命周期，`transcript.retry_runtime` 拥有 Agent 消息重试适配器。一般使用值和预算算术在 `harness.context` 中保留。公众 `loushang.harness.transcript` 导出仍然是稳定的面向 Product 的 API。

这是可选的 Agent/AI 配置。`harness.conversation` 和通用 `harness.context` 保留 Agent 和 AI 消息类型的独立。

## 职责归属

Harness 提供：

```text
ContextUsageSnapshot / CompactionDecision
CompactionPlan / CompactionPreparation / CompactionResult / CompactionStatus
AutoCompactionOutcome
AutoRetryOutcome
CompactionAborted
AgentTranscriptCompactionRuntime
AgentTranscriptRetryRuntime
```

压缩运行时通过现有的 `AgentTranscriptSession` 操作：它读取活动分支，得到一个由 Product 选择的准备策略和摘要绑定，附加标准压缩检查点只有在成功执行之后，才在引用最佳 Product 后提交观察者之前刷新上下文，并发布常见的生命周期事件。自动检查返回明确的结果；Session 运行时，而不是会话记录运行时，拥有继续执行调度。`harness.transcript.summarization` 拥有可重复使用的模型调用和消息序列化机制；它接受 Product 提示词配置，完成选择以及 JSON-safe 的简要装饰。它不拥有提示词措辞，提供商发现，凭据，模型策略或一个扩展 API。对于一个拆分的轮次，一个 Product 可以提供一个组合的提示词配置。执行器在来源合身，结果通过 Product 的校验节时，使用一个定界摘要调用；否则它会使用现有的独立的历史和轮次前缀调用。Product 在普通的阈值检查后可能选择采用早期容量探测器。探测器使用与执行相同的请求限制，而会话记录运行时则拥有稳定的快照检查和检查点提交。此选项已被默认禁用。

同一可选的 Agent 会话记录配置拥有分支增量准备和摘要执行。分支摘要是正常可见的会话记录记录，而非压缩检查点，Product 只提供它的 prompt/profile，领域细节装饰和呈现。

重试运行时型机车消耗一台 `RetryPolicy` 型机车和一台实时消息状态端口型机车。它在后退后返回明显的自动重试结果；然后，Session 运行时向活动重试生命周期提供它所拥有的继续执行调度器。会话记录运行时不捕捉 Session 构造状态，发现凭据，选择一个模型或分发 Product UI 事件。

## 产品绑定

一套 Product 用品：

- 压缩策略默认值和由运行时选定的设置；
- 会话记录准备选择，prompt/profile，模型和凭据选择概要以及任何 Product - 具体交付物的细节；
- 扩展 before/after 拦截翻译和诊断信息措辞；
- 上下文应用程序、Agent 继续执行驱动器和 Product 呈现；
- 模型目录、认证、提供商行为和审批策略。

Coding 直接将压缩端口绑在 `AgentSession` 中；重试运行时也已经绑定在那里。Coding 保持其准确的压缩和分支摘要提示词，模型调用，Coding 扩展钩子映射，诊断信息投影，默认设置以及 TUI/RPC/HTML 输出投影。

## 依赖规则

`harness.transcript.context_usage`，`harness.transcript.maintenance`和 `harness.transcript.retry_runtime` 可能公开导入的 Agent 消息别名和稳定的 `loushang.ai.types`。相邻的可选 `harness.transcript.summarization` 模块可能额外使用公共 `loushang.ai` 完成接口。这些模块中没有一个可以导入 Coding，AI 提供商注册表，提供商执行，认证解析，Product 配置或 UI/RPC 类型。Product 专用的 prompt/profile，完成选择，交付物装饰，外溢分类通过显值或回调注入。

钩子取消提高有类型的 `CompactionAborted` 异常；具有类似文本的普通异常是失败，而不是取消。压缩始末事件曝光生命周期阶段，Product 和会话识别器，经过毫秒，已知 before/after 令牌计数，承诺检查点记录 ID。未知的检查点令牌后使用量仍为 `None`，而不是作为观测值估算。

已解决的运行时能力配置仍为每个字段的权威。Product 压缩设置使用 `None` 来继承能力的值，而具体活化设置则只覆盖其相应的字段。

## Linux 会话记录删除职责归属

`delete_agent_transcript_jsonl` 中的 Linux 调用方和基座 `ProductTranscriptSession.delete_session` 必须提供 `maintenance_owner`。申请程序现有 `AgentTranscriptSessionFactory.delete_transcript` 的 `TranscriptDeletionOwner` 协议代表；它不构造一个临时的工厂，也不通过寻找锁文件来决定决定权。

```python
deleted = await delete_agent_transcript_jsonl(
    session_file,
    current_session_file=current_session_file,
    maintenance_owner=application_transcript_factory,
)
```

这里的 `application_transcript_factory` 是调用方已经保留的拥有的工厂。应用程序一直保存到完成和关闭，包括任何待定的准备或清理错误。外观接口既不关闭工厂，也不将未知的提交或清理失败转换成成功。

这是一个有意的 Linux 低级 API 兼容性变更：没有负责方，调用在访问路径前加高，即使文件不存在。普通的 Linux Coding 应用程序运行时使用其原拥有的工厂进行删除。其绑定的 SessionManager 拒绝不同的负责方。非 Linux 未拥有的行为不变；这不是这些平台上共享的 Linux 写入方保护的声明。

拥有删除删除的会话记录在被接纳的写入方决定权中被删除。它使附着可回收，用于明确的维修；成功删除会话记录并不意味着所有关联的存储都已恢复。
