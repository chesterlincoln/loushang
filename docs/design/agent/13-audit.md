# Agent · 只停东库，继续等西库

[上游与差距](../../baseline/agent/r15.md) · [取舍 D1–4](../../proposals/r15.md) · [盘点单](../../../scripts/agent-consumer/src/audit.rs) · [设备](../../../scripts/agent-consumer/src/audit/device.rs) · [九项契约](../../../scripts/agent-consumer/tests/audit.rs) · [评审索引](../../reviews/system/launch.md)

## I15.1　先跑一次盘点

按[独立接入](11-host.md)准备 Linux、Rust、离线依赖、GNU timeout 和 /dev/full。在仓库根执行 `sh scripts/check-agent.sh --consumer`。复用原来的 AI、Agent 和 desk 工程，无需网络、设备或账号。单独复制完整的 desk 到隔离库下的 client 目录并生成锁文件后，也可在 client 运行以下命令。

```sh
cargo test --frozen --test audit
cargo run --frozen --example audit
```

[示例](../../../scripts/agent-consumer/examples/audit.rs)在同一张盘点单的两项检查均已受理后，只请求停止东库。确认东库已回收，西库读数为 4，核对本单报告和答复，输出“东库已停止，西库4件”。正常退出 0，写满设备退出 1。显示失败不能授权重查。

## I15.2　同时等控制动作和原驱动

一张单只启动一次。用 `Audit::new()` 取得原单与可信模拟设备。先保留 `cancellation()` 的令牌。由设备放行准备，在 `run_with` 的控制分支里调用 `yield_both` 并等到 waiting，随后用 stop 指定库区。Stopping 仅代表已受理。只有原设备的 confirm 才能交回读数或确认已停止。要撤回整单，用令牌请求取消，继续等待原报告。

`run_with` 只协调模拟握手。控制先完成时继续轮询同一次 `run`，驱动先返回时停止等候未发生的派发。拒绝重入时不轮询控制分支。只有可以随时放下的模拟动作才可放入该分支。首笔已结束就撤单时，第二项不会进入设备。若无条件等待双方完成，调用者会一直等第二项。执行和采样仍由[同一个 Agent 循环](../../../src/agent/drive.rs)负责。

## I15.3　分开核对结果、通知与实际回收

[离线适配器](../../../scripts/agent-consumer/src/audit/offline.rs)只能提出东、西两项固定查询。宿主核有序提案及每项的身份、名称和参数。初始提案、派发 ID、设备快照和交付消息分别记录。沿用[输入和预算边界](12-shift-budget.md)，最多四轮两次派发，首份工具结果即使是运行凭据也只记一次。

- 若东库先确认停止，工具结果直接写“东库已停止”且 failed 为真。西库先写“西库已受理”且 failed 为假，之后只追加一次“西库4件”通知。判断单次交付时按库区核原始工具结果和通知，不把模型复述当作再次交付。
- [PendingWork](../../../src/agent/mod.rs) 在已有答复但仍欠结果时先订阅再检查。退出仍欠责任时先保留拟报告，向所有在途项请求停止，再独立限时一秒等全部回收。仅收回一个库区时，驱动不能提前报告完成。失联时最终报告为 Failed(Unresolved)，拟报告仍可查。
- 丢弃驱动没有报告，也不保证异步清理。保留原单和设备，调用 `reconcile()` 请求停止并核对快照。它不派发工具，不补写消息。只接受原设备的回收确认，缺证据时继续返回 Unresolved。丢失控制方不会自动取消或证明回收。应另持整单令牌请求停止，联系原执行者核清，无法确认时继续隔离。

本例限受信单线程内存操作。控制、通知和确认由同一设备替身提供，日常等待依赖人工信号，无实际命令总期限。模拟设备和单据均丢失后无法据同名库区找回。真实命令交 [R40、R41](../../work/01-runtime.md) 验证工作区与进程隔离、控制和确认权限分离、代次与撤权、总期限、进程树及临时区清理。持久交付、重启和实际终端仍需分别验证。
