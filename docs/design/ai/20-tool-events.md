# AI20 · 辨认并行工具提案

[上游依据](../../baseline/ai/tool-events.md) · [黑盒契约](../../proposals/ai-tool-events.md) · [评审和验证](../../reviews/ai/20-tool-events.md) · [完整示例](../../../examples/tool_events.rs)

运行 `cargo run --frozen --example tool_events`。本地适配器按 7、2 的顺序提出两次读取，先补 2 再补 7。它不会读取文件。使用真实模型时应按界面权限显示 ID、名称和参数。不要将 Event 的 Debug 输出写入共享日志。

1. 收到 Event::ToolStarted 时，在这一次流中按 index 记下 id 与 name。索引可以不连续。ToolFragment 的 index 用于查找该条候选记录。片段可能与正文、图片和推理交错，不能据此判断参数已经完整。
2. 即使事件已耗尽，也要等待 ReplyStream::finish。也可以只调用 finish 自动排空。取消、失败或 Stop::Length 均不得从增量中还原可执行提案。
3. 成功且 Stop::ToolUse 时，仅使用 Reply.calls。该列表按索引升序排列。按 id 对应此前的候选，不要按出现顺序或数组下标猜测。此时仅确认名称、参数和结构，另外需要宿主授权。ID 不代表跨请求幂等键。

## 工程约束

非穷尽 Event 新增 ToolStarted。上层可继续忽略未关心的事件。每次尝试根据预检通过的工具和 ToolChoice 构造允许集合，不复制验证器。装配器在发布身份前验证名称、ID 和索引。过去有些非法身份直到结束才报错，截断还可能掩盖它们。现在会在发现时返回 Protocol。既有大小、分块数和每批 128 项限制先检查，超限返回 Limit。失败后适配器继续发送也不会再发布事件。成功确认仍由 SDK 对整批参数按工具定义验证。厂商自身的标识与终帧一致性由各协议接入层负责。
