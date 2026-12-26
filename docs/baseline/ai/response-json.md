# AI19 · 工具调用与结构化回复的 JSON 歧义

lane/gui@0ab5bc1c26d9 的 docs/internals/architecture/ai/loushang-ai-raw-part-design-v1.md 第 172–188、341–361 行把工具调用参数的收敛交给装配器。loushang-ai-public-api-design.md 的 Stream Contract 要求同一流有唯一终态，静默结束不算成功。Rust R2 的用户审批和独立核验要求操作对象清晰。未从上游材料确认重复键有合法的取舍约定，此处由 Rust 对不可信响应独立设计。

4cd3b8ba0 的 src/ai/invoke/assemble.rs 依据索引装配工具输入，解析为 Value 后检查 JSON Schema。结构化回复也先转 Value 再验证。src/ai/http.rs 的完整响应和 src/ai/http/decode.rs 的 SSE 载荷分别用 serde_json 解码，Messages 的 input 对象还会重新序列化进入工具参数。需要在每次从原始 JSON 转为 Value 时核查重复字段，包括解码后重名的键和嵌套对象。只在 schema 前验证最终对象可能已经丢失原始歧义。

本节点独立检查完整与分块 JSON 对象的一致含义，对普通文本不猜测结构。核对截断时没有可执行调用、同一批次多个工具中只要一个有歧义就整体失败、结构化错误和外层协议错误的分类。输入侧 AI12 的限额及重复字段处理是另一道边界。上层不应执行尚未确认的 ToolFragment。跨轮预算、工具幂等、写入和审批由 P02 等实际消费端验证。

## 独立反例

基准 4cd3b8ba0。AI19/first.rs 将原始键与使用 Unicode 转义的同名键分成 3 字节的片段提交，工具调用被错误接受。结构化用例起初误用了不支持结构化回答的 lab 目录，因此得到 Unsupported，不能据此评价 JSON 处理。保留 first.log 并把合成模型的 structuredOutput 设为 true。AI19/before.rs 与 red.log 核实此时工具参数及结构化数组内部对象的重复字段都被接受。两者均应在确认之前拒绝。
