# 42 · 看清每次模型调用的传输结果

同一次调用先连不上、再收到 HTTP 503，最后只返回一次 Unavailable。宿主可以从受信记录器读出两条不同的观察，分别核对网络和服务记录。运行 `cargo run --frozen --example transport` 对照[两种离线适配器](../../../examples/transport.rs)。示例为每次调用分配独立的单格通道，丢失通知会报错。独立消费时只需 AI SDK 和示例所用的 serde_json、async-trait、Tokio。Tokio 的 test-util 仅供虚拟时间测试使用。

## 接收和迁移

- 在 `CallOptions.recorder` 上实现 `Recorder::finished_with_transport`。回调同步执行，应快速返回，不能等待存储或重发请求。用 `Outcome.call_id` 区分并发调用。切片只在回调期间有效。需要保留时把身份、终态和观察一起交给受信的有界接收端。未收到、队列已满或保管失败都要留作待核实。
- `Outcome` 结构不变。默认实现转交一次旧 `finished`。覆盖后由新方法负责全部终态处理，SDK 不再另调旧方法。[权限包装器](../../../examples/attempt_guard/permit.rs)显式转发给原记录器，即使新借用已经关闭。只转交旧方法的包装器会丢失新增参数。遇到同名 trait 方法可写 `Recorder::finished_with_transport(recorder, outcome, attempts)`。
- 自定义适配器可在 `send` 里调用 `out.report_transport(fact)`，SDK 绑定当前调用及尝试号。原适配器可继续保持静默。若已有同名扩展，固有方法会优先匹配，原扩展改用 `MyExtension::report_transport(out, fact)` 等限定写法。
- `Transport` 为非穷尽枚举，消费时给未来值留出待核实分支。无报告为 Unknown，非 HTTP 响应为 Response。相同报告合并。不同报告、显式上报 Unknown 或 Conflict、状态码超出 100–999 都永久标 Conflict。不得选择有利的一条。

## 观察的边界

[内置 HTTP](../../../src/ai/http.rs) 在 send 内构建请求失败时记 LocalFailure。只有执行请求后传输库明确报告连接建立失败且未超时才记 ConnectFailed。收到响应头立即记 HttpStatus，保留原错误映射。即使正文损坏、断流或取消，也不撤销已记录的状态码。其他未确认情况不补报。报告没有正文、地址、请求头、密钥或供应商错误。第三方适配器能误报，须独立确认来源和请求关联。任何观察均不能证明完整收件、执行或计费，也不授权重放。

[调用运行时](../../../src/ai/invoke/runtime.rs)为每次调用按预检批准的上限分配 1–3 个槽。切片长度等于 `outcome.attempts`，第 n 次对应下标 n−1。首次准备或预检失败未建流时无终态通知。退避中取消不增加次数，已进入的后续准备或记录失败仍占一个 Unknown。变更上限时须一起复查预检、索引、监控和边界测试。[重试条件](15-retry.md)独立于传输观察。

确认或丢弃流时，[观察表](../../../src/ai/invoke/transport.rs)在锁内一次取走全部槽，释放锁后发布 Finished，按[终局快照](16-observation.md)截取并通知。丢弃时工作线程可能还在执行，只有封存前写入的报告可见，迟到报告无效。不能凭 Unknown 推断未发送。完整进程丢失或调用者未交接时，不保证有记录。

本节仅覆盖 AI 进程内回调。AppHost 的 Checked 和 Harness 的 Gate 尚须按 [HR24](../../baseline/harness/transport.md) 核实保管、撤权、恢复和查询。[决策与验收条件](../../proposals/ai-transport.md) · [验证记录](../../reviews/ai/transport.md)
