# AI24 · 流式帧、错误信号与字节限制

本次核对 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md 第 8–18 行列出三个生产协议。loushang-ai-public-api-design.md 第 238–258 行要求流只有一个终态，不能把静默断流或已报告的错误当成成功。上游公开约定不涉及具体 SSE 文本分帧规则。以下来自 Rust 的传输设计与独立故障分析。

Rust d71f85f8d 中，http/sse.rs 已支持 CR、LF、CRLF、注释和多行 data。http.rs 限制整次响应 8 MiB，要求明确的协议终态。但分帧器只读 data: 行，会漏掉独立的 event: error 和首行带 UTF-8 字节顺序标记的报文。错误后若仍有形似成功的帧，调用者可能收到错误的工具提案。长度检查依赖下一字节，且当注释分行时未按整帧字节累计。[既定传输约束](../../design/ai/03-transport.md)要求单帧 1 MiB。需验证分包不影响判定，协议事件名与正文冲突不能制造成功。接收方不根据服务器给出的重连字段自动重发。

在独立工程验证 d71f85f8d 的 SSE 实现与 AI22-I1 解码器组合。三项故障均曾错误返回成功工具调用，见 AI24/before.rs 与 red.log。使用的模型名只用于本地路由，消息由 TCP 回环注入。
