# CP03 · Coding 如何选用并调整方法

[设计候选](../../proposals/coding-method-choice.md) · `docs/remediation/05-production.md` C-02 · [任务 B](../../acceptance/product.md)

核对 Rust `f30e8debe95764b2f39d9647a59bc5c48523a3f8` 与指定工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。上游版本与 R2 起点一致。本节点使用该提交的公开设计与协议说明，未读取 Python 实现、测试或示例，也没有运行 Python 产品。

## 用户任务与依据

用户需要给订单导出增加备注列。实施者提交带测试的补丁，另一人按事先确定的条件检查。采纳前可增加差异核对，失败后要能找回哪一份补丁、什么门槛未满足、下一次改变了什么。人可以停止推进。方法文件本身不能让模型取得执行权限。

以下路径相对上游 `docs/internals/`。区分产品目标、文档报告的已交付行为和仍需实测的能力。

| 位置 | 可用依据与边界 |
| --- | --- |
| strategy/strategy.md 55–64，glossary/loushang-product.md 693–705 | 方法是含阶段和验收的契约，作为一种独立贡献声明。长期目标包括将分工、产物和验收显式化。 |
| architecture/architecture-overview.md 22–26，architecture/subsystem.md 431–434 | Agent 持有执行循环，Harness 治理执行，Method 表达要求，HarnessWork 记录实际工作。通用工作层无需引用 Coding。 |
| architecture/method/README.md 36–50、152–182 | 工作契约约束结果，允许模型自行安排局部动作。部分投影字段仅预留，工具建议、验收声明和权限须分开处理。 |
| architecture/goal-method-work/README.md 32–38、106 | 已有有限的目标推进和按证据重规划。任意方法自动选配、通用验收、跨进程自动续跑仍在扩展范围。 |
| architecture/goal-method-work/interactive-development-goal.md 3–6、65–79、85–91 | 已接受的交互范围包含显式选方法，保留原步骤身份，模型不能改正在执行的计划。暂停影响后续批次，继续沿用余量。人工验收要绑定当前要求、候选、检查与仓库快照。 |

## Rust 已有边界和缺口

- [M01](../../design/method/01-definition.md) 能验证支持项、依赖、产物和门槛。单次编译无法检测另一次选择是否重用了同一名字或修订，也无法判断实际人员和环境。CP03 用已提交的编译器做隔离输入。
- [首批规划](../../design/harnesswork/02-goal.md)和[后续批次](../../design/harnesswork/05-series.md)已有取样、人工确认、分配、暂停、核实与失败反馈。需要产品核准来源和上下文。现有多批分配仅接两步不同角色。
- [实际尝试](../../design/harnesswork/03-attempts.md)和[生命周期](../../design/harnesswork/04-lifecycle.md)要求绑定来源、主体、生产报告和工作终局，排除既往实施者。权威核验、预留容量和真实收尾仍由宿主与产品配合。
- [Coding](../../design/production/02-coding.md) 的 repair.v1 固定了复现与复测顺序。新功能受用户验收约束，不能沿用该修复路径宣布成功。两条路径并存，历史记录按原方法解释。

[实践差距 J29–32](../system/practice.md)中，本节点只验证一个目标、两个角色、两个阶段、一个补丁的内存选择边界。AG-03 的真实角色驱动、C-01 的能力代次及模型约束均保留为硬前置。H-07 要按原工作和会话来源重建，C-03 另验真实插件和第二产品，C-07 另验多产物、真实失败与只读交付。尚无依据宣称这些能力已接通或与 Python 数据互读。
