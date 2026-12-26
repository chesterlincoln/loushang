# HW06 · 原工作重启后续写

[提案](../../proposals/work-resume.md) · [评审](../../reviews/harnesswork/resume.md) · [工作任务](../system/practice.md)

盘点第一次派发已确认，执行器做完后原宿主退出。新宿主应能在找到同一执行器原证后续写结果，或在原证暂缺时解释卡在哪里。另一个用户只暂停了未派发的工作，需要明确恢复、核权后才可首发。两人都不能因重启丢掉先前额度、意图和来源去重。

## 依据

核对 `zhnt/loushang` 的 lane/gui 工作树 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，与 R2 起点一致。下列路径相对 `docs/internals/`，只读设计和公开语义，未查 Python 实现、测试或示例。产品战略及术语见 `strategy/strategy.md`、`glossary/loushang-product.md`，产品负责装配、授权和持久关联。

| 上游证据 | 能力与取舍 |
| --- | --- |
| `architecture/architecture-overview.md`、`architecture/subsystem.md` §HarnessWork | 工作层对受理、步骤、实际结果和终局负责。上游明确把崩溃后接续留作独立决策。Method、会话与执行分别维护契约、原始记录和实际处置。 |
| `architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md` 第 1–8 项、`architecture/harnesswork/key-designs/fact-retention-replay.md` §§2、6.5、7 | 已有静止历史核对，原持有者追加异常后持续失信。外部成功与工作报告失联可以并存，按原来源核证，不能借补日志重做。 |
| `architecture/goal-method-work/capability-status.md` C05、G05 和 `minimum-loop-architecture.md` §§8–9 | 目标意图先于副作用，原根、严格尾部和排他绑定，冷读不自动续跑。跨进程自动恢复、多工作并行、多个日志事务均无既成承诺。 |

## Rust 基准与新增义务

基准 rust/main `3555b3df09e35fbdee123154b5dff03a35cdc0f9`。依 [SYS.2–3](../../design/03-continuation.md)，重开须先隔离旧控制、查明执行者，独立判断现行授权和依据。复核 [HW01](../../design/harnesswork/01-ledger.md)、[HW03](../../design/harnesswork/04-lifecycle.md)、[GO02](../../design/harnesswork/05-series.md)、[HW04](../../design/harnesswork/06-rebuild.md)、[HW05](../../design/harnesswork/07-custody.md)。现有 Ledger 去重跨工作，进程回执与证据读取器不能移植。Journal 只能准备新位置，load 和 Readback 只能取证。Series 的 pending、额度、审批和版本仍属原实例。仅凭一份工作无法核对其他工作是否占用操作号、来源、效果键和交接容量。

| 本期分项 | 可以独立验收的情形 | 必须再联调 |
| --- | --- | --- |
| HW06.1 · P05.2、S08、J23、J33 | 受信宿主独立证明工作区原账本自始专用一项受控工作，隔离所有旧写入口。持有独立下界，独占重核精确末尾并核权后才能取得新写者。零号隔离、终局、损坏、无权与未知责任都不放行。 | P03/P07 的原关联、真实排他与控制代次、撤权、超时处置和跨端交接。 |
| HW06.2 · J28、J31–33，任务 B/C | 按原位置续写、重取和封账。独立确认外部处置及原报告，暂停不自动继续，失联派发不重发。 | P05 多工作索引与全目标持久恢复、P06 真实执行和独立验收、P07/P08 接管与呈现。不得把单工作结果接到新建 Series，或为恢复另开同一工作。 |

这是 Rust 为 R2 补的显式宿主操作，不改变原有入口或上游承诺。仅提供授权后的记录能力。硬件掉电、迁移和网络后端不在本节点内。

## HW06.3 · 接管时核对处置、来源和保管

原型 D1 的两个反例在独立副本实际复现。尚无取消时，派发序号 3 后可带着引用序号 4 的停止证明接管，再补取消、交接和报告，于 10 错误封账。另一个工作在来源位置 48 已交接 r9 时仍接纳 r10 的结清结果，随后原报告与替换交接都失败。见[复验记录](../../reviews/harnesswork/resume.md)。P05.2、J23、J31–33 要求在取得写者之前判断已知冲突，后续继续保留原来源顺序、位置和额度。原库对报告的独立核实仍不可省略。

同一缺口还要求分清首笔受信确认、停写后的可见截点与新持有者的同步结果。按上游 ARD-019 第 8 项和 HW05 的持有者边界，失信的实例及未排除故障的介质都不能靠重开自动解除隔离。产品控制和执行权仍须独立核实。
