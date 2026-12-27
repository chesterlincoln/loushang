# R26-B · 每次外发前复核容量

[问题](../../baseline/harness/r26-run.md) · [契约 D1–5](../../proposals/r26-run.md) · [容量算法](41-window.md) · [任务余额](../agent/12-shift-budget.md) · [治理队列](44-queue.md)

在仓库根执行 `cargo run --frozen --example attempt_window`。同一摘要任务预留 512 个输出词元。第一个窗口全部用作预留，示例拒绝发送。第二个窗口足够，已有检查允许后取得本地模拟回复。示例只显示本次判断，不显示输入或准备体。文字估算会高估或低估，不能保证供应商接收。

## 给现有录制器加一项检查

1. 受信宿主先核实完整输入和实际准备体的查看权。按[示例](../../../examples/attempt_window.rs)从 `loushang::harness::context::window` 引入 `Capacity` 与 `guard`。实现 select 选择当次上限，count 给出全量读数，checked 处理评估结果。缺失可信计量时返回 Unknown。回调必须同步、有界，不等待网络或存储，避免重入。只在并发受限的工作线程使用。
2. 使用 `turn.options.recorder = Some(guard(original, policy))`。若用 [Run::start_recorded](../../../src/harness/runtime.rs)，让原 Recording 在每次 bind 核准站点后返回 `Ok(guard(original, policy))`，Turn 内不再安装。不能替换掉原录制器。上层要保证从选窗到写入期间策略稳定，发送前复核当前权限和配置。
3. [实现](../../../src/harness/context/window/guard.rs)按每次准备检查。选择失败、未知、超限或本地否决都停止。恰好用完可用空间仍须把原请求和实际准备体交给原录制器核权与保管。失败由 AI 报 Recording。按调用和尝试关联本地判断才能解释拒绝原因。终态按收到的方法转发，可能包含未送达的尝试。没有通知或通知中的传输结果未知时保留未决责任。

## 拨付与验证

模型重试不增加轮次，工具派发分别入账。评估成功不代表发出，准备成功也不表示已交付。计量层不持有任务余额。由宿主冻结每段拨付并按可信的实际报告结算，未取到原报告不得重新拨付。

运行 [sh scripts/check-attempt-window.sh](../../../scripts/check-attempt-window.sh)。[队列消费者](../../../tests/queue_tools/metered.rs)在已有双工具任务上对比三轮和两轮。追加要求在三轮时会进入第三次采样，仅有两轮时保留在队列，不得解释为用户撤回。进程间演练只用私有测试原件与两个独立会话传递同一任务的余额，不具备正式持久保管或跨端续谈能力。另以每轮绑定和固定合成读数演练计量器替换及恰好装满。真实授权、保管及回查接 R28、R29，真实提示材料与端侧展示接 K11、K12 和 U16。
