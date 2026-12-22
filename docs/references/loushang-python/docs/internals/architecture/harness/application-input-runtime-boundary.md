# 应用输入的运行时处理

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/application-input-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/application-input-runtime-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.session.ApplicationInputRuntime` 拥有一个 `ApplicationMessage` 通用的交付协调。这是一个可选的 Agent 会话记录配置组件。Product 将自己的扩展，SDK，RPC 或 UI 输入形状调整为标准消息，并供应提交，队列，轮次和投影端口。

Harness 拥有以下交付模式：

| 模式 | Runtime 动作 | 持久化提交负责方 |
| --- | --- | --- |
| `direct` | 提交，然后引用注入的直接投影器 | `TranscriptCommitter` |
| `trigger_turn` | 引用注入的 Agent 轮次 | Agent 事件路由器 -> `TranscriptCommitter` |
| `next_turn` | 附加到下一个轮次队列 | Agent 事件路由器 -> `TranscriptCommitter` |
| `steering` | 排列可见的引导项目 | Agent 事件路由器 -> `TranscriptCommitter` |
| `follow_up` | 排列一个可见的后续项目 | Agent 事件路由器 -> `TranscriptCommitter` |

没有控制器，队列或事件路由器拥有第二个 ApplicationMessage 日志附加路径。持久化记录 id 仍然与稳定的 `application_message_id` 区分开来。

## 直接提交契约

`direct` 输入的订单是固定的：

```text
TranscriptCommitter commit
  -> durable commit receipt / transcript.record_committed
  -> Product refreshes Agent transcript context
  -> Product projects message_start and message_end
```

在一个运行时实例内，无法再次预测成功预测的直接应用 id。如果投影成功提交后上升，则未标出 id；同一 id 的后交付只重复持久化记录和重试的投影。`TranscriptCommitter` 以不同的载荷拒绝相同的 id，并从打开的会话记录重建其提交指数。

这是幂等的会话记录提交，不是事务完全在交付。排队和触发轮次输入如果调用方多次提交，则仍然可能不止一次执行；其会话记录附件通过应用程序 ID 仍然为幂等的。崩溃恢复不持久投影完成或队列交付确认完成。

## 产品适配器

Coding 保存：

- Pi-兼容 `sendMessage` 和 `sendUserMessage` 参数解析；
- 其 `deliverAs` 和 `triggerTurn` 映射改为标准交付模式；
- UserMessage 构造、预检、命令拒绝、Extension API 错误措辞和 Product event/UI/RPC 投影；
- Product 建造了刷新其 Agent 状态的直投影器，并公布其被接受的事件投影。

Coding 的扩展消息控制器不再导入 `SessionManager` 或附加一个 ApplicationMessage 本身。

可选 `harness.extensions.agent.input` 配置是这个运行时中的使用方，而不是第二个交付引擎。它接受已经常态化的有类型的扩展 application/user 输入并引用注入交付并准备队列端口。它没有导入 `harness.session`。Coding 的扩展适配器执行 Pi-兼容参数解析，在调用配置前选择有类型的交付模式。特别是，配置不接收原始的扩展字典，也不解析 `customType`，`deliverAs` 或 `triggerTurn`；这些是 Product 传输契约关注的问题。

## 依赖边界

运行时导入只有 Harness 会话记录值，并注入端口。它没有导入 Coding，存储后端，扩展，Agent 执行，AI 提供方，认证，Work，Method 或呈现代码。

## 不涉及的范围

此边界不添加队列数据库，发售的租约，跨进程交付确认，持久化事件传输或新的扩展传输 API。
