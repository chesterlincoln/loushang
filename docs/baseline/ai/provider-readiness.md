# AI33 · 选择模型时如何解释准备失败

[离线清单设计](../../proposals/provider-readiness.md) · [推理选择](../../design/ai/13-reasoning.md) · [预检](../../design/ai/29-roundtrip.md) · [出站](../../design/ai/23-outbound.md)

lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 [AI 公开设计](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/loushang-ai-public-api-design.md#model-identity)以三段身份绑定端点、协议、能力、默认值和认证声明。调用不能换端点。认证声明按模型、端点、提供商顺序整项选取。[协议矩阵](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md#production-adapters)区分协议映射、按尝试记录及实际发送。[子系统职责](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/subsystem.md#L601)把协议能力留给 AI。仅核对设计与公开协议，未见要求提供逐绑定离线报表的上游契约。此方案是 Rust 消费者验证，不推断 Python 行为或承诺两版格式互通。

Rust 基准为 359bd8f3ce3774e01ada93f24fa1d044e5f24da2。AI-02 要让用户分清哪些请求能准备、哪些明确被拒、哪些还无证据。仅凭目录会误判。例如 qwen3.7-plus 允许关闭推理，但其 Responses 绑定无法编码这一选择。同名 kimi-for-coding 的两个端点也不能合并。只看协议合计会漏掉一项消失、另一项重复的错误。

既有 tests/controls.rs 对照声明验证推理，tests/routes.rs 和 AI23 检查工具、认证与结构化。AI30 关注账号交错与回环，AI31 关注入站事件，AI32 关注接收期限。AI33 独立交叉推理选择和请求用途，给出每个绑定在两个公开检查点的结果。未引用三者候选实现或通过结论。结构化缺口、用量、终态、真实模型与账号验证、切换后的历史授权仍在 P01.2–3 和 P09，不能据此清单关闭。
