# AI31 · 流式协议的事件边界

[方案](../../proposals/ai-event-decoding.md) · [Responses 的身份与参数](../../design/ai/21-responses.md) · [Chat 和 Messages](../../design/ai/22-chat-messages.md) · [传输分帧](../../design/ai/24-sse.md)

lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 第 235–258 行要求一次调用只有一个不可逆终态，沉默断流不能成功，长度截断与不明失败要分开，部分用量只更新已出现字段。协议矩阵明确按三种协议接入。未查 Python 实现、测试或示例。

[Q3](../../reviews/system/static-quality.md) 在 31cac9ac4 查到 Decoder::event 与 response_event 的圈复杂度分别为 68 和 45。到 1ad127e76 两个源文件未改。这是维护风险，不据此认定已有错收。两个分支先用事件名选择可以出现的字段，再次用同一名字决定转换。有的类型还需再次匹配。新增协议事件可能漏掉一处。不能用忽略未知事件来简化。

在抽取之前对独立 AI 工程冻结 62 项 HTTP 契约及公开 tool_events 示例，新增 Messages 保活、Responses 进度和标注的合法与错层对照。回环使用现有 HTTP 接收器和合成数据，示例以自定义适配器区分临时提案和最终提案。无远程调用、执行权或使用界面。
