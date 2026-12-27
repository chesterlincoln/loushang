# AI24 · 在中断或损坏的事件流中保留可信结果

[基线](../../baseline/ai/sse.md) · [帧和计数规则](../../proposals/ai-sse.md) · [回环与可控分块](../../../src/ai/http/tests/frames.rs) · [评审记录](../../reviews/ai/24-sse.md)

运行 `cargo run --frozen --example interrupted_stream`。该[本地示例](../../../examples/interrupted_stream.rs)模拟已收到正文和用量、之后传输报告协议错误。next 结束只表示没有更多事件，必须用 finish 取得最终结果。Protocol 或 Limit 后丢弃预览和工具提案，检查 monitor 的已发布用量。不要据此自动重试。参见[重试规则](15-retry.md)。

## 兼容性与资源

只在读取开始时跳过一次 UTF-8 BOM。接受 CR、LF、CRLF 以及多行 data。注释和空心跳不会产生调用进展。默认事件和 message 由载荷决定类型。Responses、Messages 有具体事件名时必须与载荷匹配。Chat 需要无名或通用消息。重复标签、错误、未知或矛盾的标签、静默断流都会失败。对于此前依赖忽略厂商自定义事件名的服务，应改用约定名称或可信适配器。

单帧最多 1 MiB，非空行与元数据一起计数，行末统一算一个字节。每次传输最多消费 8 MiB，流式按原始字节算到终态。分帧器对每个网络块只解码预算内的前缀。先到的合法终态或错误在该位置生效，即使同一块还有尾随字节。若尚需越界字节且已经收到该字节，返回 Limit。完整非流式响应仍需整份处于预算内。此限制不代替调用期限与工具参数限制。

## 控制帧与迁移

[共用入口](../../../src/ai/http/decode/stream.rs)检查事件名称、JSON 和外层错误，按协议交给各自的解码器。只有 Chat 识别 [DONE]。[Messages](22-chat-messages.md) 的 ping 和 [Responses](21-responses.md) 的 ping、进度、正文标注使用更严格的[外层字段检查](../../../src/ai/http/decode/control.rs)。这项规则只适用于这些控制帧。

共用字段为 type、metadata、sequence_number 和 timestamp，协议专用字段见各自说明。其他外层键只容许 null 占位。sequence_number 和 timestamp 不检查取值或顺序。不会在 metadata、annotation、配置对象内部或工具参数中递归检查同名键。旧网关的非空扩展字段可能从原先的成功变为 Protocol。请将不需要解释的扩展信息放入 metadata，需要解释的载荷应由明确支持它的 Adapter 处理。参见[边界取舍](../../proposals/ai-event-decoding.md)、[混合流规则](../../proposals/control-frames.md)和[回归用例](../../../src/ai/http/tests/metadata.rs)。

HTTP 实体完整结束却缺少协议终帧时返回 Protocol。终帧到达前若 HTTP 实体传输损坏，可能返回 OutcomeUnknown，读取超时可能返回 Timeout。即使 next 已经返回 None，若在 finish 确认之前取消，调用也会以 Cancelled 结束。上述情况均丢弃提案，不能从预览推断远端执行结果，也不能自动重发。
