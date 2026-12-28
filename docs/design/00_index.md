# Loushang 设计文档索引

这套文档以修复失败的测试为例，说明 Loushang 如何从日常问答推进到可验收的交付。跟随同一个案例，可以看到用户怎样改变要求、系统如何控制执行、复核者从哪里取得证据。

## 阅读路径

- **了解系统组成**　先读 [产品定位与目标](01_product_definition.md) 和 [总体架构设计](06_architecture_overview.md)，再用 [子系统职责与依赖关系](07_subsystems.md) 核对组件边界。
- **跟踪一条用户消息**　从 [会话与回合执行](16_session.md) 进入 [Agent 执行循环](09_agent.md)，对照 [工具执行、审批与沙箱](17_tools_and_policy.md) 和 [事件、追踪与诊断](32_events_diagnostics.md) 看权限与结果。
- **理解复杂工作如何交付**　依次读 [Method 工作方法](13_method.md)、[HarnessWork 与 Goal](14_harnesswork.md)、[目标推进与工作验收](20_goal_execution.md) 和 [工作事实与证据留存](26_work_evidence.md)。
- **判断断线后还能做什么**　从 [运行方式与部署拓扑](27_deployment.md) 确认进程是否仍在运行，再查 [AppHost 与 AppService](28_apphost_appservice.md) 和 [会话历史、上下文与恢复](25_continuity.md)。

## 文档清单

| 主题 | 文档 |
| --- | --- |
| 系统定位与边界 | 01 [产品定位与目标](01_product_definition.md)　·　02 [使用场景与系统边界](02_system_context.md) |
| 核心概念与领域模型 | 03 [术语与概念定义](03_glossary.md)　·　04 [领域模型与生命周期](04_domain_model.md) |
| 总体架构 | 05 [架构设计原则](05_architecture_principles.md)　·　06 [总体架构设计](06_architecture_overview.md)　·　07 [子系统职责与依赖关系](07_subsystems.md) |
| 模块设计 | 08 [AI 模型接入](08_ai.md)　·　09 [Agent 执行循环](09_agent.md)　·　10 [Harness 执行管理](10_harness.md)　·　11 [Product 与 OEM 装配](11_product_oem.md)　·　12 [Coding 产品架构](12_coding.md)　·　13 [Method 工作方法](13_method.md)　·　14 [HarnessWork 与 Goal](14_harnesswork.md)　·　15 [Ontology 本体与语义事实](15_ontology.md) |
| 运行架构 | 16 [会话与回合执行](16_session.md)　·　17 [工具执行、审批与沙箱](17_tools_and_policy.md)　·　18 [Workspace 与资源操作](18_workspace.md)　·　19 [多 Agent 协作](19_multiagent.md)　·　20 [目标推进与工作验收](20_goal_execution.md) |
| 扩展机制 | 21 [能力组合与替换](21_capability.md)　·　22 [Plugin 与 Extension](22_plugin_extension.md)　·　23 [Skill 与资源发现](23_skills_resources.md) |
| 状态与数据架构 | 24 [数据归属与存储布局](24_storage.md)　·　25 [会话历史、上下文与恢复](25_continuity.md)　·　26 [工作事实与证据留存](26_work_evidence.md) |
| 部署架构 | 27 [运行方式与部署拓扑](27_deployment.md)　·　28 [AppHost 与 AppService](28_apphost_appservice.md)　·　29 [Hosting 进程管理](29_hosting.md) |
| 接口、协议与交互 | 30 [AppServer 与客户端协议](30_appserver.md)　·　31 [命令、RPC 与 Channel](31_commands_channel.md)　·　32 [事件、追踪与诊断](32_events_diagnostics.md)　·　33 [CLI、TUI 与 GUI 交互](33_clients.md) |
| Rust 工程设计 | 34 [Rust 工程结构与依赖](34_rust_workspace.md)　·　35 [Rust 执行与资源管理](35_rust_runtime.md)　·　36 [接口、配置与数据兼容](36_rust_compatibility.md) |

## 适用范围与版本

第 01 至 33 篇基于 [Python 版 a52b07cee197](https://github.com/zhnt/loushang/tree/a52b07cee19785948dbadad3b21147cef5239f7b) 及[中文参考材料 5a39d82bdc32](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/README.md)。各篇末尾列出相关材料，摘编中保留对应的上游链接。文档描述架构约束，已接受的目标仍可能只在特定入口或平台实现。

第 34 至 36 篇提出 Rust 工程建议。包名、实现方式和验证计划均可调整，尚未据此编写或测试 Rust 实现。

## 待讨论的两项设计选择

| 议题 | 本版所用基准 | 若要改变，需明确什么 |
| --- | --- | --- |
| 未装配任何 Product 时能否持续对话 | AppHost 按明确的产品身份建立会话绑定 | 默认策略、会话身份、资源权限和恢复由谁负责 |
| 能否把整个 Agent 循环作为插件替换 | Agent 管理唯一循环，通过行为接口扩展 | 如何保持事件顺序、工具约束、取消和子 Agent 行为一致 |

**设计依据**　[产品战略](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/strategy/strategy.md) · [架构总览](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/architecture-overview.md) · [架构原则](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/loushang-architecture-principles.md)

---

[产品定位与目标 →](01_product_definition.md)
