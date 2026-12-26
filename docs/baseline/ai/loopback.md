# AI32 · 回环测试的退出

[方案](../../proposals/ai-loopback.md) · [协议矩阵](wire-matrix.md)

对照 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md。上游只提供协议职责，未规定 Rust 测试端和时限。未查上游实现、测试、示例。

AI30-I1 的 HTTP 测试把接收器放在独立线程。读写的三秒限制在建立连接后才生效。发送前失败、重试不发生或取消提前到达时，接收方可能始终在等。实测创建回环接收器后直接丢弃适配器，等待线程结束，五秒无回执，外层 timeout 退出 124。没有连接也应有明确的失败和退出。该实验只涉及 Rust 测试设施，不能归因于在线提供商。
