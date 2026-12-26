# HW02 · 已受理首批工作的尝试与独立检查

[提案](../../proposals/work-attempts.md) · [评审](../../reviews/harnesswork/attempts.md) · [任务 B/C](../../acceptance/product.md) · [路径 J28–35](../system/practice.md) · [职责 S07–10、S22](../system/upstream-scopes.md)

订单导出修改交给不同的人复验。第一次操作失败，随后得到一个待查版本，检查人发现错列。修正后须对新版本重查。用户需要能找回各次尝试、失败和检查的原依据，还要知道哪些记录现在已无法核实。单个报告或对话中的“通过”不能代替这些条件。先交付受信进程内的单产物、两个有序步骤、逐次取证路径，覆盖 P05.2 的一部分。

## 上游与差距

[指定 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 路径相对 docs/internals/architecture。仅核设计、公开行为与交付记录，未读 Python 测试或示例，未运行上游。

| 依据 | 已知事实与取舍 |
| --- | --- |
| harnesswork/README.md §Lifecycle And Invariants、Method Integration | Work 维护一次履约的顺序和生命周期。领域适配提供非生命周期事实。调用尝试重试要独立身份与副作用键，结束后的工作须另行受理。HW02 记录履约内的意图和已结算尝试，不发布步骤、计划或工作终局。 |
| harnesswork/key-designs/evidence-handoff.md §§1、4–5 | 文档是候选设计，区分 Work 位置、原材料可读性与领域结论。可信步骤关系须另证，不能仅采信 payload。失败后保留证据，来源忙碌、缺失和损坏含义不同。Rust 不移植 Blob 格式或建第二份仓库。 |
| goal-method-work/session-execution-recording.md §§1–2、minimum-loop-architecture.md §7 | 后续限定实现已区分原会话消息、模型输入证明和确定性检查证据，不能伪造 Transcript 消息。HW02 只接受能落到已登记来源的执行与检查固定记录，其他来源留给后续适配。当前性仍需回查原材料。 |
| harnesswork/goal/README.md §§3、5，goal-method-work/capability-status.md §0 | 有限产品路径已有目标、批次与可信评审。目标要求与下一批策略由 Goal 和产品维护。Rust 只向后续策略提供历史失败和检查关系，不负责切换方法或宣告交付。 |

Rust `778bff359de674136fca6f6ebba7a0130f4138bb`，按实际主仓文件校验，清单在 HW02-D1/base.sha256。[M01](../../design/method/README.md) 静态校验方法。[GO01](../../design/harnesswork/02-goal.md) 从已确认版本把步骤与绑定交给 [HW01](../../design/harnesswork/01-ledger.md)。当前 Event 只有 Accepted 和 Linked，View 只记每步最后一条关联。故同一步交接两次仍分不清补充来源与第二次操作，也无法回答检查针对哪个版本和谁改过它。[续接规范](../../proposals/continuation.md) 要求回查来源、区分未知与过期，检查人不得参与该工作的修改。原 Session 的执行确认只证明那次执行处置，不等于具体产物满足条件。

## 判据和后续

| 范围 | 验收 |
| --- | --- |
| HW02.1 · J28–30 | 从首批受理开始，同一权威账本串行记录尝试。可找回真实失败依据，重试用新身份，回执丢失只重取。 |
| HW02.2 · J30–31 | 区分执行失败、独立拒绝与当前可复核的检查结果。禁止旧产物冒用、跨工作借证或任一先前生产者自查。 |
| HW02.3 · J31、33 | 历史截点与当前性分查。必要原证据丢失、损坏、无权或版本变化不能支持当前通过。未结算保持待核实，普通消息不能解除。 |
| 后续 J28–35 | 产品负责真实授权、角色隔离、完整方法与全部门槛。补多产物、只读分析、多批重规划、取消和唯一终局、持久恢复、真实模型和跨端验证。单步骤或更一般图仍可直接走 HW01，不强制启用本能力。 |
