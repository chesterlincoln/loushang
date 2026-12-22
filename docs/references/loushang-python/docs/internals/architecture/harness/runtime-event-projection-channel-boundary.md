# 运行时事件的投影与通道

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/runtime-event-projection-channel-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/runtime-event-projection-channel-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.events` 负责事件事实、通用的 `RuntimeEvent` 封装、可以直接传输的 `RuntimeEventView` 值契约、通用选择与投影原语，以及 JSON 键的递归规范化。`loushang.harness.session` 负责 Agent 会话字典类型、标准会话视图序列化、工具渲染信息补充，以及从 RuntimeEvent 到视图的完整转换，包括投递提示和关联 ID。`harness.events.recording_policy` 负责判断哪些运行时事实应形成会话记录，并提供共享的取消错误分类器。`loushang.channel` 负责外部封装、JSON 编解码和传递现成视图的 JSONL 帧。Product 代码只需将产品或运行时数据源转换为会话映射，并确定产品特有的最终展示策略。共享运行时事件载荷统一采用 snake_case，既不接收也不生成 Pi 或 camelCase 别名。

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
- 一份严格符合 JSON 规范的对象载荷副本。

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

Coding 保留现行的 `AgentSessionEvent` 导入接口，将标准 Agent 会话映射和 JSON 投影委托给 `harness.session.event_types`、`harness.session.event_projection` 和 `harness.session.runtime_event_views`。是否写入会话记录，由与具体产品无关的 `harness.events.recording_policy` 决定。Coding 不另设事件统一入口。Product 和工作项映射以及最终展示仍由相应 Product 负责。如果会话提供 `subscribe_runtime_events()`，JSON 纯文本宿主和 Harness RPC 宿主均通过它订阅事件。旧的 `subscribe()` 路径仅用于文本展示和兼容性测试中的会话替身。

## 排除项

此波不增加传输循环，通道注册表，能力谈判，跨进程回放，acknowledgement/outbox，事件持久化或通用 Product 事件语言。这些需要单独的 Channel 和宿主契约。
