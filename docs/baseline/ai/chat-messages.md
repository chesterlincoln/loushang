# AI22 · Chat 与 Messages 的接入边界

上游 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md 第 3–18 行按协议划分三种生产适配器。loushang-ai-public-api-design.md 第 238–258 行规定成功、失败、中止三种排他终态及部分用量更新。loushang-ai-raw-part-design-v1.md 关于工具与文字增量的设计说明要求收敛为明确的调用和消息。上游材料不能证明跨协议终止标识和身份可混用。

Rust 6f53bbf71 的 http/decode.rs 共用一个 stop 函数，Chat 的 finish_reason 和 Messages 的 stop_reason 均可接受对方的结束标志。Chat 接收至多一个 choice，但不同帧的 choice.index 和响应 ID 未核对，可能把不同候选的文字或工具拼成一次结果。Messages 会检查块是否打开、类型是否匹配、结束前是否仍有打开的块。仍需验证非空初始 content、错误的 message_start 内容、工具空参数与截断边界。

本节点验证各自的完成、截断和工具原因不能串用。错误须在确认前暴露，保留为失败的现场，不能以最终用量、关闭标记或连接结束将错误转为成功。顺带核对 AI18 待办的 Chat 逐次缓存更新及满队列时取消第二份用量。协议映射以 Rust 对单候选、工具和授权的约定为依据，不从上游测试反推。

在 6f53bbf71 的隔离工程中复现 AI22/before.rs 的五个反例，见 red.log。Chat 接受了 end_turn，Messages 接受了 stop。Chat 中途换候选或换响应 ID 仍拼为一次成功，Messages 的 message_start.message 为字符串也未被拒绝。
