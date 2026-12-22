# Coding 的系统环境与外部协作

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/loushang-coding-system-context.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/coding/loushang-coding-system-context.md)（机器辅助翻译）

[Coding 架构](README.md)

## 适用范围

本文档将 `loushang.coding` 视为黑盒 Product，并描述了其直接角色，邻接架构作用域，信息流，信任边界和物理载体。Coding 内部和子项能力组件被刻意推迟到自己的文件。

## 定位

Coding 是安装的 Product 装配根。它拥有 Coding 特有意图，提示词，策略选择，工具，能力选择，兼容性投影和最终 CLI/UI 装配。

Coding 从 Harness，Agent，AI，HarnessTUI，TUI，Method，HarnessWork 和 Channel 中消耗了可重复使用的契约。可再利用的机制保留其较低的负责方；Coding 没有重新执行它们，以方便 Product。

## 逻辑系统上下文

```mermaid
flowchart LR
    USER["CLI / terminal user"]
    HOST["Embedding host / SDK consumer"]
    WORKSPACE[("Repository workspace")]

    CODING[["Coding Product"]]
    LSP["coding.lsp child scope"]
    ARCH["coding.arch child scope"]

    HARNESS["Harness"]
    HTUI["HarnessTUI"]
    TUI["TUI"]
    METHOD["Method"]
    HWORK["HarnessWork"]
    CHANNEL["Channel"]

    USER <-->|intent, interaction, presentation| CODING
    HOST <-->|Product API / host control| CODING
    CODING <-->|read, edit, execute, analyze| WORKSPACE

    CODING -->|selects and binds| LSP
    CODING -->|selects and binds| ARCH
    CODING -->|Session, Host, tools, policy, approval| HARNESS
    CODING -->|conversation interaction| HTUI
    HTUI -->|terminal substrate| TUI
    CODING -->|optional method resources and plans| METHOD
    CODING -->|optional durable fulfillment| HWORK
    CODING -->|selected boundary protocol| CHANNEL
```

该图为 information/composition 视图。这不是物理导入关系图。

## 直接参与方

### CLI / 终端用户

提供意向，输入，工作区选择，配置的超载，审批的中断，后续和引导。接收经 Product 投影的消息，工具活动，诊断信息状态，审批请求和终端呈现。

### 嵌入式宿主与 SDK 使用方

通过支持的 Product 条目或宿主接口创建或控制 Coding Product 会话。它不能仅仅通过嵌入 Coding 而获得 Harness 或 Session 内部的进入。

## 直接邻接作用域

### Harness

Harness 是 Coding 的主重用执行基础层。Coding 供应 Product 策略，默认值，提示词，适配器和最后绑定。Harness 用品 Session/Host 生命周期准备运行，工具，policy/approval/sandbox 机制，资源，扩展，事件并共享运行时契约。

Product 命令 JSONL 由 Harness Host/RPC 机制与 Coding 绑定一起执行。这不是 `coding.mode.RpcMode`，也不是 Channel Work JSONL 协议。

### Agent 与 AI

初级执行路径达到 Agent 和 AI 到 Harness：

```text
Coding -> Harness prepared run -> Agent loop -> AI provider stream
```

Coding 可以直接为 Product 级模型选择，兼容性和装配消耗稳定的 Agent/AI 公共值，只要架构关卡允许。它不拥有提供商传输或第二个 Agent 循环。

### HarnessTUI 与 TUI

HarnessTUI 拥有与 Product 无关会话相互作用和呈现装配。TUI 拥有终端渲染，输入，布局，接口和回放机制。Coding 负责各功能内部的解释以及最终的 Product 和终端绑定。

### 工作方法（Method）

Method 提供可选的资源，编译，固定的计划和投影。Coding 将 Method 输出解释为 Product 工作准备或轮次指导。Method 不执行 Coding 工具或拥有 Coding 运行时状态。

### HarnessWork

HarnessWork 拥有被接受的持久化业务操作的生命周期，权威结果，事件日志，查询和回放。轻量级 Coding Session 轮次不需要 HarnessWork。Coding 拥有 Product 意图的适配器，Method 输出和运行时证据进入 Work 语义。

`loushang.work` 前进兼容性导入到 HarnessWork。

### Channel

Channel 拥有被接受的边界值和 JSONL framing/correlation/delivery 适配器。它是可选的，不调解每个本地 Session 或 UI 交互。Coding 为 Channel 边界明确接受的操作和视图提供 Product/Host 适配器。

### Coding LSP 与 Coding Arch

LSP 和 Arch 分别是直接子项架构作用域和 Product 能力。Coding 拥有他们的安放，激活策略，配置来源，工具暴露和同级模块依赖决策。每个子项拥有其内部组件和黑盒契约。

## 有意避免直接依赖的模块

- 通过 AI 负责方契约到达模型提供方；
- 服务端进程在 `coding.lsp` 子项边界内；
- 终端装置和协议在 TUI 的物理边界内；
- Agent 子进程执行内部由 Harness 多 Agent 拥有；
- Work 持久化内部由 HarnessWork 拥有；
- Ontology 只有在需要语义事实时才通过一个明确的 Product/domain 适配器来消耗。

使间接系统远离直接的上下文会防止其物理细节变成 Coding Product 契约。

## 物理系统上下文

```mermaid
flowchart LR
    SHELL["Shell / terminal"]
    EMBED["Python embedding process"]
    CLI["loushang / loushang-tui entrypoints"]
    PACKAGE["loushang.coding Python package"]
    HRPC["loushang.harness.host.rpc"]
    SCREEN["HarnessTUI + TUI screen loop"]
    FS[("Workspace filesystem / Git")]
    LS["Language-server executable"]
    PROVIDER["Model provider API"]

    SHELL --> CLI
    EMBED --> PACKAGE
    CLI --> PACKAGE
    PACKAGE --> HRPC
    PACKAGE --> SCREEN
    PACKAGE <--> FS
    PACKAGE -->|through coding.lsp| LS
    PACKAGE -->|through Harness / Agent / AI| PROVIDER
```

控制台精确的目标和软件包导入生成于 [Current 软件包依赖](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/generated/current-package-dependencies.md)。

## 依赖策略

- 共享负责方不导入 `loushang.coding`；
- Coding 可能依赖于它所构成的作用域中稳定的公用契约；
- Coding 子项作用域不相互导入对方的内部实现；
- 新的 `coding.arch`/`coding.lsp` 关系需要由 Coding 负责的窄端口，明确可选性以及架构关卡；
- Product UI 适配器可能依赖于 HarnessTUI/TUI，但通用 TUI 和 HarnessTUI 并不依赖于 Coding；
- Coding 不为已删除的共享负责方引入兼容外观层，除非被接受的兼容性决策需要。

## 权限与信任流程

Coding 负责：

- Product 默认值和用户造型配置语义；
- Product 工具中的准入，语言服务端定义和能力激活请求；
- Product 风险选择和审批措辞；
- Product 意图解析和最后呈现；
- Product 适配器改为 Method，Work 和 Channel。

Harness 拥有强制执行机制，但 Coding 并不通过建造工具或能力来赋予自己决定权。外部 packages/extensions 只能通过被接纳的 Harness/Product 机制贡献声明。

Method 计划，模型待办事宜状态和 Session 会话记录不是持久化 Work 决定权。Work 事件和终态结果仍然是 HarnessWork 的拥有。

## Product 装配

Coding 由 CLI 和 TUI 组成。Harness 拥有能力规划器，绑定器，运行时和投影器。[Product 配置](../harness/plugin/plugin-lifecycle-plc6-contract.md) 可根据需要使用请求 `coding.lsp.default` 和 `coding.arch.default`。他们共用 Session 关系图。Arch 可以在没有 LSP 的情况下运行。Method，HarnessWork 和 Channel 仍然是可选的。

## 相关决策

- [Coding 架构](README.md)；
- [Harness 模式/宿主边界](../harness/mode-host-boundary.md)；
- [Harness Session/RPC 操作边界](../harness/session-rpc-operation-boundary.md)。
