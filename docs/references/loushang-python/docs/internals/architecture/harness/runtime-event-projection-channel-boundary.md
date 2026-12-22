# 运行时事件的投影与通道

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/runtime-event-projection-channel-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/runtime-event-projection-channel-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.events` 拥有事件事实，中性 `RuntimeEvent` 消息封装，传输已准备好的 `RuntimeEventView` 值契约，通用 selection/projection 原始以及递归 JSON 键正常化。`loushang.harness.session` 拥有 Agent 会话字典类型，标准会话视图序列化，工具递增，完整的 RuntimeEvent−至视图路径，包括交付提示和关联 IDs。`harness.events.recording_policy` 拥有中性决策，其中运行时事实变为会话记录记录，共享取消的错误分类器。`loushang.channel` 拥有可以交付一个已经创建的视图的外部消息封装，JSON 编解码器和 JSONL 帧。Product 代码只拥有从一个 Product/runtime 来源转换成一个会话映射的转换，外加任何真实的产品特有最终呈现策略。共享的运行时事件载荷使用一个 snake_case 词汇；Pi/camelCase 别名不被接受或排放。

```text
RuntimeEvent (Harness)
  -> Product projection
  -> RuntimeEventView (Harness value contract)
  -> ChannelEnvelope / ChannelEventDelivery (Channel)
  -> client transport
```

Work 路径仍然为独立：

```text
RuntimeEvent -> Work projection -> WorkEvent -> ChannelEnvelope
```

路径两个都不取代另一个。`RuntimeEvent` 是瞬态观测结果，`RuntimeEventView` 是瞬态传输代表，`WorkEvent` 是正态 work/audit 语义事件，`ConversationRecord` 仍然是持久化会话记录事实。

## Runtime 事件视图契约

`RuntimeEventView` 保存来源标识：

- `event_id`，`kind`，`stream_id`，`sequence`和时区认识 `occurred_at`；
- 可选 `session_id`、`run_id`、`source_event_ref` 和 `source_record_id`；
- Product 创建了 `event_type`，`view`，可选 `correlation_id` 和交付提示；
- 复制的严格 - JSON 对象载荷。

视图构建器拒绝无效的来源元数据，不安全的 JSON 和未知的交付提示。通用选择器只接受精确的匹配和一个后继 `*`；`assistant.*` 等别名不会被任何共享的运行时事件路径所扩展。

## Channel 契约

`ChannelEnvelope(kind="event")` 要么接受 `WorkEvent`，要么接受 `RuntimeEventView`。现有 Work 事件 JSON 不变。Runtime 视图用途：

```json
{
  "event_family": "runtime",
  "event_id": "...",
  "kind": "agent.message_update",
  "stream_id": "session:...",
  "sequence": 7,
  "occurred_at": "2026-07-19T12:00:00+00:00",
  "event_type": "assistant_delta",
  "view": "assistant_stream",
  "delivery_hint": "coalesce",
  "payload": {"type": "assistant_delta", "delta": "..."}
}
```

`event_family` 只区分运行时代表。未知添加剂字段仍然被现有的对象解码器忽略。Channel 不尝试 Product 事件映射，选择器扩展，使浓缩，订阅，确认，回放或交付调度产生。

## 依赖方向

```text
harness.events                      -> protocol
harness.session.event_types         -> agent + harness.events
harness.session.event_projection    -> agent + ai + harness.presentation
harness.session.runtime_event_views -> harness.events + harness.session
harness.host                        -> harness.session + harness.events
channel                             -> work
channel.host                        -> harness.host.product_host
channel.adapters.runtime_events     -> harness.events + harness.session
```

Harness 没有 Channel 导入。Channel 核心导入稳定 Harness 宿主和事件视图契约；其可选运行时事件适配器导入标准 Harness 会话投影。Channel 从不导入 Harness 事件总线，发布方，存储，Product 适配器，Coding，Method 或 TUI。这个单向让一个 OEM Channel 实现携带运行时视图而不使其传输成为 Harness 运行时的一部分。

## Coding 的接入方式

Coding 保留其接受的 `AgentSessionEvent` 导入接口，代表标准为 Agent 会话映射和 JSON 投影至 `harness.session.event_types`，`harness.session.event_projection` 和 `harness.session.runtime_event_views`。`harness.events.recording_policy` 拥有中性会话记录 - write 决策。没有 Coding 事件外观接口；Product/work 映射和最后的呈现仍留在他们的 Product 负责方中。JSON 平原宿主和 Harness RPC 宿主在会话提供时订阅 `subscribe_runtime_events()`。旧的 `subscribe()` 路径仍然只用于文本显示和兼容性会话双倍。

## 排除项

此波不增加传输循环，通道注册表，能力谈判，跨进程回放，acknowledgement/outbox，事件持久化或通用 Product 事件语言。这些需要单独的 Channel 和宿主契约。
