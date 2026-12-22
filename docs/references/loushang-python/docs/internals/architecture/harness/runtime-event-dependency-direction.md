# 运行时与事件的依赖方向

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/runtime-event-dependency-direction.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/runtime-event-dependency-direction.md)（机器辅助翻译）

## 设计决策

Harness 的运行时、事件和会话包之间的依赖构成有向无环图。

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

按语义确定各模块的职责。

| 负责方 | 职责 |
| --- | --- |
| `events` | 不可变的宿主及会话事实、运行时事件封装、总线与发布器、通用选择器和 JSON 规范化 |
| `runtime` | 宿主执行、队列台账、轮次编排、重试协调和运行时快照 |
| `transcript` | Agent 消息编解码、会话记录持久化，以及压缩、导航、目录和导出引擎 |
| `session` | Agent 会话装配、类型化会话字典、传输视图和活动会话导出适配器 |
| `host` | RPC、渠道和模式适配器及其返回值 |

事件载荷记录不导入发出事件的运行时实现。会话专用投影需要 Agent 消息编解码器及展示和工具渲染能力，因此不放在 `events` 中。活动会话导出适配器依赖 `SessionFacade`，因此不放在 `transcript` 中。

## 已执行边界

- `events` 不得导入 `runtime`，`transcript`，`session` 或者 `host`。
- `transcript` 严禁导入 `session` 或 `host`。
- `session` 严禁导入 `host`。
- 兼容性再导出不得重新引入反向依赖。
- `tests/architecture/test_import_boundaries.py` 计算 Harness 顶层模块之间的强连通分量。检查范围包括普通导入、`TYPE_CHECKING` 条件下的导入，以及 `_EXPORT_MODULES` 中用字面量指定的模块。

检查范围覆盖整个 Harness。今后任何子包引入循环依赖，都会导致架构校验失败。
