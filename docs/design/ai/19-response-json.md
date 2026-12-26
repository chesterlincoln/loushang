# AI 19 · 安全接收工具参数与结构化报告

[依据与反例](../../baseline/ai/response-json.md) · [规则和取舍](../../proposals/ai-response-json.md) · [两轮评审](../../reviews/ai/19-response-json.md)

## 使用

运行 `cargo run --frozen --example structured`。该[离线示例](../../../examples/structured.rs)用同一份 Schema 接收两种报告。第一份明确回答检查失败，第二份对同一字段给出两个值。调用者应将后者记作无法核实。即使拿到格式合格的肯定结论，也应独立核对产物。

普通文字保留原样。需要 JSON 时调用 complete_structured，仅读取成功返回的 value。流中 ToolFragment 可能只是参数的一部分，不能据此操作。使用 stream 时等待 finish，使用 complete 时等待返回。只把成功且 Stop::ToolUse 的 Reply.calls 整批交给后续审批。任一参数无效将拒绝整批。Length 不返回工具调用。

| 读取内容 | 深度，含根 | 值数，含容器，不含键 | 语法或重名错误 |
| --- | ---: | ---: | --- |
| 完整 HTTP 响应或单个 SSE JSON 载荷，含忽略字段 | 96 | 131,072 | Protocol |
| 各工具的完整参数 | 64 | 每批合计 65,536 | Protocol |
| 结构化报告正文 | 64 | 65,536 | InvalidOutput |

以上限额叠加既有的字节和分块上限。SSE 各载荷分别计数，片段拼接后的参数另计。读到新值起始字符且余额不足即报 Limit，缺值按语法错误处理。结构化截断仍为 Truncated。重复字段、过深或过密的对象可能曾被接收，迁移时应修正数据源，不能依赖覆盖顺序。回填历史时还需通过整份新请求的限制。

## 实现与边界

src/ai/response_json.rs 内的私有 Parser 按对象检查解码后的键。serde_json 读取一个字符串或标量，容器递归受限。相同字段可在不同对象出现。数值遵循使用方构建的 serde_json 语义，未承诺任意精度计算。内置 HTTP 在协议分派前检查外层，装配器在参数或结构化结果的 Schema 校验前重新检查内层。SDK 无法发现第三方 Adapter 在提交前自行解析、覆盖或重编码时丢失的重复字段，该入口应自行校验原始字节。
