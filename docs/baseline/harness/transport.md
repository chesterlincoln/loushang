# HR24 · 客户端没有得到回复，接收端收到了几次

[准备与工作](work-handoff.md) · [准备门](../../design/harness/21-preparation-gate.md) · [本地回复](../../design/harness/32-local-reply.md)

## 实测

2026 年 12 月 27 日对照 Rust d8f0baa4c 的原始 Gate、内置 HTTP 和会话。R2/HR24-study 用隔离 SDK 和测试模块，复用合成标题任务。仅在测试构建中连接本机回环地址。对端按 Content-Length 收齐后解析 JSON，核对 POST 路径、模型和任务。拒绝连接用已绑定、未监听的套接字。每个场景重新创建会话与日志，确认原采样、调用号、尝试号及准备内容与读回原链相符。六例均未写入本地 Assistant。

| 本机接收条件 | 准备可见且已确认 | 收齐请求数 | 调用结果 |
| --- | ---: | ---: | --- |
| 首个准备确认回调中取消 | 1 | 0 | Cancelled |
| 无监听者，连接失败 | 2 | 0 | Unavailable |
| 收全后直接关闭 | 1 | 1 | OutcomeUnknown |
| 每次都返回 503 | 2 | 2 | Unavailable |
| 返回 408 | 1 | 1 | OutcomeUnknown |
| 返回 503 后第二次收全并直接关闭 | 2 | 2 | OutcomeUnknown |

first 未替换离线准备校验，编译失败。second 已适配 HTTP 请求体，取消时错误假设写者交接必然没有故障。查阅 gate.rs 第 249–272 行，确认回调保存后，记录任务还须等阻塞工作返回再解除 Interrupted。取消可发生在两者之间。修正实验只允许取消场景出现 Interrupted 或无故障，终版确实观察到 Interrupted。其余场景仍要求交接成功。完整收件数和准备数量为断言，退出类别从 run.log 人工核对。未模拟断电、远端处理、计费或真实账号。

## 判断边界

遇到 Unavailable 即使原调用号相同、两次准备均可见且已有确认，实际完整收件次数仍可能是零或二。首次重试的依据和以后接管工作的依据须分开保管。原调用内部由 AI 按契约做有限重试。任务已经结束或失联后，重开不能借用该规则继续。接收与否仍不等同于是否完成推理或产生费用。既不能从本地未提交直接断言未发送，也不能把回调启动当作对端收件。

## 设计依据与差距

hr24_owner 对照 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture。仅核设计原文。

- harness/session-model-call-closure-boundary.md 第 135–175、307–327 行和 harness/model-input-persistence-capacity-recovery.md 第 325–382、545–555 行区分发送前准备、调用内部重试和逻辑调用终局。需要逐次传输事实时应在 AI 层提供观察入口，沿用原采样的提交顺序。
- decisions/accepted/ARD-005-resume-continuation-commit.md 第 89–113、125–131 行要求保留模型外部结果未知，不自动重放。ARD-004 第 75–99 行、ARD-006 第 53–66、80–88 行另行要求当前控制权与执行准入。新授权不能替代原请求证据。

hr24_lifecycle 在同一 Rust 提交复核了 src/ai/invoke、src/ai/http.rs 和 src/harness/runtime.rs。Sending 在最后取消检查及轮询之前，通知可能丢失。Adapter 可能被多次复用，发送时未携带逐次标识。整次调用的 finished 和本地回复均无法解决这次实测中的歧义。

下一步应从 AI 层验证传输方如何报告亲见事实，区分本地未启动、收到 HTTP 响应和仍无法断定。旧适配器缺明确信息时必须保留未知。产品还须处理跨进程持久化、可信外部核实、现行权限与后续处置。仅凭状态码不能承诺安全重发。

原件见 R2/HR24-study 的 upstream.md、lifecycle.md、observation.md、run.sh 和 run.log。evidence.sha256 摘要为 97474ddf767c06a28c6b14c62d290814416d03350c8a9d829b806372ab41d580。
