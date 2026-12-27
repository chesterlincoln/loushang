# Agent · 用消息簿或库存工单接入同一循环

[上游对照](../../baseline/agent/r11.md) · [D1–D5](../../proposals/r11.md) · [两种宿主](../../../scripts/agent-consumer/src/lib.rs) · [契约](../../../scripts/agent-consumer/tests/contract.rs) · [示例](../../../scripts/agent-consumer/examples/desk.rs) · [评审索引](../../reviews/system/launch.md)

## I1　先跑一个工单

Linux x86_64 上按 [SDK 说明](05-package.md)准备 Rust 2024、Clippy、rustfmt、Python 3.11+ 和本机 Cargo 离线缓存。在仓库根目录运行以下命令。

```sh
sh scripts/check-agent.sh --consumer
```

[隔离脚本](../../../scripts/check-sdk.sh)从当前工作树生成仅导出 AI 和 Agent 的库，复制 [desk](../../../scripts/agent-consumer/Cargo.toml) 到它下面的 client 目录。只需本地 loushang、async-trait 0.1、serde_json 1、tokio 1 的 macros、rt、sync 和 time。库本身另有依赖和 Tokio 特性。要在自己的工程复用，按这个父子目录放置库和 desk，在库根保留 [data/lab.json](../../../data/lab.json)。进入 client 后首次生成锁文件，执行 `cargo test --frozen --test contract` 和 `cargo run --frozen --example desk`。这里验证的是独立消费，未发布新 crate。

[检查脚本](../../../scripts/agent-consumer/check.sh)保留本节四项契约，另核[输入、观察与余额](12-shift-budget.md)。脚本在空工作目录和空环境运行示例，逐行比对输出，另核写满设备时退出 1 和误引 Harness 时编译失败。预期业务输出如下。

```text
查询结果已记入工单，剩一轮答复
现有7件
```

示例只接收内置任务。每段用一轮，第一段准许一次查询，第二段不再准许工具。只有第一段返回 Budget 且工单带已确认的成功结果，才进入第二段。最后的 Complete 要与工单上的助手答复相符。成功退出 0，写出或核对出错退出 1。写出失败不能授权重做查询。示例无后台资源，进程退出即丢失记录。

## I2　选择存储和入口

确认值班只需一轮。查库存要先提交查询提案，再提交读数，最后根据读数答复。Notebook 独占内存 Context，直接追加消息，提交前核历史调用标识。Clerk 独占 Ticket，以请求、提案、数量和答复重建上下文，已有提案时拒收下一次查询。两者只处理一个任务，外部已核权，离线适配器至多提出一次只读查询。更换存储只影响装配和投影。支持多次查询须扩展记录、身份核对与测试。

[契约中的 Pair](../../../scripts/agent-consumer/tests/contract.rs)给两个宿主传相同的 Limits 和各自的取消信号。新输入或已核实的工具结果待答时调用 `agent::run`。已有完整答复时调用 `agent::continue_after_reply`。无未结责任、正轮次余额、未取消且没有新输入时，后者返回零轮零工具的 Complete，连准备都不进入。误用前者时两种宿主都会进入准备并返回 Unresolved。不要用运行一次来探测状态。

## I3　核对提交与退出

[驱动](../../../src/agent/drive.rs)和 [Host](../../../src/agent/mod.rs)沿用[采样准入](10-sample-admission.md)的时序。两种宿主一进入 prepare 就记下调用，随后才检查是否待答并绑定快照。admit_sample 复核失败则零采样。提交失败原样上报，当前提案零派发。execute 先找已提交提案，再核取消、当前权限、完整调用身份、工具名和空参数。读数进入记录后才返回 Continue。错配调用、已撤权或仍缺结果时不能靠重新采样完成任务。

[离线适配器](../../../scripts/agent-consumer/src/offline.rs)按交付的消息应答。每次模型采样只发送一次，契约另核发送计数、适配器引用释放、两份记录及关键回调顺序。真实请求可能重试。轮次、派发次数、发送次数和外部效果须分别核算。失败后先确认是否已写、是否尚欠结果和可用余额，重新授权后才能决定是否继续。其余退出按 [D3](../../proposals/r11.md) 处理。

[受管调用者](../../../src/harness/runtime.rs)另由 Run 和 Driver 管理会话写权、记录及执行端口。这里不验证持久恢复、待办输入、跨驱动预算治理、真实模型服务和客户端。R12–R16 与 P03 继续负责相应能力。
