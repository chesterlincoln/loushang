# AI36 · Messages 流事件的协议职责

[历史契约](../../design/ai/22-chat-messages.md) · [静态问题 Q3](../../reviews/system/static-quality.md) · [设计候选](../../proposals/message-frames.md)

上游 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。docs/internals/architecture/ai/loushang-ai-raw-part-design-v1.md 第 46–66 行将提供商适配、内部片段与公开观察分开。core-provider-adapter-contract-matrix.md 第 3–18 行给出各适配器分工。公开调用终态沿用 [AI22 依据](chat-messages.md)。这些资料未规定 Rust 私有事件类型、厂商线上所有字段或未知字段的通用策略。

在 ba3f8833202fa0e2d9ce1a5871dc7eb02fd899ad，src/ai/http/decode.rs 的 event 既接收公共帧，又按 Messages 事件种类选择字段，再按同一标签推进块和结束状态。增量也有两处分派。Q3 旧扫描 CC 为 68。本轮核对同一函数是否改变，并从公开 SDK 核实消费者依赖的结果。历史数字不证明已经有误收或误拒的产品缺陷。

本次仅看公共帧入口和 Messages 流内的状态转换。普通回复、公共用量、工具组装和校验按现有规则。Responses 另有一套身份与收尾逻辑，不能以本轮证明已整理。无需修改工具的公开定义、重试次数或终端 UI。
