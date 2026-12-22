# 运行时与事件的依赖方向

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/runtime-event-dependency-direction.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/runtime-event-dependency-direction.md)（机器辅助翻译）

## 设计决策

Harness runtime/event/session 软件包形成定向环绕关系图：

```text
host (RPC, channel, mode adapters)
  -> session (Agent-session composition and projections)
       -> transcript (Agent transcript codecs and mechanics)
       -> runtime (execution, queue, retry, turn behavior)
       -> events (facts, envelopes, bus, generic projection)
  -> transcript
  -> events

transcript -> runtime -> events
transcript ----------> events
```

职责归属测试语义：

| 负责方 | 负责的事项 |
| --- | --- |
| `events` | 不可变 host/session 事实，运行时信封，bus/publisher，通用选择器和 JSON 正常化 |
| `runtime` | 宿主执行、队列台账、轮次编排、重试协调、运行时快照 |
| `transcript` | Agent 消息编解码器、会话记录持久化机制、compaction/navigation/catalog/export 引擎 |
| `session` | Agent 会话装配，有类型的会话字典，传输视图，实时会话导出适配器 |
| `host` | RPC/channel/mode 适配器和适配器结果数值 |

事件载荷记录不导入释放它们的运行时行为。Session 特有投影不位于 `events` 中，因为它们需要 Agent 消息编解码器和 presentation/tool 渲染。实时的导出适配器不位于 `transcript` 中，因为它消耗 `SessionFacade`。

## 已执行边界

- `events` 不能是导入 `runtime`，`transcript`，`session` 或者 `host`。
- `transcript` 绝不能是导入 `session` 或 `host`。
- `session` 绝不能是导入 `host`。
- 兼容性重制导出绝不能重制一个反向边缘。
- `tests/architecture/test_import_boundaries.py` 计算出跨越顶层 Harness 负责方的紧密连接组件。它包括普通的导入，`TYPE_CHECKING` 下的导入以及字面的模块目标在 `_EXPORT_MODULES` 中。

此保护机制有意比此重构所移动的文件宽：任何未来的 Harness 子包循环都失败架构校验。
