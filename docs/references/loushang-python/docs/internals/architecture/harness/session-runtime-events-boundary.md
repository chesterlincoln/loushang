# 会话运行时事件

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-runtime-events-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-runtime-events-boundary.md)（机器辅助翻译）

## 设计决策

跨产品 Session 和宿主运行时事实属于 `loushang.harness.events`。Product 观察常见的 `RuntimeEvent` 流，并将这些事实投射到它的 JSON，RPC，扩展，终端或 UI 契约中。一台 Product 不拥有第二台运行时事件型客车。

此边界保留了四个事件层的区别：

```text
AgentEvent                 Agent-loop execution facts, owned by loushang.agent
    |
RuntimeEvent               transient Host/Session facts, owned by Harness
    |\
    | \-> Work projection -> WorkEvent, owned by loushang.harnesswork
    |
    \--> Product projection -> RuntimeEventView -> Channel delivery
```

`ConversationRecord` 仍然是持久化会话记录事实。运行时事件是观测结果，不替换会话记录持久化。

## 通用消息封装

`RuntimeEvent` 负责：

- 事件、流、会话、运行、来源事件和来源记录标识；
- 具有时区意识的发生时间；
- 在一个发布方流范围内的单音序列；
- 不透明有类型的载荷，缩略语。

一个 `RuntimeEventPublisher` 每消息封装分配一个 Session 流。有序的大巴按订阅顺序将同步和异步监听器序列化。它是一个观测结果机制，而不是一个命令调度器。

## 通用 Session 载荷

Harness 拥有不可变载荷用于：

- 队列快照变更；
- 上下文压缩开始和完成；
- 重试开始和完成；
- 分支开始和完成情况摘要；
- 会话元数据变更；
- 软件包物化进展；
- 工具动作、策略、审批和执行审计观测结果；
- 会话记录记录提交。

载荷在已有负责方的地方组成了现有的 Harness 值：`QueueSnapshot`，`RetryAttempt` 和 `RetryOutcome`。软件包进度被复制到稳定值字段，因此导入事件契约不装入物化器后端。

稳定事件类型保留当前运行时名称：

```text
session.queue_update
session.compaction_start
session.compaction_end
session.auto_retry_start
session.auto_retry_end
session.branch_summary_start
session.branch_summary_end
session.session_info_changed
session.package_progress
session.tool_action_frozen
session.tool_policy_evaluated
session.tool_approval_requested
session.tool_approval_resolved
session.tool_execution_started
session.tool_execution_completed
session.tool_execution_failed
transcript.record_committed
```

Raw Agent 事件保留其由 Agent 负责的载荷，并使用 `agent.<type>` 类型。Harness 不重复 `AgentEvent` 联盟。

Workspace 工具保留其狭义的映射基于 `ToolEventSink` 协议。Session 宿主只承认7种公用网关审计事件类型，并在发布前将每个映射规范化为 `ToolPolicyAuditEvent`。保留的类型名称包括现有的兼容性接口；载荷现在的片段动作通过终端执行冻结。未知的映射失败，而不是默默地输入普通的运行时流。

这些映射包含结构编辑的动作和命令摘要。它们不携带原始的命令，cwd/path 值，内容，stdin，环境数据，自由形式决策原因或异常文本。一个限制性的原始证据存储，如果由部署明确允许，则是一个单独的汇而不是另一个 Session 事件投影。

## Coding 适配器

Coding 控制器现在释放 Harness 载荷，而不是构建 Coding 事件词典。`AgentSession` 通过一个 Runtime 发布方和一个有序的大巴发布 Agent 和常见的 Session 载荷。

`AgentSession.subscribe_runtime_events()` 直接曝光常见的流。被接受的 `AgentSession.subscribe()` API 在同一总线上安装了监听器适配器，并将可观测的 Agent/Session 载荷转换成标准 `harness.session.event_types.AgentSessionEvent` 字典。Transcript 提交事件是这个投影故意隐形的。

产品继续拥有：

- RPC、打印、TUI 和扩展过滤；
- Product 交付物显示和真实 Product 特有事件载荷；
- 最终输出策略和 Product 导出。

Harness 又拥有 `RuntimeEventView`：一个严格的-JSON，来源保留传输视图和通用 exact/trailing-wildcard 选择器。产品只有在应用标准 Session 映射和任意 Product 策略后才会创建视图。共享的视图载荷使用 snake_case；`harness.session` 拥有标准的事件名称和工具还原浓缩，而产品则保留了最终的流策略而无别名扩展。

`loushang.channel` 可携带已创建的 `RuntimeEventView`；它只依赖于此值契约，而 Harness 则从来不是导入 Channel。这既不使 RuntimeEvent 成为持久化事件日志，也不取代 WorkEvent 的单独工作语义。

生产这些事实的通用 Session 协调机制在 [Session Runtime 核心](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-runtime-injection/components/session-runtime-core.md) 中单独记载。它们仍然是可选的 Agent/AI 配置代码，并不使中性事件核心依赖于 Agent 或 AI。

`AgentSessionEvent` 因此是一个 Session 投影契约，而不是运行时控制或存储模型。切除的 `coding.session.SessionEventBus` 不可重现。

## 顺序

Transcript 变更顺序为：

```text
Store append
  -> CommitReceipt
  -> transcript.record_committed
  -> later runtime facts that reference the committed record
```

一个失败的存储附录发布没有提交事件。成功附件后的监听器或 Product 投影失败可能向调用方传播，但不得重复或回滚附件。

## Product 与 OEM Extension

Product 或 OEM 可以订阅 `RuntimeEvent`，并提供另一个投影而无需修改 Harness。Product 专用事实使用 Product 自有名称空间类型和载荷；除非其语义是真跨产品，否则不会加入普通 Session 载荷联盟。

此迁移不添加：

- 事件日志，发包箱，CDC 或回放协议；
- 跨进程或网络事件传输；
- (a) 重复 pub/sub，数据库通知或发送确认；
- 命令分发通过观测结果型客车；
- 替换 AgentEvent 或 WorkEvent。

这些能力需要单独的持久化和交付契约。
