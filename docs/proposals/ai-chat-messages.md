# AI22 · 单候选、块边界与终止原因

[上游与反例](../baseline/ai/chat-messages.md)。同一 SDK 的两个协议应提供相同的完成、截断和工具提案语义。只有各自的合法回执才能产生这些结果。入口和公开签名不变，严格检查过去可能被忽略的矛盾或畸形信息。

| 协议 | 普通完成 | 长度截断 | 工具提案 | 额外的流终止证据 |
| --- | --- | --- | --- | --- |
| Chat | stop | length | tool_calls | 已有合法 finish_reason 后收到 [DONE]，可以在两者之间补用量 |
| Messages | end_turn、stop_sequence | max_tokens | tool_use | 唯一 message_start、所有内容块已关闭、仅一次有合法 stop_reason 的 message_delta、最后 message_stop |

- Chat 单候选，出现 choice.index 时必须是整数 0，每帧只能含一个候选或是有用量的空候选数组。响应 id 可省略，声明时非空、无控制字符且整次一致。候选角色若有只接受 assistant；显式错误、拒答以及旧 function_call 字段不可当作普通成功。工具类型若有须为 function，工具名和 ID 不能在已开始的索引重复声明。并行工具顺序以工具索引为准，选择索引独立。
- Messages 的 message 必须是对象。初始 content 可以省略或为空数组，不能静默忽略非空内容。若有 type、role、id 必须合法，起始时不得已结束或夹带错误。各内容块按索引打开一次并匹配增量，禁止重复打开或错类型追加。闭合空工具参数按空对象收敛，只有满足工具 Schema 且整批成功才能提交。截断不交付工具。完整正文和流式正文都必须保留文字，文本类块不可缺少对应字符串。
- 协议不一致时返回 Protocol，不能自动重试或提交工具。已有的字节、时间及队列限制优先。参数片段仅暂存；用户可通过 finish 终态区分失败和长度截断。取消时监视器和记录器只保留已发布用量。AI18 的回归需要验证 Chat 输入分摊修正的两次公开事件和满队列取消。

完整与流式路径按具体层级检查响应、候选、消息、块、工具与增量中的错误和拒答。已知的消息、候选、调用、块、用量和终止字段不能错置。工具的原始 input 对象只作为业务参数，不按协议层检查内部同名字段。Messages 不重放签名与脱敏推理，收到 signature_delta 或 redacted_thinking 时只验证其承载字符串，不把它们混入正文。该约束也适用于空块，正文不得用报错字段替代。

## D2 结构检查范围

用量与已识别的计数明细对象（输入、输出、缓存创建）也必须检查拒答、错误和错位协议字段。损坏的整个用量块不得发布或覆盖之前已发布的计数。该规则同样适用于 Responses 的共用用量入口。Messages 的 text、thinking、signature、data 和 partial_json 只能出现在对应的块或增量，message_delta.delta 只能给出合法停止信息，禁止夹带未发布的正文。只有协议定义的数据层做检查，工具 input 或 arguments 的业务内容按工具参数规则处理。非协议扩展字段不自动充当工具或结束标志。

## D3 可识别的用量字段

三协议的 usage 只按当前协议与字段所在层接受非空计数。Chat 用 prompt_tokens、completion_tokens，Responses 用 input_tokens、output_tokens。对应的输入明细只从 cached_tokens 读缓存命中，输出明细只从 reasoning_tokens 读推理。两者均接受 total_tokens、prompt_cache_hit_tokens，命中信息必须一致。Messages 按 input_tokens、output_tokens、cache_read_input_tokens、cache_creation_input_tokens 取值，cache_creation 下允许 ephemeral_5m_input_tokens 与 ephemeral_1h_input_tokens 明细，不据此推算缺失总数。这些识别出的计数和明细在 Chat 和 Messages 协议对象中不得跨层或跨协议使用。null 表示缺失，未列的扩展如音频细分不参与计算。此处对 Responses 只改变其共用 usage 入口，不改 AI21 的事件结构。工具业务参数可以包含完全相同的键。

## D4 身份字段

Chat 和 Messages 在已识别的协议层同时检查 id、name、role、index 和 type。Chat 的 id 仅在响应和工具，name 仅在 function，role 仅在消息，index 在候选和工具，type 仅在工具。Messages 的 id 仅在消息及工具块，name 仅在工具块，role 仅在消息，index 在内容块的三类事件，type 标识消息、事件、块或内容增量，不能把内容增量的 type 放在结束原因旁。约束覆盖非空已知字段。未识别的厂商元数据不作协议字段推断，业务参数仍豁免。同一响应只消费至第一个合法协议结束标志，连接尾部不是第二个回执。
