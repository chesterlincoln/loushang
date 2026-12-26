# AI29 · 工具结果返回后的请求预算

[提案](../../proposals/ai-roundtrip.md) · [入站](../../design/ai/19-response-json.md) · [出站](../../design/ai/12-tools.md)

以 lane/gui 的 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 为准。[公开接口](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/loushang-ai-public-api-design.md#context-and-capability-validation)要求在提供商接手前校验能力、工具定义、参数映射和批内配对。默认严格校验，修复须显式选择。上游未在这里承诺接收到的调用一定能重新送出，未规定 Rust 的具体容量。只查设计，未查 Python 源码、测试或示例。

Rust AI12、AI19 已分开保护请求和回复。审计 F12 在只有一份工具定义时，用一个含整数数组的参数复现了首轮成功而次轮超限。工具完成后，调用者需要保留已有配对及结果来核实，避免因自动重试再次执行。现有 complete 消费 Context，HTTP 离线准备还需要构造具体适配器并编码报文。独立 SDK 的调用者需要在不交出原件、不携带凭证的前提下判断已经组好的严格请求。

本节点以离线适配器计数核实首轮、次轮边界，给出调用者只读预检。不能据此推断真实工具执行次数、宿主授权、历史持久性或重新启动结果。后续 H-05 必须用独立计数工具和原会话证据复验。
