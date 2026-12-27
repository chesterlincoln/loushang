# AI32 · 回环测试的退出

[方案](../../proposals/ai-loopback.md) · [协议矩阵](wire-matrix.md)

AI32-D3 核对 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f` 的 [协议矩阵](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/ai/core-provider-adapter-contract-matrix.md)，该文件无本地改动。三种协议共用按次准备、同一调用身份和唯一终局的语义。上游未规定 Rust 测试端和时限。未查上游实现、测试、示例。

以 AI30 合入提交 `35635e5d4f3f111ef1570169e3700d26aeddaa71` 重建独立 SDK。保留 [W1–4](../../proposals/ai-wire-matrix.md) 的共享请求头检查、三协议报文和公开预览示例。测试维护者需要区分客户端未发送、请求截断、响应中断和主动取消，并能等到接收方退出。

- `src/ai/http/tests.rs` 的普通接收线程在建立连接后才限制单次读写。创建接收器、丢弃适配器后等待线程，五秒无回执，外层 `timeout` 退出 124。取消样本的等待连接同样没有期限。
- `src/ai/http/tests/request_headers.rs` 的账号交错有十秒上限，已交给阻塞线程的读写仍能继续。账号重试只在调用完成后给接收结果限时，排空 trace 时可能一直等。
- `src/ai/http/tests/retry.rs` 的原始回复端直接按声明长度分配。仅声明 16 MiB 加一字节，旧接收器仍等待正文，一秒探针报错，测试退出 101。

以上缺口均限 Rust 私有测试。实际服务的等待、计费、权限与撤销仍需单独验证。
