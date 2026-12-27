# HR15 · 接管前先核对排队输入

2026-12-27 核实 zhnt/loushang 的 lane/gui 工作树 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。docs/internals/architecture/harness/application-input-runtime-boundary.md 第 14–40 行把排队、唯一提交和投影分开，遗漏回执时可从记录核对。未发现这份公开协议规定如何把本地队列和恢复写入一起校验。以下是 Rust 侧的独立选择。未使用上游测试、示例或实现。

在 rust/main 的 186ba9619，读者先选择仍在运行的会话，原写者随后接收一条补充并退出。队列推进没有改会话日志。老的 prepare_resume → resume → inputs → verify_prefix 会先写入中断，已知前缀还合法。此时才发现未确认的追加，即使立刻放弃写权也无法还原刚才的历史。[HR14 的离线下游试验](../../reviews/harness/input-delivery.md)说明单靠交付时检查不够。目标是让正式的 Harness 在接管时就能拒绝这种变化，保留宿主核对追加记录和撤回结果的机会。

参见[接管契约](../../proposals/input-resume.md)和[正式用法](../../design/harness/11-queue.md)。
