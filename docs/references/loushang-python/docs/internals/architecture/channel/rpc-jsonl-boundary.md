# Channel RPC JSONL 边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/channel/rpc-jsonl-boundary.md)

## 设计决策

`loushang.channel.rpc_jsonl` 是可复用的 JSONL 帧适配器。
`loushang.channel.host` 负责基于这些帧且使用注入端口的 stdio 宿主循环。
两个接口均不复用或包装 `loushang.coding.mode.RpcMode`。

协议具有六种帧类型：

| 帧 | 方向 | 含义 |
| --- | --- | --- |
| `operation_request` | 客户端到宿主 | 一个 `ChannelEnvelope(kind="operation")` 及客户端 `request_id`。 |
| `operation_accepted` | 宿主到客户端 | 宿主已接受请求。包含请求 ID、操作 ID 和可选的运行 ID。 |
| `event` | 宿主到客户端 | 一个 `ChannelEnvelope(kind="event")`，可选地与源请求关联。 |
| `operation_cancel_request` | 客户端到宿主 | 请求取消一个已接受的操作。 |
| `operation_cancelled` | 宿主到客户端 | 取消已被接受；完成情况仍是事件事实。 |
| `error` | 双向 | 传输或接受失败，绝不是 `WorkEvent` 的替代品。 |

`operation_accepted` 有意仅表示 ACK。完成、取消、失败、进度及交付物事实仍由 `WorkEvent` 消息表示。

## 职责归属

Channel 负责：

- JSONL 帧编码与恰好一帧的解码；
- 请求、事件及错误信封校验；
- 请求关联字段；以及
- 针对已记录的传输值进行严格 JSON 传输投影。
- 基于注入端口且仅路由标准 Channel 帧的 stdio 宿主循环。

针对由 Product 负责的旧版 JSONL 命令模式，Channel 还提供独立的 `JsonlCommandHost` 输入运行时和 `RemoteUiContext` 交互辅助器。两者均不是标准 Channel 帧或响应契约；其 Product 适配器负责分发及输出投影。

Work 负责操作、运行、事件、传递提示及领域语义。Product 负责将其输入转换为 `WorkOperation`、操作分发、事件投影、宿主策略及渲染。Coding 保留旧版 RPC 命令表、Coding 事件模式及扩展 UI 组件词汇。

适配器使用 Channel 值和编解码器、来自 `loushang.harnesswork` 的公共 Work 类型，以及来自 `loushang.foundation.json` 的严格 JSON 值。
它不得导入 AI、Agent、Harness、Coding、Method 或 TUI 的运行时包。

## 演进

帧解码器容许未知的增量字段。新的帧类型在该适配器明确支持之前一律被拒绝。这保留了既有 Channel 规则：未知的 Work 类型及载荷字段可以透传，但传输帧语法保持明确。

本批功能不宣称实现跨进程恰好一次传递、回放、订阅持久化、能力协商或交互/UI 协议。
