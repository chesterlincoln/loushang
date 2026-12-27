# Agent

1. [唯一执行循环](01-loop.md) · [测试与评审](../../reviews/agent/01-loop.md)
2. [公开示例](../../../examples/agent.rs) · [契约测试](../../../tests/agent.rs)
3. [取消与收尾](02-cancellation.md) · [撤回示例](../../../examples/agent_cancel.rs) · [契约测试](../../../tests/agent_cancel.rs) · [R2 评审](../../reviews/agent/r2-loop.md)
4. [连续输入与续接](03-inputs.md) · [示例](../../../examples/agent_inputs.rs) · [评审](../../reviews/agent/inputs.md) · [停止后交接公告](../../../examples/agent_delivery.rs)
5. [只读观察](04-observation.md) · [运行回归](../../../tests/agent_monitor.rs) · [评审](../../reviews/agent/observation.md)
6. [串行 SDK 与角色交接](05-package.md) · [示例](../../../examples/agent_roles.rs) · [评审](../../reviews/agent/package.md)
7. [长命令等待与退出](06-wait.md) · [示例](../../../examples/agent_wait.rs) · [评审](../../reviews/agent/wait.md) · [通知与纠正](../../../examples/notice.rs)
8. [停止后核实设备读数](07-late-outcome.md) · [示例](../../../examples/agent_late_outcome.rs) · [契约测试](../../../tests/agent_late_outcome.rs) · [评审](../../reviews/agent/late-outcome.md)
9. [逐项核对同一批工具的结果](08-tool-batch.md) · [库存示例](../../../examples/agent_batch.rs) · [契约测试](../../../tests/agent_batch.rs) · [评审](../../reviews/agent/tool-batch.md)
10. [停止仍在准备的任务](09-prepare-cancellation.md) · [等待文档示例](../../../examples/agent_preparation.rs) · [契约测试](../../../tests/agent_preparation.rs) · [评审](../../reviews/agent/prepare-cancellation.md)
11. [交付快照前的准入](10-sample-admission.md) · [馆藏示例](../../../examples/agent_admission.rs) · [契约测试](../../../tests/agent_admission.rs) · [评审](../../reviews/agent/sample-admission.md)
12. [消息簿与库存工单两种宿主](11-host.md) · [契约测试](../../../scripts/agent-consumer/tests/contract.rs) · [示例](../../../scripts/agent-consumer/examples/desk.rs)
