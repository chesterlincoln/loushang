# AI24 · 在中断或损坏的事件流中保留可信结果

[基线](../../baseline/ai/sse.md) · [帧和计数规则](../../proposals/ai-sse.md) · [回环与可控分块](../../../src/ai/http/tests/frames.rs) · [评审记录](../../reviews/ai/24-sse.md)

运行 `cargo run --frozen --example interrupted_stream`。该[本地示例](../../../examples/interrupted_stream.rs)模拟已收到正文和用量、之后传输报告协议错误。next 结束只表示没有更多事件，必须用 finish 取得最终结果。Protocol 或 Limit 后丢弃预览和工具提案，检查 monitor 的已发布用量。不要据此自动重试。参见[重试规则](15-retry.md)。

## 兼容性与资源

只在读取开始时跳过一次 UTF-8 BOM。接受 CR、LF、CRLF 以及多行 data。注释和空心跳不会产生调用进展。默认事件和 message 由载荷决定类型。Responses、Messages 有具体事件名时必须与载荷匹配。Chat 需要无名或通用消息。重复标签、错误、未知或矛盾的标签、静默断流都会失败。对于此前依赖忽略厂商自定义事件名的服务，应改用约定名称或可信适配器。

单帧最多 1 MiB，非空行与元数据一起计数，行末统一算一个字节。每次传输最多消费 8 MiB，流式按原始字节算到终态。分帧器对每个网络块只解码预算内的前缀。先到的合法终态或错误在该位置生效，即使同一块还有尾随字节。若尚需越界字节且已经收到该字节，返回 Limit。完整非流式响应仍需整份处于预算内。此限制不代替调用期限与工具参数限制。
