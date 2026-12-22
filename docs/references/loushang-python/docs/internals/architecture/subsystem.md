# Loushang 子系统

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/subsystem.md)

## 适用范围

本文档定义 `loushang` 的顶层架构范围及其职责边界。
它关注系统分工，不展开实现细节、类型系统或边界协议。

当前精确的 Python 包与静态导入关系由
[当前观测到的包依赖关系](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/generated/current-package-dependencies.md)
生成；本文不复制该物理事实图。

## 子系统清单

当前已落地的核心包级子系统包括：

- `loushang.ai`
- `loushang.agent`
- `loushang.channel`
- `loushang.harness`
- `loushang.harnesstui`
- `loushang.coding`
- `loushang.method`
- `loushang.tui`
- `loushang.harnesswork`
- `loushang.work`（仅转发旧接口，兼容已有调用方）
- `loushang.apphost`（应用装配、路由与生命周期）
- `loushang.appserver`（客户端契约、协议与传输适配）
- `loushang.appservice`（托管 Session、MuxSpace 与连接协调）

`loushang.appservice` 是 G11 落地的独立应用语义范围，只负责托管 Session、
MuxSpace 与逻辑附着协调，不负责 AppServer 传输、AppHost 生命周期
或 Product 实现。

当前已落地的支撑包包括：

- `loushang.foundation`
- `loushang.ontology`
- `loushang.hosting`（H0--H6.4 本地进程、端点及子会话机制；
  Harness 消费方保持默认不启用）

`loushang.resource` 是指向 Harness 资源职责方的小型兼容包，
不是新的顶层架构范围。`loushang.runtime`、`loushang.protocol` 和
`loushang.observability` 已退出源码所有权；空目录不构成架构范围。
跨产品宿主、适配器及命令基础层归属 `loushang.harness`，见
[ARD-002：Harness 产品适配器基础层](./agent/ARD-002-harness-product-adapter-substrate.md)。

目标产品线概念包括：

- `loushang.design`
- `loushang.research`
- `loushang.ppt`
- `loushang.cowork`

`loushang.channel` 已有对应 Python 包实现。Product 命令
JSONL 由 `loushang.harness.host.rpc` 拥有；Channel 的 `rpc_jsonl` 是独立的
Work/运行时视图边界适配器。两者不互相包装，也不共享命令表。

### 嵌套架构范围

顶层范围可以拥有独立黑盒边界和内部组件模型的嵌套范围，例如：

- `coding.lsp` 和 `coding.arch` 由 Coding Product 拥有；
- `harness.multiagent` 由 Harness 拥有。

嵌套范围不因拥有独立文档目录或 Capability ID 就自动成为顶层子系统。
父级负责所在位置、装配策略及同级依赖；子级负责自己的契约、
组件和证据。

## 子系统职责

### loushang-foundation

产品无关、只依赖 Python 标准库的共同底座。当前规范实现是：

- `loushang.foundation.json`，负责唯一的严格 `JSONValue` 值代数、校验、复制
  与编码；
- `loushang.foundation.observability`，负责日志上下文、问题记录、追踪及调试事件、接收端路由、运行时配置与运行时身份。

旧顶层源码职责方 `loushang.protocol` 和 `loushang.observability` 已退出；调用方直接
使用上述规范化的职责方。Foundation 不负责 Product 策略、Agent/Harness 编排、
Work 权威事件、Channel 模式，或者为诊断投影之外的新传输协议模式提供任意
Python 对象到 JSON 的容错转换。

### loushang-ontology

Ontology 按 Schema 声明状态归属，将选定的 Fact 与已映射的来源快照物化成只读投影。查询读取同一份不可变快照，构建时的输入与查询时的新鲜度分开表示。

- 本体持有的状态通过带条件检查的 Fact 批次提交，外部来源持有的状态由 Product 负责集成。派生状态不可直接写入。
- Schema v4 定义 Action，Deployment Profile v2 锁定来源实例、适配器及可选身份映射。SQLite v3 保存物化输入和来源信息。
- Ontology 核心不依赖 Harness、HarnessWork、Agent、AI、Channel 或 Product。授权与外部适配器执行留在 Product 边界。

具体能力范围见 [Ontology](./ontology/README.md)，存储格式见 [ARD-005](./ontology/ARD-005-source-aware-sqlite-v3.md)，写入边界见 [ARD-012](./ontology/ARD-012-authority-aware-action-planning-and-product-hosted-write-back.md)。

### loushang-hosting

产品无关的本地子进程执行机制范围。H0--H6.4 已实现不可变
启动及会话契约、Process/Endpoint/Child Session 职责方、Linux/Windows 平台后端、不透明的受管准备机制，以及 Harness Worker 的窄适配。
适配仍由显式职责方选择器控制，Current 是默认值，没有 Product/原生 Worker
激活或同一次启动的跨职责方回退。

接受的目标依赖方向是 `Harness -> Hosting -> local OS`。Hosting 不依赖 Harness、
Product、Plugin、Worker、AppHost 或 AppServer，也不拥有 Policy、Approval、
Authorization、Sandbox、协议、领域发布、日志保留或持久化 Session 状态。
后续 Product/原生 Worker 激活仍必须由 PLC9C5 提供独立的产品、恢复、跨入口和平台
证据。详见
[Loushang Hosting 架构](./hosting/README.md) 和
[ARD-002：Hosting 的顶层位置](./decisions/ARD-002-hosting-top-level-placement.md)。

### loushang-apphost

跨 Product 的进程内 Platform Host 范围。AppHost 负责获准的 Product 及配置目录、显式 Product 路由、每 Session 唯一的作用域内 Product Runtime 绑定、
交付配置选择，以及进程级准入屏障和有序释放。

AppHost 通过注册表维护每个 Session 的唯一绑定。嵌入模式和托管模式共用该边界。显式的短生命周期子进程入口独立于普通 Coding CLI、TUI 和 SDK。

AppHost 核心不依赖 Harness、Hosting、AppServer、AppService、UI 框架或
具体 Product。可选 `apphost.hosted` 使用 AppServer 的结构化端口。
显式前台和受管集成负责连接与应用装配，位于核心外观层之外。
Harness、Hosting、AppServer 和 AppService 不反向依赖 AppHost。详见
[AppHost 架构](./apphost/README.md)、
[AppServer 结构化端口](./appserver/README.md) 和
[ARD-003：AppHost 的顶层位置](./decisions/ARD-003-apphost-top-level-placement.md)。

### loushang-appserver / loushang-appservice

AppServer 拥有客户端可用的应用契约、严格编解码器和传输无关的
`AppServicePortV1`（兼容名称 `AppClientV1`）。G14 在调用方提供的前台 stdio
上处理协议帧。G16 使用调用方指定的私有连接记录目录，显式绑定本地环回监听器
或连接指定端点。导入模块不会启动连接。AppHost 负责应用装配和生命周期，
其托管绑定器通过 A0.4 结构化 Product 端口接入。

AppService 是独立且产品无关的应用语义职责方，负责具名 MuxSpace、
托管 Session、成员关系修订版本、附着快照及游标屏障，以及每个附着关系的有界逻辑邮箱。它只依赖 AppServer 契约和注入的托管 Session 端口，不依赖 Harness、具体 Product、AppHost、Hosting、Harnesstui 或
TUI。Coding 适配器是允许同时依赖 AppService 端口、公共 Harness Session API 与不可变 AppHost Session 信封的 Product 外缘；Harnesstui Hosted Mux 配置只依赖 AppClient 契约。

G11 提供显式的进程内托管配置。G14 的 `loushang-hosted` 提供前台 stdio
入口，G16 的 `loushang-mux` 提供显式本地部署入口，G17 的
`loushang-hosted-tui` 提供前台客户端。`lmux` 使用 AppHost 的受管部署。
`lmux new` 可以启动或复用服务，`lmux attach` 不会隐式重启离线服务。
默认 `loushang` / `loushang-tui` 路径不启动 AppServer 监听器。详见
[AppServer 架构](./appserver/README.md)、
[AppService 架构](./appservice/README.md) 和
[G11 进程内托管应用](./appserver/hosted-application-g11.md)。

### loushang-ai

模型接入、统一调用与流式语义层。

负责：

- `model` 抽象
- 统一 AI 调用入口
- `provider` 适配
- 流式输出协议
- 工具模式、工具调用及工具结果消息语义
- 与上游模型 API 的能力映射

不负责：

- `Agent` 生命周期
- 工具编排策略
- 工具执行调度
- 工具执行钩子策略
- 边界协议建模

### loushang-agent

Agent 运行内核。

负责：

- `Agent`
- `AgentLoop`
- `AgentMessage`
- `AgentEvent`
- `AgentTool`
- `AgentContext`
- `AgentState`

不负责：

- 提供商接入细节
- Agent 预备运行契约
- UI 渲染
- 跨边界传输
- coding / design / research / ppt / cowork 产品语义
- Work / Method 投影语义

### loushang-harness

跨产品的产品适配器基础层。它在唯一 Agent 预备运行契约
之上组合产品无关的运行时、Session、Conversation、Transcript、Context、
Tools、Policy、Approval、Sandbox、Capability、Host、Events、Continuity 和
Workspace 机制。完整的当前职责归属以
[Harness 当前职责归属图](./harness/current-owner-map.md) 为准。

负责：

- `AgentRunSpec`
- `AgentRunResult`
- `run_agent()`
- 无界面的 Agent 运行编排
- 运行时取消、重试及调度、Runtime Profile 解析与绑定
- Session 生命周期、会话仓库、会话记录、上下文打包与回放
- 工具编写与托管、Policy、Approval、Sandbox 及执行配置机制
- 资源、扩展、能力与作用域内激活
- 产品无关的适配器、宿主、CLI、事件、呈现、诊断、连续性及工作区契约
- 命令及效果值对象，例如 `loushang.harness.commands`

不负责：

- `Agent` 生命周期
- 底层 Agent 循环职责归属
- coding / design / research / ppt / cowork 产品语义
- Coding 命令目录、命令处理器、斜杠命令解析或命令执行策略
- Work / Method 投影语义
- 提供商认证及默认模型持久化
- TUI 渲染循环、布局、输入或屏幕状态

`loushang.harness` 位于底层 Agent 循环之上，依赖 `loushang.agent` 并
复用现有循环，不另写第二套循环。`loushang.agent` 不依赖
`loushang.harness`。`AgentRunSpec`、`AgentRunResult` 和 `run_agent()` 是唯一
预备运行契约，不引入第二套 `HarnessRunSpec`。原
`src/loushang/agent/harness` / `loushang.agent.harness` 兼容路径已删除；
新代码应从 `loushang.harness` 导入。详见
[Agent、Harness 和产品适配器的职责边界](./agent/ARD-001-agent-harness-and-product-adapters.md)
和
[Harness 产品适配器基础层](./agent/ARD-002-harness-product-adapter-substrate.md)。
Agent 循环由 `loushang.agent` 拥有，其扩展形态为固定骨架加
`AgentLoopConfig` 注入端口，不做可替换插件；此跨 `agent`/`harness` 所有权的
决策记录于
[ARD-001：Agent 循环的职责归属与扩展形式](./decisions/ARD-001-agent-loop-ownership-and-extension-shape.md)。
共享能力与 Product 的职责边界见
[Loushang Harness 架构](./harness/README.md)。

### loushang-channel

边界协议与传输层。该源码包已落地，并保持为由 Product 宿主端口
注入业务操作的传输优先的层。

当前负责：

- `WorkOperation` / `WorkEvent` 和已投影 `RuntimeEventView` 的边界值契约
- JSONL 信封及分帧与严格传输值
- 请求与响应关联
- 已接受的 ACK 与随后到达的事件传递
- 当前 `rpc_jsonl` 适配器

目标扩展包括能力协商、交互请求及响应、订阅游标及恢复，以及按需求增加的进程内、IPC、HTTP/WebSocket 等适配器。
这些目标能力不能当作当前已实现事实。

不负责：

- Agent 内核状态机
- 本地 UI 组件实现
- 方法层调度
- coding / design / research / ppt / cowork 产品内部 Session
- 产品适配器注册之外的业务执行

`channel` 可以服务 TUI、WebUI、AppUI、SDK 宿主和 RPC 客户端，但不是所有
Session/App 操作的强制总线。它承载选定的 `WorkOperation` / `WorkEvent` 和
已完成产品投影的 `RuntimeEventView`；具体 Product 适配器由宿主装配，
Channel 不解释或产生该视图，也不拥有 Work/Session 权威事实。

### loushang-tui

通用终端 UI 基础层。

负责：

- 提示输入、编辑器、工具栏及终端输出等交互原语
- 按键绑定、历史及 TTY 回退等终端交互能力
- 真实终端滚动历史与临时输入编辑器的协调
- 为产品适配层提供可复用的终端 UI 基础构件
- 渲染规划、终端操作、诊断和性能预算
- 产品无关的终端回放、场景套件及产物机制

不负责：

- Agent 内核语义
- 提供商接入
- 方法层定义
- Coding 会话及运行时语义
- Coding 特有的模型、工具及诊断策略

相关文档：

- [Loushang TUI 架构](./tui/README.md)
- [终端回放 Harness](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-010-terminal-playback-harness.md)

### loushang-harnesstui

Harness 会话契约与通用 TUI 之间的产品无关的装配层。它可以同时依赖 `loushang.harness` 和 `loushang.tui`，但二者都不反向依赖
它；它也不得依赖 `loushang.coding`、AI 提供商或 Product 策略。

负责：

- 中立会话快照及事件到 TUI 记录、界面及状态的投影
- 会话输入、队列、中止/引导/后续消息及审批呈现路由
- 会话记录读取器、工具记录、设置/选择/界面等共享交互
- 不依赖 Agent 的中立会话端口，以及可选 Agent 绑定配置
- 基于中立端口的直接渲染、解码后输入及屏幕循环回放
- 回放会话状态、已路由动作及终端产物的组合证据

不负责：

- 终端解码/渲染循环/终端写入内核
- Harness Session、Conversation 或 Work 的权威状态
- Coding 意图、提示词、工具策略、模型选择策略或最终 Product 文案
- 第二套 Agent 循环、会话持久化或会话记录渲染器

相关文档：

- [Loushang Harness TUI 架构](./harnesstui/README.md)

### loushang-method

方法层。

负责：

- `skill`
- `MethodDescriptor`
- `MethodPlan`
- `MethodStep`
- `MethodProjection`
- 方法资源加载
- 固定方法编译
- `guidance`
- `work product`
- 方法元与投影关系

不负责：

- 底层模型接入
- 边界协议承载
- TUI 交互实现
- 通用 Work 生命周期
- 普通产品轮次的强制执行路径

`method` 是可选的结构化工作组织层。产品线可以在计划式、引导式、分阶段工作流中使用 `method`，但轻量轮次可以直接使用 `loushang.harness` 和
Product Session；只有被接受为持久业务承诺的运行才需要 HarnessWork。

### loushang-harnesswork / loushang-work 兼容层

`loushang.harnesswork` 是可选的跨产品持久履约扩展。它接受具有可判定终局的业务意图，
并负责运行事实、事件日志、运行和步骤投影。计划投影、日志检查及 Session 集成也归属 HarnessWork。`loushang.work` 仅转发兼容接口，见 [HarnessWork](./harnesswork/README.md)。

负责：

- `WorkOperation`
- `WorkRun`
- `WorkEvent`
- `ArtifactRef`
- 交付物引用及工作产物投影
- Work 事件日志
- 计划及步骤生命周期投影
- 方法运行回放及检查的基础语义

不负责：

- Coding 特有的工具策略
- 方法资源编译
- TUI 呈现
- 外部传输
- coding / design / research / ppt / cowork 产品语义

HarnessWork 是 coding、design、research、ppt、cowork 等产品线共享的业务工作抽象。
Method 可选；选用 Method 时，Work 拥有编译后计划的一次真实履约。它不依赖这些
产品线，也不依赖 `method` 类型。

详细边界、状态机和 SPEM 2.0 对齐关系参见
[HarnessWork](./harnesswork/README.md)。

交付物分层规则：

- `method` 定义预期交付物，即结构化工作“应该产出什么”
- `work` 记录实际交付物引用，即“实际产出了什么、在哪里、状态如何”
- `coding` / `design` / `research` / `ppt` / `cowork` 定义具体交付物类型、内容、
  加载、渲染、校验和物化逻辑

因此 `work` 层优先引入 `ArtifactRef`，而不是抽象 `Artifact` ABC。若未来需要
统一加载或渲染行为，应通过提供方或协议接口扩展，不把产品行为塞进
`work`。

### loushang-coding

面向 Coding 场景的产品装配层。

负责：

- 默认工具
- 默认策略
- Coding 工作流
- CLI 入口
- 与 `harnesstui`、`tui`、`method`、`harnesswork` 和 `channel` 的产品化集成
- 产品特有的 Host/RPC 绑定与投影
- `coding.lsp` 与 `coding.arch` Product Capability
- `loushang.coding.ui` 终端产品适配层
- 最终 Session/UI 装配及终端绑定

不负责：

- 通用模型协议定义
- Agent 核心类型系统
- 通用边界协议定义
- 通用终端 UI 基础构件

`coding` 可以直接依赖 `loushang.harness` 处理轻量 Coding 轮次；只有被受理为持久
业务承诺的工作才进入 `harnesswork`，其中需要结构化或引导式方法的工作再选择性消费
`method`。

## 分层关系

当前 V1 Coding 产品的主链路为：

```text
loushang.coding
  -> loushang.harness
  -> loushang.agent
  -> loushang.ai
```

相邻集成链路为：

```text
loushang.method -> Product adapter -> loushang.harnesswork
loushang.coding.adapters.harnesswork -> loushang.harnesswork
loushang.channel.adapters.harnesswork -> loushang.harnesswork
loushang.coding.ui -> loushang.coding feature-local TUI adapters
loushang.coding.ui -> loushang.harnesstui -> loushang.tui
loushang.coding feature-local TUI adapters -> loushang.harnesstui
```

跨产品执行目标链路为：

```text
loushang.ai
  <- loushang.agent

loushang.agent
  <- loushang.harness
  <- loushang.coding / loushang.design / loushang.research / loushang.ppt / loushang.cowork
```

跨产品工作抽象链路为：

```text
loushang.method
  -> Product Work Preparer, only for structured work
  -> loushang.harnesswork

loushang.coding / loushang.design / loushang.research / loushang.ppt / loushang.cowork
  -> Product Work Preparer
  -> loushang.harnesswork
```

长期目标边界为：

```text
external host/client
  -> embedded host or AppService
      -> Product Session binding -> loushang.harness
      -> Product Work Preparer -> loushang.harnesswork
           -> Product Work Executor -> loushang.harness
```

轻量 Session 轮次与受理后的结构化 Work 是显式不同的路径；并非所有
Product 轮次都必须经过 `channel`、`work` 或 `method`。`channel` 是可选的
操作及事件边界，不是 Product 运行时的统一入口。Product 本身承担领域
语义，长期目标不再引入独立的 `DomainApp` 运行时。

其中：

- `ai` 提供模型接入能力
- `agent` 提供运行语义
- `harness` 提供跨产品预备运行契约以及产品无关的宿主、适配器及命令基础层
- `harnesstui` 提供跨产品的 Harness/TUI 会话交互与
  呈现装配，以及基于中立端口的会话输入、
  渲染及屏幕循环回放测试；可依赖 `harness` 和 `tui`，不可依赖
  `coding`
- `channel` 提供选定的操作及事件、订阅、关联和回放边界，不承担通用
  Product 路由或传输及运行时总线职责
- `tui` 提供通用终端交互原语、渲染及终端诊断与确定性回放基础层
- `method` 提供可选的方法组织、计划及投影
- `work` 提供业务 Work 受理、运行终态、事件、日志与投影
- `coding` 提供 Coding 产品装配；功能局部适配器解释 Coding 语义，
  `loushang.coding.ui` 只保留最终 UI 装配、具体界面及终端绑定
- `design`、`research`、`ppt`、`cowork` 是目标产品线概念，和 `coding` 并列，而不是
  `work` 或 `agent` 的子层

## 依赖管理

本节只定义稳定的依赖规则；精确的当前导入关系见生成的
[包依赖图](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/generated/current-package-dependencies.md)。

顶层规则是：

- Foundation 不依赖 AI、Agent、Harness、Work、Channel、Ontology 或 Product；
- Hosting H0 只依赖 Python 标准库；目标资源职责方同样不得依赖 Harness、
  AppHost、AppServer、Plugin、Worker 或 Product；
- AI 只消费产品无关的基础能力，不依赖 Agent 或上层运行时；
- Agent 可以依赖 AI，但不依赖 Harness、Work、Method、TUI 或 Product；
- Harness 可以通过受控配置依赖 Agent/AI 契约，但不依赖 Product、
  HarnessWork、Method、Channel、HarnessTUI 或 TUI；
- Harness 可通过显式适配器依赖 Hosting 的稳定公共接口；Hosting 不得
  反向依赖 Harness；
- HarnessWork 位于 Harness 之上，不把 Work 职责归属反向注入 Harness；
- HarnessTUI 可以依赖 Harness 与 TUI，但不依赖 Coding；
- Product 位于装配根，可以依赖其选择的稳定公共契约；
- Ontology 核心保持仅依赖 Foundation，不反向拥有 Product、Harness 或 Work 类型。

Product 实现范围为同级关系。跨 Product 协调需要显式的宿主、Work、Channel 或其他已接受的边界；Product 不得仅为方便而相互导入。

嵌套范围之间的新同级依赖由最近共同父级批准。例如未来
`coding.arch -> coding.lsp` 的可选语义事实契约必须同时进入
Coding 依赖图、消费方及提供方端口和架构测试，不能
由任一子范围单方面建立。

Channel 当前承载其已接受的 Work/运行时视图边界值、分帧、关联及传递适配器。它不是所有 UI、SDK、Session 或 Product 操作的强制总线；
能力协商、通用交互及更广泛的传输只有在对应 Target
被接受并实现后才进入 Current。

## 循环边界

`loushang` 有多个循环边界，不能合并成一个“大型运行时”：

| 循环 | 职责方 | 职责 | 不负责的事项 |
| --- | --- | --- | --- |
| 提供商流式循环 | `loushang.ai` | 提供商、模型、认证、流协议及上游 API 能力映射 | Agent 状态、产品策略、UI |
| Agent 循环 | `loushang.agent` | 消息及工具调用的轮次执行、底层事件、中止及错误语义 | 产品准备、Work/Method 投影、UI |
| 产品运行循环 | `loushang.harness` 与产品适配器 | 预备运行移交、产品无关的宿主/适配器/生命周期契约、共享引擎 | 第二套 Agent 循环、产品默认值、提供商行为 |
| Work/Method 循环 | `loushang.harnesswork` 与可选的 `loushang.method` | 持久化操作、事件及投影、方法计划或步骤指导 | 模型流式输出、产品 UI、Harness 执行机制 |
| Channel 传递循环 | `loushang.channel` | 已接受的边界分帧、关联及事件传递 | 本地 UI 组件、产品内部细节、Agent 状态机 |
| TUI 渲染循环 | `loushang.tui` 与产品 UI 适配器 | 终端输入、渲染规划、终端操作及产品特有的最终接线 | Agent 循环、提供商行为、Harness 策略、持久化会话记录权威事实 |

这种分工使 `harness`、`tui`、`agent` 和 `ai` 可以并行开发。只有 Harness 变更有意改变稳定的跨边界契约时，才应影响这些模块。否则：

TUI 回放不是另一套运行时循环或第二套会话回放引擎。它以脚本化事件驱动现有的输入、渲染、终端和可选的 HarnessTUI 屏幕循环边界，然后记录语义状态及物理终端证据。其价值恰恰在于测试跨边界顺序，并且不会夺取 Conversation、Session、Work、Product 呈现或实际渲染循环的职责。

- TUI 变更保留在 `loushang.tui` 或 Product 负责的 UI 适配器中。
- Agent 变更保留在 `loushang.agent` 中。
- 提供商、模型及认证变更保留在 `loushang.ai` 中。
- Harness 变更保留在供产品适配器使用的产品无关的契约、共享注册表、生命周期形式及辅助引擎中。
