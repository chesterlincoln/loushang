# AI38 · 汇合流式控制事件的约束

[上游与既有反例](event-decoding.md) · [事件设计](../../proposals/ai-event-decoding.md) · [本次设计](../../proposals/control-frames.md)

对照 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 238–258 和 loushang-ai-raw-part-design-v1.md 46–66，调用中不能从无效输出制造成功。现有共同资料没有定义所有供应商的标注元数据。AI31 E1a、E1b 对这些数据的拒绝规则是 Rust 候选设计，仍缺外部评审。

在 ba3f88332 的现行入口，Messages 的 ping 检查部分结构字段，Responses 的 ping 与 annotation 归入不发片段的分支。AI36、AI37 分别用于验证在保留原行为时替换这两个协议的分派。它们并未包含 AI31 的语义收紧。若只用简化代码替换旧入口，仍会有不核对引用和错位字段的风险。反之只采用 AI31，关键分派复杂度仍高。三个方案均未正式放行。本次比较交叉场景，寻找单一可维护的组合候选，不继承任何一版通过结论。
