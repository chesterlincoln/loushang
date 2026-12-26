# M01 · 方法定义与候选计划

[提案](../../proposals/method-definition.md) · [评审](../../reviews/method/definition.md) · [职责 S07](../system/upstream-scopes.md) · [路径 J29](../system/practice.md) · [任务 B/C](../../acceptance/product.md)

任务 B 的人要能把项目里的交付办法写成可复用的阶段、角色、约束、预期产物和检查门槛，选定后先看完整计划。检查者缺相应能力、产物没有检查依据或引用不成立时，应在执行前指出原因。任务 C 还需要用只读角色产出带来源的分析。M01 处理其中从已选定义到候选计划的部分。

## 上游与共同设计

核对 zhnt/loushang 的 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，指定工作树与 R2 起点同版。下列设计路径相对 docs/internals。仅核对设计和公开导出，未读取 Python 测试或示例，未运行上游。历史摘编只对照职责。

| 依据 | 成熟度与取舍 |
| --- | --- |
| strategy/strategy.md §3、glossary/loushang-product.md 的 Product Capability Requirement、architecture/architecture-overview.md、architecture/subsystem.md 的 loushang-method | 组织可复用方法。产品可选用方法，也可直接用 Harness。能力需求是产品解释的名称。方法不指定处理函数、授予权限或激活工具。 |
| architecture/method/README.md 的 Current Boundary、Field Mapping、Meta-Phase And Meta-Role，以及 src/loushang/method/__init__.py 的公开导出 | 已有描述、选择、编译、投影、准备入口。阶段和角色多为提示，部分门槛与预期产物字段保留。不能由字段存在推定执行或校验。M01 为 B 引入结构检查，保留自由命名。 |
| 同文 Model Autonomy Boundary、Artifact Boundary、Capability Boundary | 要求工作产物和证据，模型自行选择局部策略。加入实际工作的计划由产品绑定，HarnessWork 记录发生过的事，领域解释产物内容。M01 仅比较产品提供的支持项，不冻结执行需求的跨层格式。 |
| architecture/goal-method-work/minimum-loop-architecture.md §4、§6、§11 GM-02/05/07 | 有限 SDK 场景明确准备与受理分开，方法来源快照须重核，执行器或强约束不受支持时拒绝。方法修订、目标计划修订、工作实例互相独立。不能从该场景推断所有端已实现。 |

Rust 基准 `9f7224d65e79c4e0c3716e5434b2996939538f27`。静态核对 [系统设计](../../design/01-system.md)、[C01](../../design/production/02-coding.md)、[续接](../../design/03-continuation.md) 和 [Coding 入口](../../../src/production/coding.rs) 的 METHOD、project。现有 repair.v1 固定复现、修改、复测，投影按本轮判断，缺失可编辑的通用方法定义和候选计划入口。M01 新增可独立使用的 API，保留原路径，不按新方法重释旧证据。上游和 Rust 可共享下表反例，不承诺协议、配置或存储互通。

## 缺口与可核对的结果

| 编号 | 责任和用户影响 | 反例与后续验证 |
| --- | --- | --- |
| M01.1 · S07/J29/P05.1 | 方法作者需要为多产物指定责任、先后和验收 | 乱序声明可排成稳定计划。重名、环、虚构引用、只因排序靠后却无依赖的检查、漏验和同角色自验全部拒绝 |
| M01.2 · S07/J29/P05.1 | 产品准备者和人需要知道限制与修订 | 角色缺失、跨角色借能力、约束不支持或检查与证据组合不可用均拒绝。修订重编，旧候选保持原样 |
| 汇合 S06/S07 · P04.2/P05.1/J25、J29 | 资源装入、显式发现选择、来源冲突和重载另验 | 本地方法与内置方法走同一契约。相同名称版本但内容变化不得复用旧绑定。装载方验证来源和格式，方法层保留选择与投影职责。Skill 适配形式与上游资源兼容性待核对 |
| 汇合 S08/S18/S22 · P03/P05/P06/J26、J28–33 | 用户调整某批计划、检查者实际隔离、撤权、暂停和恢复 | 产品按要求、方法来源、能力代次和权限重核。Goal 处理要求和批次，HarnessWork 保存受理计划、实际产物与决定。B 独立检查失败后改计划，C 追溯来源。P07/P08 再验跨端查看与干预 |
