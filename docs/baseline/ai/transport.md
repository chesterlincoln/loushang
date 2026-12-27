# AI42 · 受信调用者能查明哪次尝试收到了响应吗

[上游依据与回环实验](../harness/transport.md) · [错误和重试](../../design/ai/15-retry.md) · [调用监控](../../design/ai/16-observation.md) · [准备输入](../../design/ai/27-input.md) · [设计](../../proposals/ai-transport.md)

2026 年 12 月 27 日。Python 基准沿用 HR24 核实的 zhnt/loushang lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，只读设计。相对 docs/internals/architecture，harness/session-model-call-closure-boundary.md 第 135–175 行及 harness/model-input-persistence-capacity-recovery.md 第 325–382、545–555 行要求逐次准备，同一次逻辑调用集中记录终局。需要更细的传输信息时由 AI 提供观察入口，不能新设独立的修订权威。未见上游要求按 HTTP 状态码判断服务端是否完成推理。

## Rust 入口

原型从 852767d1f 的 src/ai 隔离。HR24 在 d8f0baa4c 上的取证与本次使用相同 AI 源码。3c4c13611 新增工作关联，没有改变 AI 调用。行号相对 src/ai。

- invoke/mod.rs 的 Recorder 可以在发送前核查 call_id、attempt 和实际输入。在调用终局，finished 只收到整次结果、总尝试数和用量。Adapter 可以跨调用复用，不宜自己按发送顺序或正文匹配。Output 由每次 send 独占借用，调用身份已经在 SDK 内。
- invoke/runtime.rs 第 49–84、233–301、332–370 行区分准备、记录、发送与完成。开始前的预检或首次准备失败可能根本没有流。后续准备即使失败也已进入本次尝试。退避期间的计划不等于已开始。取消、超时、丢弃流和工作线程结束存在时序差，终态通知无法保证所有发送工作已退出。
- invoke/monitor.rs 第 91–128 行先更新监控状态，再尽力发送跟踪事件。Sending 可以早于最终检查。即使跟踪完整也没有逐次 HTTP 原始状态，队列还可能已满或关闭。不能要求插件从跟踪重建权威记录。
- http.rs 第 178–227、252–267 行中，本地创建客户端失败、未超时的连接失败、收到 429 或 503 都可能报告 Unavailable。连接关断或远端响应中断时也可能没有可提交输出。回环实验中两次 Unavailable 可能对应零次或两次完整接收，不能只保留一个合并错误。

## 需要补齐的证据

受信调用者需要在同一份终态通知内看到每次尝试各自的传输观察。诊断要能区分建立连接失败、明确见到响应、没有信息和自相矛盾，保留原错误与重试策略。旧适配器不具备报告能力时必须允许未知。同一个调用者应能替换为内置传输或外部适配器。实际工作还要在原采样边界保管通知，结合准备、原会话和外部回执复核。该集成不由 SDK 代为确认。
