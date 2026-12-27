# AI30 · 账号切换与三协议的真实边界

[提案](../../proposals/ai-wire-matrix.md) · [出站](../../design/ai/23-outbound.md) · [账号](../../design/ai/25-request-headers.md) · [输入校验](../../design/ai/29-roundtrip.md)

lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的[协议矩阵](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md)只在 AI 层注册 Chat、Responses 和 Messages 三个协议。按登记的模型路由复用适配器，准备、逐次记录与调用终局分开，认证留在模型可见内容之外。未查 Python 实现、测试和示例。此依据不能证明某个远端账号的实际权限或某个模型在线支持的全部组合。

AI23 使用本机接收器检查了目录路由，AI25 覆盖账号和关联号及重试，AI26 覆盖同名换址及摘录。当前问题是同一模型、同一地址、两个账号交错时，仅对照 Model 或 Prepared 能否证明当事人身份。二者都不含账号凭证，因此不能。审计 F09 的历史迁移仍须由可信宿主独立核权。公开调用者需知道差异在哪一层可观察，端点、凭证、输入和历史的归属由谁维持。

在 719f65b9a 的独立 AI 工程补充交错发出的反例、受控回环的接收证据、三协议逐项清单。检查不支持的 Messages 结构化调用在记录与发送之前被拒绝，记录与传输为零。此项仍是 P01.2 的能力缺口。禁止用供应商行为的猜测放宽模型目录能力或加入模拟协议。
