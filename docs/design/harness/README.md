# Harness

- [带队列的每轮采样](50-record-queue.md) · [演练](../../../examples/record_queue.rs) · [契约](../../../tests/record_queue.rs)

- [保管与结清批准操作](49-custody.md) · [示例](../../../examples/custody.rs) · [契约测试](../../../tests/custody.rs)

- [确认长会话前缀摘要](48-compaction.md) · [原文与重开](../../../examples/compact.rs) · [公开契约](../../../tests/compact.rs)

- [逐次检查模型输入](47-attempt-window.md) · [估算示例](../../../examples/attempt_window.rs) · [队列与额度](../../../tests/queue_tools/metered.rs)

- [只读运行进度](46-run-view.md) · [重开示例](../../../examples/run_view.rs) · [契约测试](../../../tests/run_view.rs)

- [只读核对执行原件](45-execution-audit.md) · [归档示例](../../../examples/execution_audit.rs) · [契约测试](../../../tests/execution_audit.rs)

- [原会话续接与原单核对](42-continuation.md) · [示例](../../../examples/continuation.rs) · [契约测试](../../../tests/continuation.rs)

- [首次发送与原号核对](40-first.md) · [示例](../../../examples/first_admission.rs) · [契约测试](../../../tests/first_admission.rs)

- [核对单次调用并决定](39-approval.md) · [示例](../../../scripts/tool-consumer/examples/approval.rs) · [契约测试](../../../scripts/tool-consumer/tests/approval/main.rs)

- [控制权交接与原执行者核实](43-control.md) · [独立下游示例](../../../scripts/custody-consumer/examples/transfer.rs) · [契约测试](../../../scripts/custody-consumer/tests/contract.rs)

- [把会话工具选择接入治理](37-managed.md) · [示例](../../../scripts/tool-consumer/examples/managed.rs) · [契约测试](../../../scripts/tool-consumer/tests/managed/main.rs)

- [会话工具选择](36-tool-selection.md) · [示例](../../../examples/tool_selection.rs) · [契约测试](../../../tests/tool_selection.rs)

- [独立工具消费与重开核对](35-tool-consumer.md) · [示例](../../../scripts/tool-consumer/examples/tools.rs) · [契约测试](../../../scripts/tool-consumer/tests/tools.rs)

- [原采样的终态观察](34-sampling-report.md) · [示例](../../../examples/preparation_gate.rs) · [中断与交接](../../../tests/preparation_interrupt.rs) · [评审](../../reviews/harness/sampling-report.md)

- [会话写入与接管故障](33-write-identity.md) · [示例](../../../examples/resume_writer.rs) · [恢复测试](../../../src/harness/identity/recovery.rs) · [评审](../../reviews/harness/write-identity.md)

- [接管时核对本地回复](32-local-reply.md) · [示例](../../../examples/reply_anchor.rs) · [时序测试](../../../tests/reply_loss.rs) · [评审](../../reviews/harness/model-outcome.md)

- [恢复前确认主历史](31-history-progress.md) · [示例](../../../examples/history_progress.rs) · [契约测试](../../../tests/history_progress.rs) · [评审](../../reviews/harness/history-progress.md)

- [会话动作与发布顺序](30-transition.md) · [示例](../../../examples/transition.rs) · [批次与重试](../../../tests/transition_edges.rs) · [写者失效](../../../tests/save_denied.rs)

- [子任务收尾与交接](29-child-control.md) · [示例](../../../examples/children.rs) · [契约测试](../../../tests/children.rs)

- [Agent 注册与释放](28-agent-registry.md) · [示例](../../../examples/agent_registry.rs) · [契约测试](../../../tests/agent_registry.rs)

- [会话日志与恢复](01-session.md) · [评审](../../reviews/harness/01-session.md) · [公开示例](../../../examples/session.rs) · [契约测试](../../../tests/session.rs)

- [运行治理与模型上下文](02-governance.md) · [评审](../../reviews/harness/02-governance.md) · [公开示例](../../../examples/run.rs) · [契约测试](../../../tests/governance.rs)

- [启动前核对工具配对策略](27-pairing-policy.md) · [示例](../../../examples/pairing.rs) · [契约测试](../../../tests/pairing.rs)

- [只读核对](03-inspection.md) · [评审](../../reviews/harness/inspection.md) · [公开示例](../../../examples/inspect_session.rs) · [查询](../../../tests/inspection.rs) · [磁盘](../../../tests/inspection_disk.rs)

- [插件发现、预检和装配](../plugins/README.md) · [评审](../../reviews/plugins/manifest.md) · [公开示例](../../../examples/plugin_discovery.rs)

- [失效写者和提交保护](05-writer.md) · [评审](../../reviews/harness/writer.md) · [公开示例](../../../examples/writer_identity.rs) · [替换及故障](../../../tests/writer_identity.rs)

- [原执行方确认中断结果](06-settlement.md) · [评审](../../reviews/harness/settlement.md) · [示例](../../../examples/session.rs)

- [发现与选择](07-discovery.md) · [评审](../../reviews/harness/discovery.md) · [示例](../../../examples/session_picker.rs) · [契约测试](../../../tests/discovery.rs)

- [标题操作](08-naming.md) · [评审](../../reviews/harness/naming.md) · [示例](../../../examples/session_name.rs) · [契约测试](../../../tests/session_name.rs)

- [按已核实版本接管写者](09-resume.md) · [评审](../../reviews/harness/resume.md) · [示例](../../../examples/session_resume.rs) · [契约测试](../../../tests/session_resume.rs)

- [只新建空会话](10-creation.md) · [评审](../../reviews/harness/creation.md) · [示例](../../../examples/session_creation.rs) · [契约测试](../../../tests/session_creation.rs) · [多进程](../../../tests/session_creation_process.rs)

  新建遇到 Busy 先等待并核对原请求。Conflict 也可能发生在占位之后，不能推断所有文件都没变。不要自动换号、清理标记或调用 open。

- [分支与祖先副本](12-branches.md) · [评审](../../reviews/harness/branches.md) · [示例](../../../examples/session_branch.rs) · [测试](../../../tests/session_branch.rs)

  分支丢确认时先按原 ID 重扫。核对绑定、ancestry() 各段及截点和可信请求记录，再决定能否接管。来源不明或历史不符时保留请求并停止。

- [连续输入的持久受理与撤回](11-queue.md) · [评审](../../reviews/harness/queue.md) · [示例](../../../examples/harness_queue.rs) · [测试](../../../tests/harness_queue.rs)

- [写权交接与解除占用](13-release.md) · [评审](../../reviews/harness/release.md) · [示例](../../../examples/transfer.rs) · [测试](../../../src/harness/storage/release.rs)

- [按确认版本清理会话](14-retirement.md) · [评审](../../reviews/harness/retirement.md) · [示例](../../../examples/retirement.rs) · [测试](../../../tests/retirement.rs)

- [上下文预算和整组装配](15-context.md) · [评审](../../reviews/harness/packing.md) · [示例](../../../examples/context_packing.rs) · [穷举对照](../../../tests/context_oracle.rs)

- [最近窗口与单批滚动摘要](16-reduction.md) · [评审](../../reviews/harness/reduction.md) · [缩减](../../../examples/context_reduction.rs) · [仅预览](../../../examples/evidence_window.rs) · [测试](../../../tests/context_reduction.rs)

- [主任务逐次采样绑定](17-sampling.md) · [评审](../../reviews/harness/sampling.md) · [示例](../../../examples/sampling.rs) · [测试](../../../tests/sampling.rs)

- [核对模型输入](18-model-input.md) · [评审](../../reviews/harness/model-input.md) · [示例](../../../examples/model_input.rs) · [测试](../../../tests/model_input.rs)

- [增量归档与历史核验](19-input-archive.md) · [评审](../../reviews/harness/input-archive.md) · [示例](../../../examples/input_archive.rs) · [测试](../../../tests/input_archive.rs)

- [模型准备记录的本机确认与重开](20-input-journal.md) · [评审](../../reviews/harness/input-journal.md) · [示例](../../../examples/input_journal.rs) · [测试](../../../tests/input_journal.rs)

- [发送前的持久确认与移交](21-preparation-gate.md) · [评审](../../reviews/harness/preparation-gate.md) · [示例](../../../examples/preparation_gate.rs) · [测试](../../../tests/preparation_interrupt.rs)

- [会话工具调用身份](22-call-identity.md) · [评审](../../reviews/harness/resolve-identity.md) · [示例](../../../examples/resolve_identity.rs)

- [受信 Run 在交付前检查原会话写权](23-authority-start.md) · [核验记录](../../reviews/harness/authority-start.md) · [运行示例](../../../examples/authority_start.rs)

- [本机短会话复核窗口](24-review-window.md) · [示例](../../../examples/review_window.rs) · [契约测试](../../../tests/review_window.rs)

- [从目录扫描到每次采样的本机复核](25-admission.md) · [目录示例](../../../examples/checked_directory.rs) · [治理测试](../../../tests/governance_binding.rs)

- [受管会话的执行恢复](26-execution-recovery.md) · [示例](../../../examples/execution_recovery.rs) · [受管服务实测](../../../tests/apphost/recovery.rs)
