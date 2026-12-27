# AI21 · 接收 Responses 的回复和工具提案

[现状与反例](../../baseline/ai/responses.md) · [协议取舍](../../proposals/ai-responses.md) · [评审与复验](../../reviews/ai/21-responses.md)

## 调用方

运行 `cargo run --frozen --example response_receipt`。该[示例](../../../examples/response_receipt.rs)以本地 Adapter 模拟同一段预览的四个结果，不连接厂商。真实调用仍使用相同的 stream、finish 或 complete。普通完整响应和流式终帧交给同一解码入口。示例在失败前独立发布了用量，真实服务若只在冲突终帧附带用量，该帧被拒绝时用量可能尚未发布。

| 结果 | 使用者可依赖的事实 |
| --- | --- |
| Complete | SDK 收到完整回复。实际工作结论还需要独立核验 |
| ToolUse | 仅将成功回执中的 Reply.calls 整批交给审批，不执行增量片段 |
| Length | 保留预览和已接收用量，空调用列表。结构化入口报 Truncated |
| Protocol | 有冲突、拒答、未知输出或协议不完整。丢弃候选，不自动重试。已接收用量不能证明成功 |

## 兼容性与迁移

- 兼容只送增量和明确完成标志的服务，也支持只在最终 output 中提供完整结果。output_index 绑定输出项，item_id 对应其 id，call_id 独立用于工具配对。终帧若有 output，数组位置必须与已有索引对应，不能将稀疏索引重新编号。
- 工具参数增量、参数结束、条目结束和终帧的完整参数原文必须一致，包括空白。相同回执只交付一次。已有提案不得在最终数组中消失或增加。若开始后未收到单独的参数结束标识，明确完成仍须通过整批 JSON 与 Schema 校验。
- 无索引文字每个通道只能表示一个块。没有同类输出项时可以只发文字增量和成功终态。若另外提供了同类输出项，则必须唯一，且用结束或最终快照确认同一块。请为多块消息提供索引，不要混用简版增量。若没有对应索引或快照，推理和摘要按到达顺序汇入 Reply.reasoning。有对应条目时按条目内先摘要、后推理的顺序核对。
- 事件外层不得夹带 status 和 incomplete_details。created、queued、in_progress 只能传元数据，内部响应也不得包含非空 incomplete_details。queued 和 in_progress 都表示尚未结束，允许两者交替，不以此判断排队先后。output 缺省或为空。拒绝错误、错置结构、未识别事件、改变状态和改变已展示的文本顺序。支持结果种类为 message、reasoning 和 function_call。不会把不支持的输出降为普通成功。服务若曾依赖静默跳过这些内容，需调整传输或换用能表达这些能力的适配器。

## 内部结构

src/ai/http/decode/responses.rs 每次传输独立持有状态。用索引表检查种类、身份和单项终态，分开保存正文、摘要和推理块，并将按索引还原的内容与已发出的文字顺序核对。参数借用协议层已有的分片缓存。终态校验在发布结束之前完成。内存和处理时间受既有的帧、整次响应字节数和分块数限制。对完整回复与流的验证使用本地隔离 HTTP 服务，未证明任一路线的线上兼容性。

## 交错事件与整批确认

[事件分派](../../../src/ai/http/decode/responses/events.rs)按完整标签识别操作及阶段。条目和内容块接受 added 或 done，文字和参数接受 delta 或 done。摘要块只接收 summary_text，一般内容块只接收 output_text 或 reasoning_text。条目可只用内部 id 登记身份。若同时给出外层 item_id，两者必须相同。已登记的身份若在增量或完成回执中发生冲突，当帧即报 Protocol，之后的正文和参数不得继续发布。

例如先打开第 1、0 项，再按 1、0、1、0 的顺序观察四段参数，finish 确认后按 0、1 的顺序交付。即使第 0 项已结束，只要第 1 项的参数回执多一个空格，或终帧换了它的值，两项都要丢弃。参见[交错回归](../../../src/ai/http/tests/interleaved.rs)和[设计依据](../../proposals/response-events.md)。

## 保活、进度与正文标注

按[控制帧规则](24-sse.md)检查外层。这三类事件还允许 response_id，首次给出的有效身份绑定整次响应，此后须与其他事件和内部响应的 id 一致。它们不产生公开事件，不交付标注内容。

- 进度事件允许 response 对象。内部 status 可省略、为 null、queued 或 in_progress。output 只能省略或为空数组，显式 null 无效。text 和 reasoning 非空时只接受配置对象。支持 input、usage 和其他不与已知结果字段冲突的请求设置，不据此累计用量。禁止夹带 delta、output_text、reasoning_text、summary_text、call_id 等结果字段。
- response.output_text.annotation.added 允许 annotation、annotation_index、output_index、content_index 和 item_id。省略 content_index 时引用第 0 块。三个索引一旦提供就必须是无符号 32 位整数，显式 null 无效。annotation_index 不要求连续或唯一。
- 标注只能引用本次已建立的正文，允许引用已关闭的块，不能引用推理、工具或未来的正文。若给出 item_id，须提供 output_index，且该字符串 ID 必须已经登记在同一位置。标注不分配 ID。简版正文尚未绑定时可省略输出索引，条目完成回执将它绑定后须使用确认的索引。

旧网关若依赖跳过无效标注，请先发送可核对的正文和相应身份，或停发无法匹配的标注。详见[标注和进度校验](../../../src/ai/http/decode/responses/metadata.rs)及[归属用例](../../../src/ai/http/tests/responses.rs)。
