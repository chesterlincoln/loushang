# AI37 · Responses 事件和工具回执

[旧契约](../../design/ai/21-responses.md) · [Q3](../../reviews/system/static-quality.md) · [设计候选](../../proposals/response-events.md)

上游 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 第 238–258 行规定流只产生一次终态。静默中断不能成功，长度截断和未知 incomplete 不同。协议职责和上游未规定的冗余回执见 [AI21](responses.md)。

在 ba3f8833202fa0e2d9ce1a5871dc7eb02fd899ad 的 src/ai/http/decode/responses.rs 中，response_event 既根据标签选允许结构，又按相同标签分派操作。新事件只改一处可能让声明字段和实际使用者脱节。Q3 的该项 CC 45。先用对照检验三种身份、重复回执、交错与终态含义，再比较私有事件分派的可维护性。不会把旧范围直接升级为厂商完整支持。未依赖 AI36 候选。
