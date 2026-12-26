# PL05 · 在已授权的多个根中选择原生 Skill

[外部契约](../../proposals/plugin-skills.md) · [评审](../../reviews/plugins/skills.md) · [PL04-N 工作差距](resources.md) · [J12/J25](../system/practice.md)

## 上游及取舍

复核指定工作树 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)。仅依据设计和公开协议，未查 Python 实现、测试或示例。下列路径相对 docs/internals。

- strategy/strategy.md、glossary/loushang-product.md、architecture/{architecture-overview,subsystem}.md 仍以产品选择策略、Harness 管理资源、Agent 唯一执行循环为前提。原生 Skill 是一份可复用的指令文本。即使内部借用装配协议，也不因此建立可安装的插件身份、调用工具或改变 Method。
- 已接受的 architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md 是本节点首要依据。Harness 默认六层，按根广度优先，限制总预算，找到 SKILL.md 即停止下探。可选根初次不完整会压制相同和更低级别的 Skill，不能给该根颁发句柄。更新不完整保留旧代，身份、链接、未知 I/O、取消和权限失败必须拒绝。
- architecture/harness/platform-resource-layout-boundary.md 给出临时、项目、用户、包和内置的默认顺序。ARD 引用的 plans/2026-11-30-skills-discovery-improvement.md 仍标为提案。采用其中可由 Rust 独立验证的项目距离、同级冲突、条目与字节总量建议，不据此声称 Python 已实现全部细节或 Rust 格式互通。
- architecture/coding/component-interfaces/skill.md 与 architecture/harness/{resource-frontmatter-boundary,plugin/resource-catalog-rcp5-contract,session-resource-refresh-boundary}.md 要求从同一代目录投影状态，正文与授权分开，加载有证据。保留单一选择权、按用途读取以及显式调用标记。原型支持严格的小型 frontmatter 子集，不解析完整 YAML，遇不支持的输入拒绝整次发现。检查器获准先冻结有限原件，消费者只在获准时取得正文。沿用 Rust 进程内同步边界，不对接上游异步接口或 v3/v5 记录。

## 现状和独立验收

Rust 起点 4c08a6332 的 [v1 声明](../../design/production/01-capabilities.md)仅映射操作。到 5de267b4aab76c72e5c21319ba9cde0a06ccf755，[PL01](../../design/harness/04-plugins.md)只列专用目录一层的 JSON，[PL02](../../design/plugins/02-assembly.md) 和 [PL03](../../design/plugins/04-instances.md) 已有完整授权、换代、释放和实例治理。[PL04](../../design/plugins/05-resources.md) 的显式包有真实文本和回执，但没有原生目录、根覆盖或跨来源优先级。将每个根分别交给 PL04 并让调用者遇缺失重新查下一根，可能令未审过的同名指令生效。

| 编号和职责 | 工作任务与判据 |
| --- | --- |
| PL05，PL04-N 的明示根部分，Harness，S06/S20、P04.2、J12/J25 | 阅读室在同一目标加载内置包、本地包和多个已授权原生根。用户能解释胜者、冲突和被压制的条目。按实际来源和用途审批读取原生正文，旁边的脚本无效。第六层可用、第七层不读。初次可选根不完整时保留更高完整级别与普通提示。更新失败保旧，成功或撤销后原票据失效。 |
| PL05-R，Harness 与产品，P03/P04.2 | 依据当前会话设置和可证明的宿主边界，从 cwd 到最近 Git 根或更近的明确边界推导项目 .agents/skills 和 .loushang/skills，无两者时仅 cwd。另验用户 ~/.agents/skills、平台 home 下 skills、显式用户资源根。逐根准入。项目 skills/ 不做默认入口，给迁移提示，不移动数据。补稳定身份别名、禁用选择器、扩展 frontmatter 和 ignore 兼容、覆盖状态与恢复记录。 |
| PL04-C、PL01-R2c，P03–08，J01/J12/J25/J34、任务 B/C | 真实会话仍须联调原生和包的启停、参数预检、按标记过滤模型可见摘要、用户明确选择、实际输入、外发和来源存证，检查提交前撤权、接管、重启、跨端与第二装配。不可用的控制命令须在模型请求前终止。工具与资源共同发布和工作履约另验。 |

本次独立宿主接收已解析且已获准的 Skill 专用根，不自行从环境、祖先设置或 Git 推定权限。不能用本节点关闭整项 PL04-N 或 [B/C 产品验收](../../acceptance/product.md)。
