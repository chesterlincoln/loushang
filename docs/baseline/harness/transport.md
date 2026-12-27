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

## 再测受信宿主的接收路径

2026 年 12 月 27 日复核 lane/gui 仍在 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，docs/internals 未变。上游 model-input-persistence-capacity-recovery.md 第 324–363 行另要求一次逻辑终局关联全部有序准备，保留终态、受限错误字段和可用用量，禁止改写准备快照。崩溃失去终局时保留未知。Rust 需分别验证通知接收、原写者持久化和重启核对。

用 AI42-I1 候选 584b303e50be6f741d9ac3bb11cc91c9d1546f133558a26bc6500c4da1224cff 复做上表实验。沿用原 Harness、Agent 和 Worker，按输入摘要核同。仅测试工程在 Recording 外包装受信记录器，原样转交两种准备方法及终态，以容量一的通道收集一次逻辑调用。逐例核对任务第一轮、原准备调用号、观察顺序、SDK 结果和接收端实际收件数。

| 场景 | 观察序列 | SDK 结果 |
| --- | --- | --- |
| 确认中取消 | Unknown | Cancelled |
| 两次拒连 | ConnectFailed、ConnectFailed | Unavailable |
| 收齐直接关闭 | Unknown | OutcomeUnknown |
| 两次 503 | HttpStatus(503)、HttpStatus(503) | Unavailable |
| 408 | HttpStatus(408) | OutcomeUnknown |
| 503 后收齐直接关闭 | HttpStatus(503)、Unknown | OutcomeUnknown |

确认中取消仍出现 Interrupted，观察和准备写者交接互不替代。相同 Unknown 对应零次或一次完整收件。实验通道只适用于一次绑定，无法直接拿到 Authority 分配的 Site。若完全依赖发送前的准备查找身份，就会遗漏已绑定但首次准备失败的情形。若在终态回调借用 Gate 写者，阻塞写入或等待者消失时会与通知相互等待。

hr24_observer 对照 Rust 3c4c13611 的 runtime.rs、model_input/gate.rs 与 agent/drive.rs。受理重放不绑定，绑定后可能未进 AI，工具后续重新绑定。模型回复后还有 Agent 预算、会话提交与发布，整次运行报告不能替代每次采样的终态。原 Gate 的 Attempt 未实现终态回调。保管端必须能保留没有通知的绑定，不能只遍历已到达的通知。

实验和静态核查见 R2/HR24-probe 的 consumer.md、probe.py、wrap.rs、run.sh、run.log、public.err 和 input.sha256。evidence.sha256 的 SHA-256 为 90ce00aa50a1b926e8241fafecf33763f8349f5c7ad3f9562273e6c0f6383909。该实验没有运行正式接收机制或跨进程恢复。

### 受管 AppHost 差分

hr24_app_probe 在同一 AI42-I1 源码下实测 App::open 和 App::open_guarded。离线适配器用同一调用重试，先报告 503，后报告 200，各次均到达准备回调。只实现旧方法的记录器在两个入口都收到一次旧通知。实现两种方法的记录器在普通入口收到完整序列，在受管入口只收到旧方法，丢失整份切片。四组均完成任务、关停并重开会话，透明转发断言仍失败。src/apphost/service/attempt.rs 的 Checked 只覆盖旧方法，受管任务走 Run::start，该路径没有接入 Gate。

R2/HR24-app 的 evidence.sha256 摘要为 0314bf542a5254907d3114039ace1c81311764c93147a71d6568e792fc7fe76c。first/run.exit 为 1。受管入口后续须重验完整转发、授权与撤权，未收到切片不能视作收到两个 Unknown。未使用实际模型服务。
