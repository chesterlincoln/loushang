# AP09 · 受管入口在任务结束时交回了什么

[受管装配基准](guarded-turn.md) · [接收端差分](../harness/transport.md) · [逐次传输](../../design/ai/42-transport.md) · [候选契约](../../proposals/terminal-forwarding.md)

2026 年 12 月 27 日，lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals 未变。architecture/subsystem.md 第 145–175 行区分应用装配与运行能力，architecture/harness/session-model-call-closure-boundary.md 第 135–175 行区分原采样、供应商重试和新工作。沿用 AP08 对服务资格、原执行者与新控制权的划分。上游未指定 Rust 的终态方法和委托形式。

Rust 0d299831e 的 src、data、Cargo 清单和锁与 R2/HR24-app 实验输入逐文件相符。两次尝试一个逻辑调用，先报告 503 再报告 200。普通入口、受管入口与两种原始记录器交叉组合。双方法记录器在受管入口只收到旧方法。离线重试成功，交互结束，关停后可重开，透明交接检查仍然失败。输入、步骤和失败见 R2/HR24-app 的 source.sha256、first/main.rs、first/run.log 和 first/run.exit。

原因在 src/apphost/service/attempt.rs 第 49–69 行。Checked 接管了记录器入口，但继承的新方法默认只调用 Checked 自己的旧方法。原始对象丢失了选择入口的权力，也失去整份观察。不能将其解释为两次传输都未知。独立 AI 权限示例已转发新方法，但 examples/attempt_guard/shutdown.rs 的“已阻止新回调”容易让调用者误以为原通知也会被拒绝。

本轮解决同一交接规则在受管入口和教学示例的可观察差距。受管任务仍走 Run::start。Gate 经 Run::start_recorded 按采样登记的路径另行验证，不能从这里推断两者已装配在一起。
