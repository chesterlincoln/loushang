# AI22 · Chat 和 Messages 的结束与候选工具

[基线与反例](../../baseline/ai/chat-messages.md) · [字段和时序](../../proposals/ai-chat-messages.md) · [评审记录](../../reviews/ai/22-chat-messages.md) · [回环用例](../../../src/ai/http/tests/chat_messages.rs)

## 使用者

运行 `cargo run --frozen --example stop_reason`。该[示例](../../../examples/stop_reason.rs)在本地模拟事件，展示取回完整回答、重新安排预算、提交工具审批和丢弃失败候选的时机。使用内置传输时，去掉示例的 Local 适配器并按[认证指南](07-auth.md)选择模型和凭证。

| finish 或 complete | Chat | Messages | 调用者处理 |
| --- | --- | --- | --- |
| Complete | stop | end_turn、stop_sequence | 取正文，再核实工作结果 |
| Length | length | max_tokens | 可展示部分正文，调用列表为空 |
| ToolUse | tool_calls | tool_use | 只将完整 Reply.calls 送交授权流程 |
| Protocol | 缺少流结束标记、候选冲突等 | 块未闭合、消息终态不全等 | 丢弃临时提案，不自动重试 |

上表适用于普通回复。[结构化调用](19-response-json.md)遇到长度截断时返回 CallError::Truncated，不能读取部分 JSON。

流式 Chat 需要结束原因和后续 [DONE]，Messages 需要合法 message_delta 和后续 message_stop。完整回复直接核对结束原因。收到 ToolStarted 和 ToolFragment 均不能执行工具。已发布[用量](18-usage.md)是累计值，后来的缓存信息可能修正输入。非法计数和错层计数不能覆盖旧值。取消发生在排队中的用量发布之前时，[观察者](16-observation.md)与完成记录均保留上一个值。

## 实现和兼容性

解码器按调用维护候选、工具及块状态。Chat 只接受单候选，若传索引必须为零，若传响应 ID 则整次一致。Messages 以索引识别打开的内容块，允许多个块交错，文字按到达顺序追加，推理单列。空工具输入按空对象校验。索引重复、身份字段错位或不相容的结束标识返回协议错误。调用方若曾依赖跨协议别名或忽略冲突，须修正适配器。

协议字段仅在对应层检查。工具参数归调用者的 Schema 约束。公共组装器在终态之前继续管理所有候选，收到截断时放弃未完成参数。共用用量入口还校验 Responses 的计数层级，其他 Responses 状态归[独立规则](21-responses.md)处理。回环覆盖受控 HTTP 字节和断流，在线路由兼容性另行验收。

## Messages 的流式顺序

每次调用只接受一个 message_start。正文、思考和工具块可同时打开。content_block_delta 依索引追加到相应类型的块，工具参数片段按该工具自己的接收顺序拼接。签名增量只属于思考块，签名和隐藏推理均不进入公开文字。content_block_stop 关闭块后该索引不可重用。保活 ping 仅接受[共用控制帧字段](24-sse.md)，不接受非空 response_id。

所有块关闭后才能用一次 message_delta 提供停止原因和最终用量。此后不能再打开块。单独收到 message_stop 无法完成调用。即使工具 JSON 已经完整，max_tokens 仍丢弃全部提案。调用方要等 finish 返回 ToolUse，才能把整批调用交给授权方。

[协议实现](../../../src/ai/http/decode/stream/messages.rs)借用当前帧识别事件和字段，沿用调用内的打开块、已用索引和结束状态。参见[交错设计](../../proposals/message-frames.md)及[同一次流的九个可见事件](../../../src/ai/http/tests/interleaved.rs)。
