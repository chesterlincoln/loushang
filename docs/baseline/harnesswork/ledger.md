# HW01 · 同一工作跨会话的受理记录与来源

[工作契约提案](../../proposals/work-ledger.md) · [续接规范](../../design/03-continuation.md) · [评审](../../reviews/harnesswork/ledger.md) · [用户路径](../system/practice.md) · [职责 S08–10、S22](../system/upstream-scopes.md)

任务 B 中，实施人和检查者使用不同会话，用户换端后仍要知道当时受理了哪一版、已有记录来自哪里、一次失联的提交是否有回执。任务 C 在两个目标上做只读分析，同名方法或相同的会话内序号不能串用。先让受信宿主在内存验证受理与来源归属，形成可以脱离写者重建的只读历史。这里还不能判断交付。

## 上游事实与边界

指定工作树 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 与 R2 起点一致，下列路径相对 docs/internals/architecture。只核对设计、公开合同和实施状态记录，未运行上游或读取 Python 测试、示例。

| 依据 | 现状与选择 |
| --- | --- |
| subsystem.md、harnesswork/README.md 的 Ownership、Core Model、Lifecycle And Invariants、Method Integration | 工作层拥有受理、事件排序、引用、重放和终局。操作号是幂等键，受理为 0，后续按工作递增。通用协议不接收 Method 或 Coding 类型。产品持有完整方法绑定与执行语义。先交付受理和非生命周期的来源事实。 |
| work/README.md、harnesswork/migration-ledger.md 的 Dependency Contract | 原 work 内核已经迁入 harnesswork，旧入口转发。Rust 不增加旧兼容入口。共享 Harness、Method 均不反向依赖履约层。 |
| decisions/accepted/ARD-019… 第 1–8 条、harnesswork/key-designs/transcript-references.md §4–5 | 已接受权威归属，后续有限桥接已实施。确认截点依赖成功追加或受控冷读。原文和内容版本由 Transcript/Blob 拥有。运行通知、路径或读取前缀不能证明已提交。Rust 先由可信调用方交接已核对的引用，真实桥接仍需核实保留、权限与来源版本。 |
| harnesswork/goal/README.md、goal-method-work/minimum-loop-architecture.md §5–6、decisions/accepted/ARD-020… | Goal 处理要求版本、批次意图、互斥和控制。产品复核依据，Work 处理操作与一次履约。状态查询不重新验收。已实现的本地有限场景不能证明通用自动恢复。 |

Rust 基准 `224662b23be6eff1246ea3eec20222ab2a9b4870`。静态核对 [Work](../../../src/harness/work.rs) 的方法名、Begin、变更和检查序号与四态，[Coding::project](../../../src/production/coding.rs) 每次 Begin 都清空此前进展，且只读一个会话。故双会话各有序号 1 时，旧结构无法唯一定位两处来源或识别同目标的两次履约。[M01](../../design/method/README.md) 已能生成只读候选。产品可冻结原计划，使用明确引用和阶段投影交接受理。旧修复继续沿用原接口，不能把旧投影转存成新工作事实。

## 差距与汇合

| 编号 | 影响与判据 |
| --- | --- |
| HW01.1 · J28–29、P05.1–2 | 受理绑定明确工作、目标要求修订、批次、方法版本、计划来源和步骤。重复原操作只能取原回执，同号换参数、换工作或重复受理同批次均拒绝。不同批次保留独立历史。 |
| HW01.2 · J31、J33、P05.2 | 精确到工作、会话、分支、原库和提交的来源归属。交错写入和重复请求不清空前次记录，缺项、乱序或混接的历史不得生成完整状态。原写者释放后仍可在原进程读已保存的完整截点。 |
| 后续履约层 · J30–33 | 后续节点分别验证步骤与尝试、取消收尾与唯一终局、产物与检查证据关联、权威后端及冷读。已受理和有来源都不能推断已执行、已成功或可恢复。持久确认不明须待核实，不能盲重发。 |
| 汇合 P03/P05–08 · J28–35 | Goal 验要求递增、暂停修订和批次排他，产品按失败证据调整计划。Session 交接真实来源，检查权限、原记录、分支祖先、保留和完整性。Coding 判断检查主体与当前产物，来源不足或过期不得交付。本体投影不可倒写。再验普通会话可选关闭、非 Coding 装配、真实模型与跨端重开。 |
