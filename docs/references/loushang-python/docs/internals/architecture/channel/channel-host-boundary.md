# Channel 宿主边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/channel/channel-host-boundary.md)

## 设计决策

`loushang.channel.host` 负责标准 Channel 协议可复用的 JSONL 宿主循环。它每次读取一个标准帧，将操作接受及取消委托给注入的 Product 端口，将已接受操作与随后传递的事件关联，并写出严格 JSONL 帧。

宿主是传输协调器。它不创建会话、不解释操作类别、不投影运行时事实、不选择模型，也不导入 Product、Harness 运行时、Agent 或 AI 的包。

```text
stdin JSONL
  -> ChannelHost
  -> ChannelHostPort             Product adapter
  -> operation/session runtime

Product event projection
  -> ChannelHostPort delivery
  -> ChannelHost
  -> stdout JSONL
```

## 标准帧

现有的操作请求、操作已接受、事件和错误帧保持不变。此边界增加两个显式取消帧：

- `operation_cancel_request`：客户端请求 ID 及要取消的已接受操作 ID；
- `operation_cancelled`：确认取消已被接受。终态 Work 或 Runtime 事件仍然是完成事实的权威来源。

通过 `WorkEvent.operation_id` 将已接受的请求与之后的事件关联。对于 `RuntimeEventView`，当 Product 希望传输层将该观测结果与某个请求关联时，它会将 `correlation_id` 设为相应的操作 ID。

## 端口契约

`ChannelHostPort` 提供三项由 Product 负责的行为：

- 接受一个 `ChannelOperationRequest`，返回匹配的 `ChannelOperationAccepted` 或 `ChannelError`；
- 接受一个标准取消请求，返回匹配的取消确认或 `ChannelError`；
- 将监听器订阅到已经投影的 `ChannelEventDelivery` 或 `ChannelError` 值。

Product 负责准入、操作执行、运行生命周期、事件投影、重试策略、取消语义以及所有领域错误。宿主校验返回的关联字段，将格式错误的输入或端口契约违例转换为传输错误。

## Coding 的接入

Coding 提供一个狭窄的 `SubmitCodingTurn` 端口。它接受标准 `WorkOperation(domain="coding", kind="SubmitCodingTurn")`，校验 Coding 轮次载荷，调用 Coding Session，并将选定的运行时事件投影为 `RuntimeEventView` 值。它不将旧版 Coding RPC 的命令词汇纳入 Channel。

`--mode rpc` 仍是兼容接口。`--mode channel` 是新客户端使用的标准 Channel JSONL 入口。旧版扩展 UI 请求、Pi 特有命令、模型载荷及已渲染工具模式由 Coding 负责，直至通过独立版本管理的 API 退役机制移除。

## 排除项

该边界不增加 socket、HTTP、WebSocket、持久化订阅、发件箱及回放机制、认证、能力协商、标准化 UI 对话框或组件传输协议，或跨进程恰好一次的传递语义。Product 可以使用 `RemoteUiContext` 作为注入的交互辅助器，但它发出的映射不是标准 Channel 帧。
