# HA05 · 工具在实际执行后失联，原执行者怎样交回证据

[协议提案](../../proposals/execution-recovery.md) · [原执行方确认](../../design/harness/06-settlement.md) · [原写者](authority-start.md) · [上游分工](settlement.md)

## 实际任务

用户批准一次操作。原执行方已经完成操作和清理，但受管服务在写入结果前失去权限。重新授权后要能在原会话核对这一次操作，处理迟到证据。新的控制端可以查看未决或备注，不能再发一次试探是否成功。对应 H-02、APP-02、任务 B 和 C，衔接 G3 与 T3。

## lane/gui

本次核对 zhnt/loushang 的 lane/gui 工作树 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 下 docs/internals/architecture 的设计文档。未使用 Python 实现、Tests 或 Examples。

- decisions/accepted/ARD-022-command-execution-lifetime.md 第 15、39、69–76 行。客户端等待和执行寿命相互独立。执行方拥有准入、清理和最终事实，首次启动前预留记录，重入核对原身份。换端、超时或丢响应不足以判定终止。
- harness/tool-execution-binding-boundary.md 第 243–257、607–622 行，harness/session-model-call-closure-boundary.md 第 244–250 行。治理和执行各自复核调用与授权，结果丢失时先核实原记录。Rust 在单机、同一进程的首版可用不可复制的凭据维持关联，未见上游要求相同字段、内存结构或序列化。进程死亡后查询和长期保存须另有权威来源。

## Rust 现状

当前 Session::take_execution 只允许有写权的原会话在 Executing 提取一次。reconcile 核对物理来源、绑定、批准前缀和调用，写入 Settled。收尾凭据不授权执行。按 rust/main@97610e51e 的 src/harness/session/settlement.rs 和受管合版 AP07-I2 的 src/harness/governance.rs、src/apphost/service.rs 核查，受管运行时批准后直接调用 perform。服务终止会释放会话。外部执行者对实际效果可以有独立记录，却无法取得原会话唯一的报告凭据。重开只能取得未决历史，不能重造凭据。现有手工先批准取证的示例能证明低层协议，不能覆盖受管路径。

不能以不再执行代替可恢复，也不能因原执行者失联而给控制端补签权。保留旧式未启用行为、格式和真实调用时序，仅补明示装配的本地交接。没有证据时继续冻结。

### 旧候选实测

2026-12-27 的 HA05-old 两个独立路径沿用 AP07-I2 同版 199 份输入。受管服务真实审批后，产品等待指令，分别保持或撤销原资格。均等待执行完成，关停并检查产品已释放。未失权时同一调用有一次 Result(saved)，重开为 Idle。执行中撤权时已执行一次，重开有一次 Interrupt、无 Result，状态 Unresolved，take_execution 返回 State。重放同答复不再执行，反向答复冲突，备注前后新请求均 Busy。原执行侧仍能证明完成，却未保留会话凭据。原始探针与运行记录随本节归档。这是同一进程的本机复现，适配器与业务工具采用替身。
