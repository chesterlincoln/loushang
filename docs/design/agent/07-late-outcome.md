# Agent · 停止任务后核实原设备的读数

[需求与差距](../../baseline/agent/late-outcome.md) · [使用契约](../../proposals/late-outcome.md) · [撤回](02-cancellation.md) · [收尾](06-wait.md) · [示例](../../../examples/agent_late_outcome.rs) · [测试](../../../tests/agent_late_outcome.rs) · [评审记录](../../reviews/agent/late-outcome.md)

一次只读盘点开始后，用户要求停止。设备已经受理，写入运行凭据还在进行。等到任务返回时，仍无法确认设备是否退出。稍后原设备确认已回收，读数为 37。任务保持停止，读数只作为原盘点的诊断。接下来可以核查同一份回执，不能自动重试这次盘点。

## 离线运行

在仓库根目录按 [SDK 说明](05-package.md) 缓存锁定依赖。以下命令不需要模型账号、设备或网络。先看示例，再用相同配置验证写入失败、迟到、失联、重复调用及超时。

```sh
SCAN_MODE=plain cargo run --frozen --example agent_late_outcome
SCAN_MODE=plain cargo test --frozen --test agent_late_outcome
SCAN_MODE=stream cargo run --frozen --example agent_late_outcome
SCAN_MODE=stream cargo test --frozen --test agent_late_outcome
```

正常输出如下。退出 0 表示核实演示完成。两种模式都只发送一次、提交一次助手消息并占用一个执行槽。只有流式模式产生预览。

```text
已请求停止，设备结果待核实。
原设备确认盘点 37 件。任务仍已停止，未重新执行。
```

未设置 `SCAN_MODE` 时默认 stream。用 `SCAN_MODE=steam cargo run --frozen --example agent_late_outcome` 验证纠错。拼写错误、空值或非 Unicode 值都在准备时拒绝。示例只向标准错误提示有效选项并以 1 退出，修正后重新运行。模式合法但内嵌目录损坏或找不到模型时，检查 [data/lab.json](../../../data/lab.json) 并重新构建。其他拿不到回执的情况先向原设备核实。运行测试和检查脚本前清除错误配置。

## 三项分别核查

1. **谁有执行权**　[宿主](../../../examples/agent_late_outcome/host.rs) 在 `Desk::open()` 固定模式和一组受信端口。模型仅提议 `scan`，提交只接受一个 ID 为 `slot`、参数为空对象的调用。启动前核对已提交调用及取消信号。先登记接收端，再交出一次性发送端和子信号。子信号响应整次撤回，反向取消它不会停止任务。槽已占用也可能投递失败。另一个独立实例即使使用相同 ID，也拿不到这里的结果。
2. **当时为何退出**　示例同时推进 `run` 和撤回操作，准备被拒时直接读取报告，撤回后继续等同一驱动。写入获确认才追加一次 `running`。它表示受理时的写入决定，不能证明设备此刻仍在运行。收尾时先保存拟报告，再等核实。回执与期限同次可读时优先回执。写回和收尾各有三秒保护，限本地模拟，调度会影响实际耗时。
3. **现在是否核清**　待驱动返回，再在原宿主调用 `reconcile()`。外层 `Err(Unresolved)` 表示没有可核实的回执。已启动且尚未核清时保留接收端和责任。外层 `Ok` 表示已核实设备回收，内层给出读数或业务错误。重复查询只读已登记的诊断，不更新原报告、历史或下个回合。启动前查询也没有回执，但不产生待核责任。

| 写回结果 | 拟报告 | 及时核清后的报告 | 到期或失联时的报告 |
| --- | --- | --- | --- |
| 确认写入 | Cancelled | Cancelled | Unresolved |
| 明确拒绝 | Storage | Storage | Unresolved |
| 写回超时或断线 | Unresolved | Unresolved | Unresolved |

表内均是 `Exit::Failed` 的原因。读数不能证明写入成功。再次驱动停止后的宿主没有恢复作用。若前次收尾仍欠核实，重复收尾失败会报告 Unresolved，排队中的回执仍需显式核实。已核清时零轮预算先返回 Budget，其次预取消返回 Failed(Cancelled)，否则到准备时返回 Failed(Policy)。三种重入都没有新采样和工具调用。故障中丢弃驱动没有最终报告保证，仍须保留原宿主以核实。

## 用自己的工程运行

在独立 Rust 2024 工程按原路径复制本例、同名目录中的宿主和[适配器](../../../examples/agent_late_outcome/offline.rs)、对应测试及 `data/lab.json`。直接依赖为含 `agent`、`ai` 的本地 loushang、async-trait 0.1、serde_json 1、tokio 1 的 macros、rt、sync、time。生成锁文件并缓存依赖后使用以上命令。SDK 的公开入口是 [Host、PendingWork、run 与 observe](../../../src/agent/mod.rs)。示例的 Desk 与 Equipment 只供本机单次模拟，设备与写入应答端只交给可信替身，不能交给模型或插件。

本例只验证已决定写回运行凭据后撤回的情形。无正常长命令续接，未验证决定前直接交付终态、多命令或邮箱竞争。失联可能长期占用一个槽，实例消失就不能按调用 ID 找回回执。实际接入时 Harness 和 Hosting 还要绑定身份、代次和权限，处理真实回收、冲突隔离、未决写入对账与诊断留存上限。应用宿主另验断电恢复和跨端接管。
