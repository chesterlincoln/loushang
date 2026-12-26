# PL04 · 用户如何知道拿到的是刚才选中的提示或 Skill

[外部契约](../../proposals/plugin-resources.md) · [审查与复验](../../reviews/plugins/resources.md) · [PL01-R2c](manifest.md) · [工作路径](../system/practice.md)

## 上游依据

复核指定工作树 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，同 R2 起点。只看设计和公开契约。以下为该提交 docs/internals 下的路径。未读取 Python 实现、测试或示例，所述交付情况仅按文档记录。

- strategy/strategy.md、glossary/loushang-product.md 和 architecture/{architecture-overview,subsystem}.md 将复杂工作中的治理与追溯交给各真实所有者。产品选择提示与策略，Harness 管理资源和准入，Agent 持有执行循环。这里的 Skill 是可复用指令文本，不构成 Method 的计划或履约事实。
- architecture/harness/plugin/plugin-support-matrix.md 分开原生资源、显式准入的数据包与执行贡献。文档报告 Linux 上受限 Prompt、Skill 数据包已进入 Coding 的模型输入。plc9-p2-multi-data-skill-composition-design.md 还要求同时使用两份独立本地包，核对各自的来源和修订，拒绝同名歧义。architecture/hosted-session-commands.md 明确 Hosted 可发现的资源仍需提交语义。
- architecture/harness/plugin/resource-catalog-rcp5-contract.md 要求单一选择权、无正文列表、精确代次、受控读取和回执。architecture/harness/session-resource-refresh-boundary.md 强调更新前整体验证，失败保旧。Rust 在本节点将这些约束用于两类显式选取的数据包。受信检查器先冻结小包以核定摘要，正文对消费者按需交付。
- architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md 还约束原生 Skill 根、深度、预算及不完整来源的优先级。这里沿用 PL01 专用目录的单层枚举，逐件明确选择，任何失败都不自动替换为同名项。没有实现原生多根搜索与合并。

## Rust 现状和验收边界

起点 4c08a6332 的 [Registry](../../../src/harness/plugins.rs)、[公开契约](../../design/production/01-capabilities.md)、[测试](../../../tests/plugins.rs)与[示例](../../../examples/plugin.rs)只有宿主操作别名，description 只用于选择。复核 1a3fda1f605666edad913dac082a4049071a8cb6 的 [PL01](../../design/harness/04-plugins.md)、[PL02](../../design/plugins/02-assembly.md)、[PL02-H.1](../../design/plugins/03-host.md) 和 [PL03](../../design/plugins/04-instances.md)。现能核对来源、批准整组并释放同步实例，Coding 嵌入入口只接受 read。PL03 的查询结果是字符串，缺少提示或 Skill 专用的元数据、正文版本、动作和读取回执。把正文塞进说明会让浏览列表直接披露它。

| 编号及责任 | 工作差距和反例 |
| --- | --- |
| PL04，PL01-R2c 的文本部分，P04.2，S06/S20，J12/J25，任务 C | 资料阅读室选择内置提示和两个本地包。看列表、预览正文、取用文本准备输入要分开。按精确来源与修订核准后，授权读取返回对应的多行正文和版本证据。拒绝、同名冲突、取消、更新失败不影响已批准组。成功刷新、卸载、撤销、换目标或重开后旧句柄均失效。文本不能执行命令或批准任何动作。 |
| PL04-N，P03/P04，S20，J12 | Harness 和产品仍须验证原生根、受限遍历、覆盖不足、同名优先级、禁用与刷新。接入时必须统一选择与代次，禁止两个生效目录各自判定胜者。 |
| PL04-C，P03/P04/P06–08，J01/J12/J13/J25/J34，任务 B/C | 产品、AppHost 和四端仍须验证会话写权、选择和参数检查、显式展开、上下文预算、真实模型输入及来源存证，覆盖介入、断连、撤权、重启和跨目标隔离。第二种装配须实际复用执行循环与治理。 |
| PL01-R2c 其余、PL02-G，P04/P05 | 工具、命令、角色与方法另验真实消费。工具和资源共同发布、运行中异步清理、安装状态与持久退休证据仍需由对应的所有者验证。 |

本节点不引入 Python Wheel、任意插件代码、自动发现优先级、隐式发送或历史数据迁移。独立 SDK 的实测不计入 [B/C 产品验收](../../acceptance/product.md)。
