# AI21 · Responses 流的身份、参数与终态

上游 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md 第 13、49 行将 Responses 归为独立协议。loushang-ai-public-api-design.md 第 238–258 行明确终态唯一且不可逆，长度受限允许截断，不能识别的 incomplete 为协议错误。loushang-ai-raw-part-design-v1.md 第 341–363 行描述增量装配。上述材料未规定所有厂商的冗余回执形式。以下风险及取舍由 Rust 根据用户审批的要求提出。

Rust dd8de1490 的 src/ai/http/decode.rs 使用 output_index 分配片段，call_id 用于工具结果配对。已有 arguments.done 对增量文本一致性的检查。但下列待验证缺口影响上层是否能依赖结果。

- 顶层事件名与内层 status 不一致，或成功终态内嵌 error 时是否仍报成功。
- 增量的 item_id、output_item.done 声明的调用、终态 output 数组是否与开始时的工具一致。相同索引发生冲突时不能把错误对象交给审批。
- 仅末帧携带 output、仅有参数结束事件、正常稀疏索引、明确空输出和只提供增量的常用兼容形态是否能正确处理。对齐完整响应与流的可见文本，避免漏答、重复追加或以第二份冲突结果替换第一份。
- 不完整回复须保留接受到的有效用量，不能交付工具。接续 AI18、AI19 的待联测项，验证跨事件转义重名参数不能通过。

本节点专注一个 Responses 响应的入站行为。多次请求同行为、错误重试与连接控制沿用调用运行时。Agent、审批和历史持久化在后续各包验证。材料不引用上游 Tests 或 Examples。

基准 6f53bbf71，AI21/before.rs 与 red.log 的 5 项均复现。response.incomplete 携带 completed、内嵌错误、错配 item_id 和终帧改写参数均能得到成功的工具结果。仅末帧的正文原本应为 ready，实际为空。测试使用真实适配器和临时回环 HTTP，未访问外部服务。
