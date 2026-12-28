# Loushang 系统设计

Loushang 是一套面向个人和组织的复杂工作运行与交付系统。它将实践经验转化为可复用的工作方法，支持人与智能体（Agent）围绕共同目标分工协作、持续推进工作，并按约定的标准验收和交付成果。

Loushang 可以独立运行，供个人和组织直接使用。开发者也可以将 Loushang 作为通用框架，复用会话管理、执行控制、工具授权和工作记录等机制，构建面向不同领域的产品。各领域产品分别定义工作对象、专业方法、交付物和验收标准。

## 一、设计目标

复杂工作往往跨越多个阶段，参与者、要求和执行环境都可能在过程中发生变化。系统需要保留工作的连续性，让参与者知道当前要达成的目标、已经完成的工作、下一步可以采取的行动，以及最终交付的依据。

| 目标 | 设计要求 |
| --- | --- |
| 方法复用 | 将实践经验组织为可重复使用的工作方法，明确适用条件、角色、阶段、预期成果和验收标准。 |
| 协同执行 | 明确人与 Agent 的分工、可用资源和交接内容，使各方能够在约定的范围内独立推进工作。 |
| 过程治理 | 对会产生外部影响的操作核验权限，在需要时执行审批，并保留决策与实际结果。 |
| 工作延续 | 保存进展、未决事项和关键依据。恢复历史记录后，仍需根据执行状态、环境和权限判断能否继续执行。 |
| 成果验证 | 将交付物与对应版本的要求、执行记录和验证结果关联，使验收结论可以复核。 |

## 二、系统组成与协作

Loushang 的产品规划以软件研发为首个应用领域，逐步扩展到研究、演示文稿制作等工作。统一的工作入口负责衔接不同领域的任务，各领域产品负责解释用户需求、确定交付要求并选择工作方法和工具。

用户通过会话与 Agent 交互。执行管理模块（Harness）为 Agent 提供执行环境，控制工具和资源的访问权限。Agent 根据任务进展决定下一步行动，通过模型接入模块（AI）调用模型，并在授权范围内使用工具。

需要分阶段推进的工作可以采用工作方法（Method）来约定角色分工、各阶段的成果和验收条件。产品可按需启用 HarnessWork，记录每项工作（Work）的执行过程和结果。一个目标（Goal）可以关联多项工作。领域产品负责验收成果，目标管理模块依据最新生效的要求和验收结果判定目标是否达成。

会话、工作和目标各有独立的生命周期。用户断开连接时，已提交的工作可能仍在执行。即使各项工作均已完成，只要交付物尚未通过验收，目标就仍未达成。

## 三、设计文档

### 产品与总体架构

| 设计范围 | 文档 |
| --- | --- |
| 产品的目标、适用场景及外部边界 | 01 [产品定位与目标](01_product_definition.md) · 02 [使用场景与系统边界](02_system_context.md) |
| 核心概念、对象关系与生命周期 | 03 [术语与概念定义](03_glossary.md) · 04 [领域模型与生命周期](04_domain_model.md) |
| 架构约束、系统组成与依赖方向 | 05 [架构设计原则](05_architecture_principles.md) · 06 [总体架构设计](06_architecture_overview.md) · 07 [子系统职责与依赖关系](07_subsystems.md) |

### 核心机制与领域产品

| 设计范围 | 文档 |
| --- | --- |
| 模型调用与执行管理 | 08 [AI 模型接入](08_ai.md) · 09 [Agent 执行循环](09_agent.md) · 10 [Harness 执行管理](10_harness.md) |
| 产品装配与专业能力 | 11 [Product 与 OEM 装配](11_product_oem.md) · 12 [Coding 产品架构](12_coding.md) |
| 工作方法、执行记录与目标控制 | 13 [Method 工作方法](13_method.md) · 14 [HarnessWork 与 Goal](14_harnesswork.md) |
| 语义事实、来源与查询 | 15 [Ontology 本体与语义事实](15_ontology.md) |
| 会话、工具权限与工作区 | 16 [会话与回合执行](16_session.md) · 17 [工具执行、审批与沙箱](17_tools_and_policy.md) · 18 [Workspace 与资源操作](18_workspace.md) |
| 多方协作与验收 | 19 [多 Agent 协作](19_multiagent.md) · 20 [目标推进与工作验收](20_goal_execution.md) |
| 能力组合、扩展与资源发现 | 21 [能力组合与替换](21_capability.md) · 22 [Plugin 与 Extension](22_plugin_extension.md) · 23 [Skill 与资源发现](23_skills_resources.md) |

### 数据、部署与外部接口

| 设计范围 | 文档 |
| --- | --- |
| 状态归属、历史恢复与证据留存 | 24 [数据归属与存储布局](24_storage.md) · 25 [会话历史、上下文与恢复](25_continuity.md) · 26 [工作事实与证据留存](26_work_evidence.md) |
| 系统部署、应用宿主与进程管理 | 27 [运行方式与部署拓扑](27_deployment.md) · 28 [AppHost 与 AppService](28_apphost_appservice.md) · 29 [Hosting 进程管理](29_hosting.md) |
| 应用协议、命令与消息传递 | 30 [AppServer 与客户端协议](30_appserver.md) · 31 [命令、RPC 与 Channel](31_commands_channel.md) |
| 运行观测与客户端交互 | 32 [事件、追踪与诊断](32_events_diagnostics.md) · 33 [CLI、TUI 与 GUI 交互](33_clients.md) |

### Rust 工程设计

第 34 至 36 篇提出 Rust 实现方案和兼容性验证计划。方案尚待验证，涉及语言、依赖和运行环境的选择仅适用于 Rust 工程。

34 [Rust 工程结构与依赖](34_rust_workspace.md) · 35 [Rust 执行与资源管理](35_rust_runtime.md) · 36 [接口、配置与数据兼容](36_rust_compatibility.md)

## 四、设计依据

- [产品战略](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/strategy/strategy.md)与[产品路线图](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/strategy/loushang-product-surfaces-and-roadmap.md)定义产品定位、目标和演进方向。
- [架构原则](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/loushang-architecture-principles.md)与[架构总览](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/architecture-overview.md)说明通用机制、领域产品及其协作关系。

---

[产品定位与目标 →](01_product_definition.md)
