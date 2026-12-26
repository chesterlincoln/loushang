# AI20 · 用户在流中辨认并行工具

基准为 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。docs/internals/architecture/ai/loushang-ai-streaming-semantics.md 第 17–66 行记录调用端对工具开始、参数增量、结束和最终事件的需求。loushang-ai-raw-part-design-v1.md 第 172–188、341–363 行区分接入层增量和装配后的完整调用。上游文档存在较早的自动补齐建议，不能据此推导出在异常结束时可确认工具。

Rust 的 src/ai/invoke/mod.rs 已有 Part::ToolStart，但 assemble.rs 不向消费者发开始通知。Event::ToolFragment 只有 index 和参数片段。最终 Reply.calls 按索引升序给出 ID 和名称，不返回原始索引。用户在流中看不到片段属于哪个工具。若服务只发送索引 2、7 或先发 7，按到达次序或数组下标匹配有误导风险。它还妨碍上层区分模型正在建议的操作与已批准的操作。

本节点检查 SDK 公开流、唯一终态、内容交错、工具身份和整批确认。在 P01.2d 继续查厂商特有的标识冲突与最后一帧一致性。P02 消费 SDK 终态后才产生执行提案，P03 授权、P07 路由和 P08 呈现各自验收。上层任何增量不能授权、触发或证明工具执行。

隔离工程包含 AI19 同版改动。原先未通过的两项反例见 AI20/before.rs、red.log。未知工具的参数先以片段发出，最后才报 Protocol。ToolChoice::None 也会收到参数片段，随后 Length 甚至掩盖了本已发生的工具身份错误。这些路径未真正执行任何工具。第一次运行独立工程时沿用了重新构建中的锁文件，未能运行测试。使用独立工程完成解析后的同版锁文件复现了上述失败。
