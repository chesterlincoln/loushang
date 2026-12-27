# AG10 · 任务停止后才收到工具结果

[候选契约](../../proposals/late-outcome.md) · [取消](../../design/agent/02-cancellation.md) · [退出收尾](../../design/agent/06-wait.md)

用户在设备盘点已启动、执行凭据写回尚未完成时停止任务。设备可能已确认退出，也可能在任务返回后才报告实际读数或失败。用户需要知道当时为什么退出、现在是否核清以及哪一次盘点产生了该结果。再次盘点不能看到旧读数或重新启动旧动作。

## 依据

本节点采用 D1 已核对的指定工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，与 R2 起点相同。D2 复核同版 upstream.txt 所引原文，以下均为 `docs/internals/` 下公开设计或协议。未据此推断 Python 运行实况。

- `strategy/strategy.md` 99–103、`glossary/loushang-product.md` 32–34 和 `architecture/architecture-overview.md` 23–25 区分运行、治理和履约记录。按 `architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md` 42–56 与 `architecture/subsystem.md` 137–139，Agent 持有唯一循环，Harness 管理宿主能力，Hosting 提供进程机制。
- `architecture/agent/README.md` 137–147、161–168、181–186 分开中止与等待空闲，支持顺序和并行工具，区分中止和运行错误。Rust 只核对串行工具与既有 Report，无 Python 事件映射承诺。
- `architecture/decisions/accepted/ARD-022-command-execution-lifetime.md` 54–55、69、73、80–82、86 规定原执行方保管执行事实，先登记原因，失联后保留责任。中止回合只保留诊断及原取消记录，不能再向新回合投递。执行端已登记的原因不得被迟到通知改写。与 `architecture/harness/command-execution-goal.md` 22、45–46、48–50 的单次交付、无新采样和隔离要求相符。

## Rust 缺口

基准 `c414f57e0ab920d8ce58cc0bb6376c65e97bbe71`。按 P02.1、AG-01 已核对公开 Host、驱动及 AG01、AG05–09 的范围。已有取消与边界用例覆盖两类信号、在途提交、工具拒绝与未知结果。AG05 约束退出前必须收尾。AG06–09 分查批次、准备、连续输入和邮箱撤回。历史意见没有作为本轮通过依据。

AG10 单独检查一个存活宿主在退出前后对同一设备回执的处理。重点反例是收尾到期就丢弃原接收端、撤回覆盖写入失败、按可复用的调用号转投新会话。仅验证已提交 SDK 的下游用法。AI-02、AG-01 其他阶段、持久会话及 H-03 的真实停止和回收仍须另验。每次盘点只有一个受信只读设备，未核清时只允许另一个无冲突的独立模拟设备工作。未验证同一会话换代、共享资源的冲突隔离或断电恢复。

## 使用者遇到的异常

在上述隔离 SDK 上复验同版原型。早于设备启动的准备拒绝也会让驱动结束。单独等待设备端通知，可能在没有执行时失去退出和纠错途径。已核清后错误地复用此宿主，零轮预算及预先取消都能先于宿主 prepare 结束。两者须与已受理后撤回、收尾失败分开理解。依据为 [运行入口](../../design/agent/03-inputs.md)、取消与退出收尾的公开约定，复现在 R2/AG10-D2/before/repro.log。

不改变 SDK 的检查顺序。仅修订下游的等待方式与错误说明，检查迟到回执、子信号、故障后责任归属及两段本地超时。设备决定写凭据之前直接交付终态、未决存储恢复和驱动丢弃后的独立回收仍须另验。
