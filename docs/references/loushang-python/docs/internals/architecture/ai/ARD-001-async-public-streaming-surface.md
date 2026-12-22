# ARD-001：异步公共流式接口

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/ARD-001-async-public-streaming-surface.md)

## 背景

`loushang-ai` 在早期设计中一度参考 `reference AI SDK`，倾向于同步返回流句柄，并额外提供一层简化调用包装。

- `stream(...) -> AssistantMessageEventStream`

也就是同步返回流句柄，再由调用方异步消费。

但进入 Python 实现后，出现了一个明确问题：

- 提供商启动需要真实的异步边界
- 若在同步 `stream()` 中隐式启动生产者任务，会引入事件循环职责归属不清、`create_task()` 时机不稳、同步调用场景下的行为与接口声明不符等问题

因此需要明确决定：

- `loushang-ai` 的公共流式接口是否保持同步形式
- 还是显式采用异步启动

## 设计决策

`loushang-ai` 采用 **异步公共流式接口**：

- `async stream(...) -> AssistantMessageEventStream`
- `async complete(...) -> AssistantMessage`

并且：

- `complete()` 建立在 `await stream(); await result()` 之上
- `APIAdapter` 协议也采用异步启动形式

## 决策依据

最终选择 B（显式异步启动），理由是：

1. Python 的异步启动边界应显式表达，而不应隐藏在同步入口之后。
2. `provider` 的真实启动行为本来就是异步行为，公共契约应如实反映这一点。
3. 对 `loushang-ai` 这种 Python 实现来说，清晰的事件循环和任务职责归属比保持表面同步更重要。
4. `reference AI SDK` 的同步接口仍可作为语义参考，但不必机械复制到 Python。

## 影响与取舍

### 收益

- `stream()` 调用语义更直接
- 提供商的启动机制更稳定
- 更容易避免同步上下文下的隐式事件循环问题
- 组件边界更清楚：
  - 顶层 API 进入异步边界
  - 提供商适配器负责提供商启动
  - 事件流负责承载事件与最终结果

### 代价

- `loushang-ai` 与 `reference AI SDK` 的公共接口产生明确差异
- 相关设计文档需要统一改为异步启动
- 上层调用方需要在更早的位置进入异步上下文
