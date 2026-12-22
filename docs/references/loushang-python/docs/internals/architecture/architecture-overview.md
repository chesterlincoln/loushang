# Loushang 架构总览（AOD）

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/architecture-overview.md)

## 适用范围

本架构总览文档描述 Loushang 的顶层技术架构。产品战略、使命和定位见 [Loushang 产品战略](../strategy/strategy.md)。各子系统和组件的详细设计见其各自的架构范围文档。

## 架构概述

Loushang 是面向复杂 AI 工作的模块化单体运行时平台：模型负责推理，Agent 负责模型与工具的执行循环，Harness 管理执行过程，Method 定义工作契约，HarnessWork 记录权威的工作履约事实，Product 将这些能力组合为用户体验，AppHost 负责显式的跨 Product 路由及限定作用域的 Product Runtime 生命周期。

## 事实及其权威来源

Loushang 区分以下五个层面：

| 层面 | 含义 |
| --- | --- |
| Conversation / Transcript（会话 / 会话记录） | 交互历史与面向模型的记录 |
| Runtime Event（运行时事件） | Agent/Harness 运行时发出的执行事实 |
| Work Event（工作事件） | 权威的业务履约事实 |
| Ontology Fact（本体事实） | 具有版本的语义事实及可重建的投影 |
| Architecture Fact（架构事实） | 观测到的源码、依赖关系、入口及契约测试事实 |

这些层面之间可以通过显式适配器相互投影，但任何一个层面都不能普遍替代其他层面。

## 当前架构

### 产品与运行时调用关系

当前已安装的面向用户的控制台入口均装配 Coding Product。

Coding 的主要执行链路如下：

```text
CLI / TUI / SDK host
  -> loushang.coding Product composition
       -> loushang.harness Session / Host / prepared run
            -> loushang.agent loop
                 -> loushang.ai provider and streaming adapters
            -> tools / policy / approval / sandbox / runtime events
       -> loushang.harnesstui -> loushang.tui
       -> loushang.harnesswork for durable Work lifecycle where selected
       -> loushang.method for method resources and plans where selected
       -> loushang.channel for selected boundary protocols
```

Harness 通过狭窄的预备运行（prepared run）边界调用唯一的 Agent 循环；Harness 不拥有第二套循环。Product 负责最终的策略选择、提示词、呈现方式、领域语言及组件装配。

### 当前顶层模块的职责归属

| 架构范围 | 当前职责 |
| --- | --- |
| `loushang.foundation` | 严格 JSON 及产品无关的可观测性基础设施 |
| `loushang.ai` | 模型、提供商、请求与响应，以及流式输出和工具调用的兼容性 |
| `loushang.agent` | 模型与工具的执行循环、Agent 消息、工具调用及 Agent 事件 |
| `loushang.harness` | 可复用的 Session、Host、工具、策略、审批、沙箱、资源、扩展、运行时、呈现及连续性机制 |
| `loushang.harnesstui` | 产品无关的 Harness 会话交互与 TUI 装配 |
| `loushang.tui` | 终端渲染、输入、布局、界面及回放基础能力 |
| `loushang.method` | 方法资源、编译、固定计划及投影 |
| `loushang.harnesswork` | 持久化 Work 生命周期、权威终态、事件日志、查询及回放 |
| `loushang.work` | 转发至 HarnessWork 的兼容层 |
| `loushang.channel` | Work/运行时视图的边界值，以及范围有限的 JSONL 分帧和传递适配器 |
| `loushang.coding` | Coding Product 语义、LSP/Arch 能力、提示词、产品工具、CLI 及最终 UI 装配 |
| `loushang.ontology` | 有版本的语义模式、不可变事实及来源信息、投影和类型化查询 |
| `loushang.hosting` | H0--H6.4 产品无关的进程、端点、子会话和私有托管准备机制，具有 Linux/Windows 验证依据；Harness 默认不启用这些机制 |
| `loushang.apphost` | Product 目录与路由、规范化的实时绑定运行时，以及嵌入式、前台托管和显式受管应用生命周期 |
| `loushang.appserver` | A0.4 结构化 Product 端口、G11 严格协议及与传输无关的客户端契约，以及显式装配的 G14 前台 stdio 和 G16 经认证的回环连接 |
| `loushang.appservice` | G11 产品无关的具名 mux、托管 Session、附着及进程内 AppClient 语义；G12 仅从可选的 AppHost 应用边缘装配这些能力 |

只要 Python 源码仍存在于 `loushang.resource` 中，它就作为 Harness 资源职责之上的小型兼容层出现在生成的物理依赖图中。已经退役的空目录不属于架构范围。

### 当前模块的语义关系图

下图展示经过解释的职责归属及主要运行时链路，并非精确的物理导入图。

```mermaid
flowchart TD
    CODING["Coding Product"]
    HARNESS["Harness"]
    AGENT["Agent"]
    AI["AI"]
    HTUI["HarnessTUI"]
    TUI["TUI"]
    HWORK["HarnessWork"]
    WORK["Work compatibility"]
    METHOD["Method"]
    CHANNEL["Channel"]
    ONTOLOGY["Ontology"]
    HOSTING["Hosting H0-H6.4\ndefault-dark local mechanism"]
    APPHOST["AppHost\nforeground and managed application composition"]
    APPSERVER["AppServer G11/G14/G16\nprotocol + client contract\n+ explicit connection edges"]
    APPSERVICE["AppService G11\nin-process hosted semantics"]
    FOUNDATION["Foundation"]

    CODING -->|composes| HARNESS
    HARNESS -->|prepared run| AGENT
    AGENT -->|model calls| AI
    CODING -->|conversation UI composition| HTUI
    HTUI -->|terminal primitives| TUI
    CODING -->|optional durable work binding| HWORK
    WORK -->|compatibility namespace| HWORK
    CODING -->|optional plans and resources| METHOD
    CODING -->|selected boundary adapters| CHANNEL
    CHANNEL -->|work/runtime contracts| HWORK
    ONTOLOGY -->|strict values| FOUNDATION
    HARNESS -->|explicit default-dark Worker adapter| HOSTING
    CODING -->|default-dark Product integration| APPHOST
    APPHOST -.->|structural ports and explicit connections| APPSERVER
    APPHOST -->|explicit hosted application composition| APPSERVICE
    CODING -->|explicit hosted Session adapter| APPSERVICE
    APPSERVICE -->|typed contract| APPSERVER
    HTUI -.->|explicit Hosted Mux AppClient| APPSERVER
```

Hosting 有一个私有的 Harness Worker 消费接口，但 Current 仍为默认配置，已安装的 Product 或原生 Worker 配置均不激活该接口。AppHost G8 基于精确的 Worker 回执提供 Coding 所负责的 Product 集成。G10 金丝雀验证显式装配了该集成。
G11 分别实现 AppServer 的严格协议与客户端契约、产品无关的进程内 AppService 语义、一个 Coding 托管适配器，以及显式的 Harnesstui Hosted Mux 配置。G12 通过可选的 AppHost 应用所有者与 Coding 负责的前台 Session 解析器显式装配这些语义。已安装的默认路由均不选择该配置。

AppServer 为调用方所拥有的前台 stdio（G14）提供有界分帧，以及使用私有连接记录目录的认证回环连接（G16）。这些模块在被导入时不会主动运行。AppHost 负责应用装配及生命周期。Coding 通过 `loushang-hosted` 暴露 G14，通过 `loushang-mux` 暴露 G16，以及通过 `loushang-hosted-tui` 暴露 G17 前台客户端。独立的 `lmux` 命令使用 AppHost 的受管部署。`lmux new` 可以启动或复用服务，`lmux attach` 绝不会隐式重启服务。默认的 `loushang` 和 `loushang-tui` 路由不启动 AppServer 监听器。

Python 的直接与传递导入关系不同于这一语义视图。在对物理依赖作出判断之前，应查阅生成的 Current 依赖图。

### 嵌套的架构范围

当前已经建立的嵌套范围包括：

- `coding.lsp`：由 Coding 负责的语义代码智能 Product Capability；
- `coding.arch`：由 Coding 负责的确定性仓库架构分析 Product Capability；
- `harness.multiagent`：由 Harness 负责的技术性子 Agent 执行与协调能力。

它们负责自身的内部架构，但不成为顶层子系统。其所在位置与同级依赖项由父架构范围管理。

## 已接受的目标架构

已实现的 G13 托管连续性功能在获准的精确根目录下增加了一个可选的单写入方 AppService 协调记录。全新启动的 AppHost 应用仅恢复期望的 MuxSpace/成员标识，并在当前代（generation）下重新打开规范化的 Product Session。G14/G16 增加各自独立获得接受的连接及部署契约，分别由 [AppServer](appserver/README.md) 和 [AppHost](apphost/README.md) 跟踪。这些契约的接受范围不包括更广泛的 Hosting 服务控制、正在进行的执行恢复或默认启用。上述扩展需要各自独立获得接受的契约。

已接受的目标方向包括：

- Resume 将可读取的历史事实与当前执行权限分开；[ARD-004](decisions/accepted/ARD-004-resume-history-and-current-authority.md)、[ARD-005](decisions/accepted/ARD-005-resume-continuation-commit.md) 和 [ARD-006](decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md) 分别接受同一 ID 的继续执行、随一条消息提交 Binding 及证据、以及单个 Product binding 内的托管就绪。实时准入、恢复和后台性能仍未完善；
- Product 到 Harness、Agent、AI 的单向主链路保持不变；
- Harness 机制保持产品无关，Product 保留领域策略与最终装配职责；
- Method 定义所需的工作结构，而 HarnessWork 负责实际 Work 履约事实与终态结果；
- 能力依赖、绑定、Mount 生命周期及图投影使用已实现的 Harness Planner/Binder/Runtime/Projector 职责方，不创建全局可变的服务定位器；Product Capability 的逐步接入及刷新语义仍有明确的边界；
- Channel 仅根据得到证实的边界协议需求扩展，不成为每次 Session 交互的强制总线；
- Ontology 通过具有版本的事实、不可变投影和类型化查询演进，不成为 Product 或 Work 状态的通用外观层；
- Hosting 负责产品无关的本地进程、继承式对等通信端点及原子子会话机制，而 Harness 保留 Policy、Approval、Sandbox、Worker 协议及领域发布权限；
- AppHost 负责获准的跨 Product 目录、路由、规范化的作用域内 Product Runtime 绑定及部署配置选择，其核心保持独立，不依赖具体 Product、AppServer、Hosting 或 UI 框架；
- AppServer 负责客户端安全可用的契约，而 AppService 独立负责基于注入 Product 端口的托管 Session/MuxSpace 协调；两者均不负责 Product 策略、AppHost 生命周期、Hosting 或呈现状态；
- AI、Agent、TUI 及其他可复用的范围保持狭窄的公共契约并独立演进。

[Harness 能力图](harness/current-owner-map.md) 定义了规划、绑定、运行时职责归属及投影。
