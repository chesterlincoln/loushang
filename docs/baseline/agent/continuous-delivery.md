# AG08 · 连续输入到达时谁还在处理这项工作

AG-03 · [续接依据 SYS.2](../../design/03-continuation.md) · [本轮契约](../../proposals/agent-continuous-delivery.md) · [核对记录](../../reviews/agent/continuous-delivery.md)

## 上游与用户任务

用户在等待审批时纠正来源，执行期间补充日期，再安排一项周报。必须能分清哪条已经受理、哪条已经进入模型历史，以及工具是否真的执行。核对指定 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，以下相对 `docs/internals`。仅依据原版设计与公开协议，未查阅 Python 实现、测试或示例。

- `architecture/architecture-overview.md` 22–38、`architecture/subsystem.md` 570–573 与 `architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md` 55–79 规定由 Agent 控制唯一模型和工具循环，宿主注入输入、上下文与执行治理。会话提交、运行观察和工作履约有各自的权威来源。`glossary/loushang-product.md` 755–770 说明角色定义不能扩大产品许可。
- `architecture/agent/README.md` 83–93、128–159 以末条已提交消息判别续接，优先补充、其次后续，可逐条或成批处理。上游会等待监听器，助手结尾无排队项时续接报错。Rust 只读观察可丢历史，在正预算、无取消及无待结责任时显式空续接返回零轮 Complete。
- `architecture/harness/application-input-runtime-boundary.md` 5–23、36–46 区分应用输入身份和落盘位置。重复提交排队输入可能再次执行，不能据日志幂等推断队列只消费一次。上游没有在这些段落中给出两个来源分开查询时如何原子切换工作的保证。

## Rust 现状与可复现差距

对照 `b0d323872e526eaed15c08011b171eb8609a06b0`。[AG02](../../design/agent/03-inputs.md) 的每个来源单独判空，[AG03](../../design/agent/04-observation.md) 只保留最近 64 项通知。[AG04](../../design/agent/05-package.md) 的角色用例在第二个工具内成组加入逆序输入，[AG05](../../design/agent/06-wait.md) 另有让出等待与收尾。这里补查独立发送者分别在审批和动作期间入队、任务切换与迟到补充竞争、已提交输入遭遇停止和断流，以及事件裁剪后的执行次数。工具只返回最终结果或错误。

AG08-D1 的初版内存 Host 在 Steering 判空后、认领 FollowUp 前受理了一条旧任务补充。只按指定来源取件时，原本排队的周报先被采样，随后旧补充进入新任务。三次发送且报告 Complete。去掉本轮宿主复查后，`cross.log` 复现了相同顺序及实际发送历史。这个反例说明**仅靠来源顺序不能隔离任务**。尚未证明生产 Harness 存在相同缺陷。

H-05 仍需验证落盘、重启、分支和权限重查。C-02 仍需验证真实角色交接和方法约束。AG-01、AG-02 前置结论、真实审批与命令、系统通知、多后续竞争、并发工具、跨端恢复和四端操作均不由本证据放行。
