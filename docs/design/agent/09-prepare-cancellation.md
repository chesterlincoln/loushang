# Agent · 停止仍在准备的任务

[上游与差距](../../baseline/agent/prepare-cancellation.md) · [使用契约](../../proposals/agent-prepare-cancellation.md) · [示例](../../../examples/agent_preparation.rs) · [测试](../../../tests/agent_preparation.rs) · [评审](../../reviews/agent/prepare-cancellation.md)

宿主正在等一份已获准读取的文档，用户要求停止。怎样判断宿主已经放下这次等待，模型有没有收到文档？

按 [SDK 说明](05-package.md)缓存依赖。在项目根目录运行以下命令。示例使用[内嵌目录](../../../data/lab.json)和离线适配器，无需账号。

```sh
cargo run --frozen --example agent_preparation
cargo run --frozen --example agent_preparation -- --deliver
cargo test --frozen --test agent_preparation
```

默认演示在准备中发出停止。调用方等到文档接收端关闭、原驱动返回，再核对报告中的零轮、零次工具交付、`Failed(Cancelled)` 和空的保存记录。

```text
已停止等待文档。
未进入采样。
```

传入 `--deliver` 时改为送达文档。适配器核对正文，宿主收到完整回复才保存。报告为一轮、零次工具交付、`Complete`。

```text
文档已交给离线模型。
回复已保存在内存中。
```

两种演示核对成功都返回 0。回执不符或通道异常返回 1。无效或多余参数返回 2，错误和用法写到标准错误。进程退出后不保留文档和回复。

## 宿主如何接线

1. 每次运行新建 `Cancellation`。把同一令牌的副本分别交给控制方、当前 `Host` 和 `agent::run`。为每次采样另备独立令牌。撤回采样不会唤醒仍在等文档的宿主。
2. `Host::prepare` 只接收轮次。在开始等待前通知控制方。示例用 `tokio::select!` 等待停止或文档，同时就绪时优先停止。这里只能放弃无副作用的接收。停止方等待 `provider.closed()` 确认接收端释放。用 `join!` 持续驱动同一次调用，避免等待一个已无人推进的任务。
3. 若准备回调只响应外部资源，停止后也要等它返回。回调已取得的存储错误按 `Failed(Storage)` 报告。回调成功交出 `Sample` 时，[唯一循环](01-loop.md)再次检查运行信号，停止已生效就不会计入一轮或调用适配器。两种情况都不会提交或交付工具。
4. 如需[观察进度](04-observation.md)，用 `observe` 和 `EntryPoint::Run`。本例无新输入及待结工作，准备时协作停止依次经过 Ready、Started、Preparing、Finished。另一个独立运行仍可停在 Preparing。对已进入的提交、执行及结果写回，继续等待[实际结果](02-cancellation.md)。尚有在途命令时还要[收尾](06-wait.md)，收尾失败会影响最终报告。

## 复用与限制

在 Rust 2024 工程中保留示例、测试和 `data/lab.json` 的相对路径。直接依赖为导出 agent 与 ai 的本地 loushang、async-trait 0.1、serde_json 1 和 tokio 1，启用 macros、rt-multi-thread、sync、time。生成锁文件并缓存依赖后可用上面的命令复验。在独立副本把 Writer 的 `stream` 改为 false 后重新构建，可用同一程序验证完整回复。

握手和接收端关闭只证明本次进程内的等待状态。实际存储、授权、网络和子进程必须由各自的资源拥有者限时、唤醒、核实回收并保留未决责任。同步阻塞会妨碍驱动。短时超时或丢弃驱动都不能证明已经退出，未核实外部影响前不要重试。
