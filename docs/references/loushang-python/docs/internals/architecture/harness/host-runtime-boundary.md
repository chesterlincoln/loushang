# 宿主运行时

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/host-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/host-runtime-boundary.md)（机器辅助翻译）

## 控制边界

运行时控制堆栈是：

```text
product adapter
  -> loushang.harness.host       # RPC/channel/mode adapter
  -> loushang.harness.runtime    # host state and scheduling mechanism
  -> loushang.harness.run_agent  # prepared run facade
  -> loushang.agent              # agent task, cancellation, LLM/tool loop
```

`loushang.agent` 继续拥有活跃的 Agent 任务，取消信号，消息状态，steering/follow-up 交付和 LLM/tool 反馈循环。Harness 不得执行第二个 Agent 循环或要求 Agent 至导入 Harness。

宿主 Runtime 协调一个注入的驱动程序。它通过回调观察并控制驱动程序运行操作，中止，等待闲置以及可选处置。产品适配器可以使用有状态 `Agent` 外观接口或这些回调后面准备的运行外观接口。

## 由 Harness 负责的类型

记录按意义划分：

- `loushang.harness.events.host` 拥有 `HostStatus` 和 `HostLifecycleEvent`；
- `loushang.harness.events.session` 拥有 `QueueKind`，`QueuedMessageSnapshot`，`QueueSnapshot`，`RetryAttempt` 和 `RetryOutcome`；
- `loushang.harness.runtime.types` 拥有 `HostSnapshot`，`RunState` 和 `QueueMode`；
- `loushang.harness.host.types` 只拥有 `HostActionResult`，一个适配器结果。

广义的宿主状态没有直接预测为 Coding UI 状态。Coding 映射运行，中止，并在需要时处理其接受的运行视图。

## 宿主 Runtime

`loushang.harness.runtime.execution.HostRuntime` 负责：

- 合法的宿主状态转换；
- 单活性运行强制执行；
- 运行标识跟踪；
- 状态基于闲置的通知，不将调用方推迟至前运行的结果或取消；
- 委派到注入异步操作；
- 中止请求和待发协调；
- 由宿主负责的处置过程中的任务收尾；
- 幂等的处置；
- 排序生命周期事件发布；
- 处置后拒绝新工作。

`defer_run_handle()` 返回 `HostTaskHandle` 一个推迟的运行。句柄暴露了它保留的 `run_id`，观测 `wait()` 语义和运行时路线取消，而没有暴露基础任务。它的 `wait()` 从服务员的取消掩护托管操作。`defer_run()` 继续将底部的 `asyncio.Task` 还原为已接受的兼容性调用方。

注入的驱动器仍然拥有实际的任务和取消机制。宿主 Runtime 不检查提示词，消息，模型，工具，诊断信息，工作计划，交付物或会话存储。

操作异常在宿主 Runtime 记录之后继续向产品调用方传播中性失败事件，并返回闲置状态。中止请求不发明新的错误契约：它将取消委托给驱动程序，操作授权完成后运行被中止的记录。

## 输入队列台账

`loushang.harness.runtime.input_queue.HostInputQueue` 负责：

- 稳定队列标识；
- 指导和后续订单；
- 队列快照；
- 一次性和一次性的台账消费；
- 标识有可选可见文本回退的首次消费；
- 轮次载荷缓冲。

队列在它的载荷上是通用的。它不构建 AI 消息，剖析命令，运行预检策略，选择可见文本或将消息交付给 Agent。Coding 的队列控制器仍然是 Harness 台账中执行这些动作和 Agent 交付的镜像的适配器。

`loushang.harness.runtime.turn.TurnInputQueue` 是台账与注入交付，通知并继轮次回调。`TurnOrchestrator` 拥有中性拦截，预检，活动运行队列，在运行，启动钩子之前，并授权执行命令。Coding 仍然供应每辆消息和策略回调。

## 有序事件

`loushang.harness.events.OrderedEventBus` 负责：

- 订阅和未订阅；
- 同步或异步监听器；
- 序列式计划分发；
- 直流分发和排水行为；
- 同步分发当没有事件循环时。

客车在事件载荷上方通用。`RuntimeEventPublisher` 拥有一个流的事件 id，时间戳和单调序列。Harness 拥有常见的 Session 运行时载荷。`harness.session.event_types` 拥有 `AgentSessionEvent` 作为标准 Agent 会话投影契约；Product UI 解释和扩展事件映射仍保留在 `events` 之外。常见的观察者订阅 `RuntimeEvent`。Transcript 提交观测结果在持久化成功后被从精确的存储回执中排出，因此 Product 投影失败不能回滚或重复附加。

## Coding 适配器

Coding 采用宿主 Runtime 核心如下：

- `coding.session.types.RunState` 重制了导出，Harness 自有的记录；
- `harness.session.QueueController` 拥有可见队列协调于 `HostInputQueue`；Coding 注入预检，扩展命令拒绝，队列更新投影及其具体 Agent 交付；
- `harness.session.SessionRuntime` 拥有一个范围 Runtime 发布方，排序总线，Agent 订阅，会话记录提交观测结果以及 HostRuntime，队列，提示词，Agent 事件的装配以及应用程序输入控制；
- `AgentSession` 代表 prompt/continue 生命周期，中止，闲置等待，处置，运行时事件订阅到该一个 Harness 部分；
- Coding 供应 SessionRuntime 的 Product 回调，用于提示词内容，扩展，重试，压缩，诊断信息和会话记录接入；
- 资源和扩展控制器向 Harness 生命周期协调员提供 Product 发现，事件，诊断和绑定回调。

接受 Coding 外观接口行为号文件。由 Harness 负责的记录保留其 Harness `__module__`；兼容性路径仅在 Product - 表示导入仍然是接受的 API 的一部分时才予以保留。

## 由 Product 负责的行为

迁移不移动或重新设计：

- 输入 text/image 转换、预检、斜拉剖析或命令处理器；
- Product 事件字典，传输字段或呈现投影；
- 提示词，技能，工具，活动工具策略或产品默认值；
- 重试 classification/defaults，压缩触发策略，总称 prompts/model 调用或上下文显要；Harness 只拥有注入的重试和压缩生命周期状态机；
- 会话 JSONL，消息条目和具体 tree/fork/clone/resume/import/export 决策；通用当前值会话状态转换机制由 [Product Runtime 核心边界](product-runtime-core-boundary.md) 定义；
- 资源 content/activation 与扩展决策、事件、绑定或权限；Harness 拥有 watch/refresh 和 bind/refresh/invalidate 订单；
- UI 状态，状态文本，诊断信息呈现或交付物语义；
- 工作，方法，通道，模型，提供商或认证行为。
