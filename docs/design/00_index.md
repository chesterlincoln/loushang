# Loushang 设计文档

## 1. Loushang 简介

Loushang 支持人与智能体协作完成复杂工作。它可以独立运行，供个人和组织直接使用，也可以作为通用框架，支持开发者构建不同领域的产品。

## 2. 文档范围

**通用设计（01–33）** 说明 Loushang 的定位、系统边界、架构和运行机制，明确各模块的职责、接口约定和对外行为。

**Rust 工程设计（34–36）** 说明如何用 Rust 落实通用设计，涵盖工程结构、资源管理和兼容性验证计划。相关方案尚待验证。

## 3. 文档目录

### 系统定位与核心概念

| 文档 | 主要内容 |
| --- | --- |
| [01 Loushang 定位与目标](01_product_definition.md) | 服务对象、核心价值与演进方向 |
| [02 使用场景与系统边界](02_system_context.md) | 用户请求、外部参与方与系统责任 |
| [03 术语与概念定义](03_glossary.md) | 产品、会话、工作与目标等概念的区别 |
| [04 领域模型与生命周期](04_domain_model.md) | 领域对象之间的关系与状态变化 |

### 总体架构

| 文档 | 主要内容 |
| --- | --- |
| [05 架构设计原则](05_architecture_principles.md) | 接口稳定性、扩展边界与可追溯性 |
| [06 总体架构设计](06_architecture_overview.md) | 系统组成、请求路径与模块协作 |
| [07 子系统职责与依赖关系](07_subsystems.md) | 各子系统管理的状态与允许的依赖方向 |

### 执行框架与领域产品

| 文档 | 主要内容 |
| --- | --- |
| [08 AI 模型接入](08_ai.md) | 模型标识、选择与流式调用 |
| [09 Agent 执行循环](09_agent.md) | 模型与工具的调用顺序及运行控制 |
| [10 Harness 执行管理](10_harness.md) | 会话装配、权限检查与资源清理 |
| [11 Product 与 OEM 装配](11_product_oem.md) | 发行配置、领域产品选择与实例管理 |
| [12 Coding 产品架构](12_coding.md) | 软件研发任务的组织与验收 |

### 工作方法、执行与协作

| 文档 | 主要内容 |
| --- | --- |
| [13 Method 工作方法](13_method.md) | 方法选择、计划生成与执行约束 |
| [14 HarnessWork 与 Goal](14_harnesswork.md) | 工作项的状态与目标完成条件 |
| [15 Ontology 本体与语义事实](15_ontology.md) | 多来源事实的关联、查询与追溯 |
| [16 会话与回合执行](16_session.md) | 消息受理、排队与回合控制 |
| [17 工具执行、审批与沙箱](17_tools_and_policy.md) | 操作授权、审批条件与执行隔离 |
| [18 Workspace 与资源操作](18_workspace.md) | 工作区内的文件访问与命令执行 |
| [19 多 Agent 协作](19_multiagent.md) | 任务委派、并发限制与结果汇总 |
| [20 目标推进与工作验收](20_goal_execution.md) | 要求变更、成果验证与完成判定 |

### 能力与扩展

| 文档 | 主要内容 |
| --- | --- |
| [21 能力组合与替换](21_capability.md) | 能力声明、依赖检查与实现替换 |
| [22 Plugin 与 Extension](22_plugin_extension.md) | 插件与扩展的安装、启用与更新 |
| [23 Skill 与资源发现](23_skills_resources.md) | 技能的搜索范围、来源与选择规则 |

### 数据与恢复

| 文档 | 主要内容 |
| --- | --- |
| [24 数据归属与存储布局](24_storage.md) | 数据的写入责任、存储位置与清理条件 |
| [25 会话历史、上下文与恢复](25_continuity.md) | 历史读取、上下文重建与恢复条件 |
| [26 工作事实与证据留存](26_work_evidence.md) | 执行记录、验证结果与原始材料的关联 |

### 部署、接口与客户端

| 文档 | 主要内容 |
| --- | --- |
| [27 运行方式与部署拓扑](27_deployment.md) | 进程归属与连接中断后的工作状态 |
| [28 AppHost 与 AppService](28_apphost_appservice.md) | 应用宿主与服务的分工及多客户端接入 |
| [29 Hosting 进程管理](29_hosting.md) | 子进程与通信端点的生命周期 |
| [30 AppServer 与客户端协议](30_appserver.md) | 客户端请求、消息格式与协议错误 |
| [31 命令、RPC 与 Channel](31_commands_channel.md) | 命令调用、远程操作与事件传递 |
| [32 事件、追踪与诊断](32_events_diagnostics.md) | 运行记录的关联与问题诊断 |
| [33 CLI、TUI 与 GUI 交互](33_clients.md) | 不同客户端的操作方式与行为一致性 |

### Rust 工程设计

| 文档 | 主要内容 |
| --- | --- |
| [34 Rust 工程结构与依赖](34_rust_workspace.md) | Cargo 工作空间、包划分与依赖检查 |
| [35 Rust 执行与资源管理](35_rust_runtime.md) | 资源所有权、任务取消与资源释放 |
| [36 接口、配置与数据兼容](36_rust_compatibility.md) | 兼容范围、验证方法与判定条件 |

## 4. 参考资料

- [产品战略](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/strategy/strategy.md) · [产品入口与路线图](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/strategy/loushang-product-surfaces-and-roadmap.md)
- [架构原则](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/loushang-architecture-principles.md) · [架构总览](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/architecture-overview.md)
