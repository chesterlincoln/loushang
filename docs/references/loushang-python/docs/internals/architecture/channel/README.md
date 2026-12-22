# Loushang Channel 架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/channel/README.md)

## 适用范围

`loushang.channel` 负责客户端、宿主、SDK、RPC 接口及未来 WebUI/AppUI 适配器使用的边界协议基础构件。

该实现定义端点和信封类型，用于跨边界承载 `loushang.harnesswork.WorkOperation`、`loushang.harnesswork.WorkEvent` 及投影后的 `loushang.harness.events.RuntimeEventView`，并为无界面的客户端提供有意保持狭窄的 JSONL 分帧适配器。

## 当前包接口

当前代码包：

```text
src/loushang/channel/
  __init__.py
  adapters/
    harnesswork.py
    runtime_events.py
  host.py
  json_codec.py
  rpc_jsonl.py
  types.py
```

当前公共类型：

- `ChannelEndpoint`
- `ChannelEnvelope`
- `ChannelEnvelopeKind`
- `ChannelPayload`

当前公共编解码辅助函数：

- `channel_envelope_to_json`
- `channel_envelope_from_json`

`rpc_jsonl` 接口提供：

- `ChannelOperationRequest`，用于提交带关联信息的操作；
- `ChannelOperationAccepted`，用于最小的接受确认（ACK）；
- `ChannelEventDelivery`，用于传递带关联信息的 `WorkEvent` 或 `RuntimeEventView`；
- `ChannelError`，表示传输或接受失败；
- 严格的 `encode_rpc_jsonl_frame` / `decode_rpc_jsonl_frame` 辅助函数，仅负责单帧 JSONL 编码。

可复用的 Product 宿主生命周期、严格 JSON 投影、由 Product 负责的 JSONL 命令输入、stdout 保护及远程 UI 关联属于 `loushang.harness.host`。Channel 在需要时使用这些底层机制，但不负责或重新导出它们。

`ChannelEnvelope` 接受两种信封类别与三种载荷类别：

- `kind="operation"` 携带一个 `WorkOperation`
- `kind="event"` 携带一个 `WorkEvent` 或 `RuntimeEventView`

`WorkEvent` 仍然是规范化的工作及审计事件契约。`RuntimeEventView` 是由 Product 选定的、具备传输安全性的临时 Host/Session 事实视图。它保留源事件 ID、流、序号、时间戳和来源引用，同时仅承载事件类型、视图名称、传递提示、关联 ID 和严格 JSON 载荷。

两种事件类别有意保持独立。Work 事件 JSON 保留当前传输格式。运行时视图在事件载荷内使用 `event_family: "runtime"`，因此解码器可以重建视图而不将其解释为 Work 事件。这是在现有 Work 通道基础上的增量扩展。

`json_codec.py` 将信封转换为与 JSON 兼容的 Python 字典，并支持逆向转换。`rpc_jsonl.py` 每次将一个信封映射至一个 JSONL 帧。它没有 socket、HTTP 服务或 Product 命令表。`host.py` 为注入的 `ChannelHostPort` 提供标准 stdio JSONL 循环：Product 端口接受一个 `WorkOperation`，发出接受确认，随后传递 `WorkEvent` 或 `RuntimeEventView` 帧。`request_id` 提供传输关联，而 `operation_id` 与 `run_id` 保留 Work 职责归属。参见 [Channel 宿主边界](channel-host-boundary.md)。

`adapters/harnesswork.py` 负责从 HarnessWork 到 Channel 的操作绑定，因此 HarnessWork 不导入自己的传输机制。`adapters/runtime_events.py` 负责可选的 Harness 运行时视图投影。Channel 根包不导入这两个适配器。

[Product 宿主运行时边界](../harness/product-host-runtime-boundary.md) 记录标准 Channel 与 Product 特有宿主共享的底层宿主生命周期。[JSONL 命令宿主边界](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/jsonl-command-host-boundary.md) 记录独立且由 Product 负责的命令输入运行时。

## 职责归属

`loushang.channel` 依赖 `loushang.harnesswork`，因为 Channel 边界承载工作操作和工作事件。它向下依赖选定的 Harness Host 机制及事件视图契约。可选的运行时事件适配器可以使用 Harness Session 投影函数；Harness 绝不导入 Channel，HarnessWork 也绝不导入 Channel。

这种依赖是有意为之：Channel 目前是类型化 Work 传输层，而非通用载荷总线。其核心负责稳定的 Work 及运行时视图的传输协议编解码器，而 `channel.adapters.harnesswork` 负责执行绑定。在第二个具体的非 Work 传输需求证实存在必要性之前，不得添加通用编解码器注册表、插件发现机制或不透明载荷协议。

包依赖方向如下：

```text
Channel -> HarnessWork -> Harness
Channel --------> Harness
```

`loushang.channel` 不得依赖：

- `loushang.agent`
- `loushang.ai`
- `loushang.coding`
- `loushang.method`
- `loushang.tui`

产品包仍负责将领域特有的输入转换为 `WorkOperation` 对象，将 `RuntimeEvent` 投影为 `RuntimeEventView`，并将 Work 事件投影为产品或 UI 状态。

## 不涉及的范围

当前 Channel 包不实现：

- HTTP、WebSocket 或进程内传输循环
- 操作分发或 WorkRun 状态机
- 能力协商
- 回放或审计存储
- UI 布局、组件、渲染或通用 UI 传输协议
- 直接控制 Agent 循环或产品 Session
- 通用 Product RPC 命令模式
- 通用载荷编解码器注册表或协商协议

能力协商及交互请求/响应契约仍是未来的工作。它们必须保持独立，不依赖旧版 Coding RPC 组件及编辑器载荷。
