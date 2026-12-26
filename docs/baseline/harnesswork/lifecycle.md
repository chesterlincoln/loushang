# HW03 单项工作派发与终局现状

[外部契约](../../proposals/work-lifecycle.md) · [评审](../../reviews/harnesswork/lifecycle.md) · [验收路径](../system/practice.md)

本轮核对 zhnt/loushang 的 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。以下路径相对上游 `docs/internals/architecture/`。只取架构及其公开语义，未读取上游测试、示例或实现。

| 原文 | 可采信的范围 | Rust 取舍 |
| --- | --- | --- |
| `harnesswork/README.md` WorkHandle 与 Lifecycle And Invariants | 受理只代表接单。等待超时、断开不等于取消。工作运行方独占生命周期，步骤、计划、运行按序结束，终局唯一且最后。取消前全部工作责任须结清或隔离，单次调用结束不能推出工作完成 | 保留一个工作身份和一个写者，先记取消请求再收尾。终局后只读和精确重取，整项重试须另开工作 |
| `harnesswork/key-designs/cancellation-observation.md` 终态组合表及同目录 `cancellation-observation-implementation.md` 实际交付 | 观察切片已交付。历史兼容映射可在无能力或执行者自中断时显示 Cancelled。真实报告、最终归约、外部效果是否撤销是不同问题 | Rust 新内存协议采用上述更严的责任条件。能力不支持、超时或无法查证不产生终局。保留既有结果，不声称撤销副作用。暂不做历史映射和观察线协议 |
| `goal-method-work/minimum-loop-architecture.md` §9 | 目标暂停阻止后续批次，当前工作可继续。恢复重核要求、材料和余量，命令本身不执行。取消转给原工作，只读重开不触发执行 | 这次只对已受理工作提供更细的停止派发选项。暂停是运行中的阻塞原因。目标状态、修订、多批推进分开开发，不自动联动 |

Rust 基准 `43a05bd1c0284473f4ddfb2bf6dbfc66cc5e6d5e`。[HW01](../../design/harnesswork/01-ledger.md) 冻结受理，[GO01](../../design/harnesswork/02-goal.md) 交给账本首批工作，[HW02](../../design/harnesswork/03-attempts.md) 记录意图、生产与独立检查。现有意图后缺少可核实的派发关口，原始结果未决时不能解释取消，确认检查通过后也缺少封账。依照[续接职责](../../design/03-continuation.md)，实际启动、撤权与清理仍由原执行方证明。

本节点支撑 P05.2 和 J29–J34 的一段路径。验证同工作暂停继续、在途和未派发的取消、失败保留、检查后换版、权威重建与关闭可选控制。J30 下一批规划、J31 目标要求全覆盖及交付、J32 目标级控制与预算计量、J33 持久重开、J34 第二产品装配、J35 真实模型与仓库还需独立验收。未知效果的跨进程对账、终局后新工作如何引用原失败亦待上层协议决定。
