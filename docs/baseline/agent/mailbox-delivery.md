# AG09 · 终态通知与纠正同时到达

[P02](../../PRODUCT.md) · [消费契约](../../proposals/agent-mailbox.md) · [证据](../../reviews/agent/mailbox.md)

两个角色同时核对不同来源。一方申请核查，另一方已获准、已交付运行凭据。用户只撤回其中一个运行，另一个仍要按自己的审批继续。核查完毕时还有一条用户纠正和一项后续工作。用户需要知道哪一条真正交给了模型、哪项工作还欠结果、哪一个角色发生了动作。

## 依据

指定工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。以下路径相对 `docs/internals`，逐段回查上游设计与公开协议。未读取 Python 实现、测试或示例。

- `strategy/strategy.md` 13–18、`architecture/architecture-overview.md` 22–38、`architecture/subsystem.md` 215–248、`architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md` 55–79。单一循环属于 Agent，宿主管理审批、运行事实和提交边界。交付通知与实际工作完成分别取证。
- `glossary/loushang-product.md` 755–770。角色定义不能扩大产品权限。独立会话是本次验证选择，真实角色可有不同的产品装配与隔离策略。
- `architecture/harness/multiagent/agent-input-facade-boundary.md` 28–68。控制方创建系统通知，与可编辑用户队列分离。可用用户角色向模型注入文本，来源身份仍由宿主维护。系统通知本身不保证启动运行。
- `architecture/decisions/accepted/ARD-022-command-execution-lifetime.md` 52–57、73–86。单次调用只写一个工具结果。让出后在安全边界用系统邮箱交付终态，先于纠正。回合撤回后保留诊断，禁止下一回合重放旧终态。停止受理、回收与交付分开核实。
- `architecture/agent/README.md` 83–93、128–159。上游助手结尾空续接报错，监听器被等待。Rust 的正预算空续接可零轮完成，观察不控制运行。本次不承诺协议互通。

## Rust 待证问题

以 `5b97f85e7805b1ba2792cd708d2740e53a1e0847` 为对照。[连续输入](../../design/agent/03-inputs.md)和[结清](../../design/agent/06-wait.md)要求逐来源查询。只断言有输入的事件会漏掉判空次序错误。只用空邮箱无法区分纠正覆盖终态、终态跳过纠正和两者同时送达。只分别构造两个令牌无法确认并行驱动期间的隔离。需另查审批拒绝、等待取消、收尾失败以及第二来源写失败之后的真实历史。

[AG08](../../reviews/agent/continuous-delivery.md) 的 A1、A3、B2 对应这些证据缺口。AG09 独立构造最小消费者，核查 AG-03 中的上述行为。未采用 AG08 的任务切换原型或评审结论。AG-01、AG-02 及 AG-03 汇合仍需另审。H-05 负责真实输入事务与授权，C-02 负责角色可见范围与独立核对，P03、P07 和 P08 另验命令回收、持久恢复、共享控制和端侧操作。
