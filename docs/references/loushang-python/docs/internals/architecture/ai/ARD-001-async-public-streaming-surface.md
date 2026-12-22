# ARD-001: Async Public Streaming Surface

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/ARD-001-async-public-streaming-surface.md)

## Context

`loushang-ai` 在早期设计中一度参考 `reference AI SDK`，倾向采用同步返回
stream handle，并额外提供一层简化调用包装。

- `stream(...) -> AssistantMessageEventStream`

也就是同步返回 stream handle，再由调用方异步消费。

但进入 Python 实现后，出现了一个明确问题：

- provider 启动需要真实 async 边界
- 若在同步 `stream()` 中隐式启动 producer task，会引入 event loop ownership 不清、`create_task()` 时机不稳、同步调用场景下行为不诚实等问题

因此需要明确决定：

- `loushang-ai` 的 public streaming surface 是否保持同步 shape
- 还是显式采用 async-start

## Decision

`loushang-ai` 采用 **async public streaming surface**：

- `async stream(...) -> AssistantMessageEventStream`
- `async complete(...) -> AssistantMessage`

并且：

- `complete()` 建立在 `await stream(); await result()` 之上
- `APIAdapter` 协议也采用 async-start 形态

## Rationale

最终选择 B，理由是：

1. Python 的 async 启动边界应显式表达，而不应隐藏在同步入口之后。
2. `provider` 的真实启动行为本来就是 async 行为，public contract 应诚实反映这一点。
3. 对 `loushang-ai` 这种 Python 实现来说，清晰的 loop / task ownership 比保持表面同步更重要。
4. `reference AI SDK` 的同步 surface 仍可作为语义参考，但不必机械复制到 Python。

## Consequences

### Positive

- `stream()` 调用语义更直接
- provider 启动模型更稳定
- 更容易避免同步上下文下的隐式 loop 问题
- 组件边界更清楚：
  - top-level API 进入 async 边界
  - provider adapter 负责 provider start
  - event stream 负责承载事件与最终结果

### Negative

- `loushang-ai` 与 `reference AI SDK` 的 public surface 产生明确差异
- 相关设计文档需要统一改为 async-start
- 上层调用方需要在更早位置进入 async context
