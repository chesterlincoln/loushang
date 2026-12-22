# Coding 产品架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/coding/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/coding/README.md)（机器辅助翻译）

## 会话恢复契约

Coding 负责解释历史意图、判断 Product 兼容性、决定当前执行能否准入，以及在原 ID 下继续执行。绑定和资源证据由原有的 Transcript 提交组件处理。

跨模块恢复契约见 [ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md)、[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md) 和 [ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)。接受这些契约并不表示可写版本已满足发布条件或性能要求。

## 适用范围

[Goal 执行上下文与 Work 来源记录](../goal-method-work/session-execution-recording.md)。它复用现有 Session、Work 和 Multiagent 的职责边界。首阶段只把本地 Coding Goal 接入共享记录机制和 Transcript 数据源，不启用子任务执行，也不改变常规 CLI 和 TUI 的默认行为。

[共享子项 Session 装配](../harness/multiagent/child-session-composition.md) 将子项的创建，圆形改造和清理移动到 Harness。Coding 保留角色，model/tool 选择，沙箱配置及其当前的非持久化子项策略；现有 Coding 工厂入口代表参加该机制的代表。

Coding 是安装的 Loushang Product 装配根。它的轮次 Harness，Agent，AI，Method，HarnessWork，Channel，HarnessTUI 和 TUI 契约进入 Coding——特定的 CLI，SDK 和终端体验。

Coding 拥有 Product 语义和最终装配。它没有第二本可重复使用的 Harness 机制，Agent 循环，提供商协议，Work 真理或终端原始。

## 现有设计

屏幕第一原生终端启动代表在每个平台上加载 input/render 职责归属到 HarnessTUI。Coding 在主机上准备 Product，并在绑定它的 UI 之前等待加入输入移交。TUI 用品原生读取器适配器；行为和杰出的原生平台校验参见 [ARD-009](../decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)。

Coding 目前拥有：

- Coding 提示词，领域词汇和 Product 默认值；
- Product 工具和命令选择、策略选择和兼容性投影；
- 模型 preference/persistence 策略超过共享的 AI/Harness 机制；
- CLI/SDK 装配和最终 plain/TUI/RPC Product 绑定；
- Coding 特有 Method/Work/Channel 适配器；
- Coding -- -- 拥有的 LSP 和架构 -- -- 分析能力；
- 最终 Coding 呈现，接口和终端绑定。

可重复使用的 Session，Host/RPC 机制，工具，资源，扩展，策略，审批，沙箱，事件和会话机制是 Harness 拥有的。与 Product 无关 conversation/TUI 装配是 HarnessTUI 负责。

明确托管应用库边缘使用 AppHost 为 Product 准入，应用生命周期，AppService 为 mux 协调，AppServer 为客户端契约。G14 增加了一个真实的 Coding 规范 Session 目录和 AgentSession/approval 投影。Session 标识留在现有的会话记录标题中；Harness 仍然拥有会话记录存储和运行时绑定。[G14 前台 Stdio 设计](../appserver/foreground-stdio-hosted-app-g14.md) 跟踪了已安装的 `loushang-hosted` 命令，已核实的原生 Linux/macOS/Windows 行为和集成状态。现有的 Coding CLI/TUI 默认值没有变化；这些可选边并不成为强制 UI 依赖。

## 设计目标

[托管 Method 执行与 Work 查询](key-designs/hosted-method-work.md) 和 [托管 Goal 循环](key-designs/hosted-goal-loop.md) 使用授权的应用程序本地 SDK，原 AppHost Session 和 HarnessWork 执行。

Coding 仍为薄而真实的 Product，而非空的外观接口。它保留领域策略，Product 资源和最终装配，而共享机制则在稳定负责方契约后移动。

接受的目标方向包括明确的 Product 能力装配，定界 `coding.lsp` 和 `coding.arch` 作用域，由 Product 负责的 Method 到 Work 准备以及证据链接的 architecture/runtime 诊断信息。Harness 现在拥有已执行的能力 Planner/Binder/Runtime/Projector 基质；`coding.lsp.default` 和 `coding.arch.default` 现在共用一个 Product Plugin 装配和一个 Session 关系图。LSP 禁用时，Arch 仍可独立挂载。

## 父子关系与同级依赖规则

- `coding.lsp` 和 `coding.arch` 可能依赖于 Coding 选择的狭义 Harness 工作区，进程托管，工具装配和生命周期契约。
- Harness 既不导入 Coding 能力。
- `coding.arch` 仍然可用，没有 LSP。
- 可选语义依赖是使用方由 Arch 拥有，作为带类型的 `coding.lsp(semantic)` 面注入；子项既不发现对等的运行时，也不拥有对方的生命周期。
- 任何新的同级模块依赖都需要这个父级关系图，既包括子项边界，也包括一个架构测试到变更。

## 现有产品装配

```mermaid
flowchart TD
    USER["CLI / SDK / TUI user"]
    CODING["Coding Product composition"]
    LSP["coding.lsp"]
    ARCH["coding.arch"]
    HARNESS["Harness Session / Host"]
    HTUI["HarnessTUI"]
    TUI["TUI"]
    HWORK["HarnessWork"]
    METHOD["Method"]
    CHANNEL["Channel"]

    USER --> CODING
    CODING -->|selects and binds| LSP
    CODING -->|selects and binds| ARCH
    CODING -->|runs through| HARNESS
    CODING -->|conversation presentation| HTUI
    HTUI -->|terminal substrate| TUI
    CODING -->|optional durable work| HWORK
    CODING -->|optional structured plans| METHOD
    CODING -->|selected boundary adapter| CHANNEL
```

这是装配视图，不是 Python 导入关系图。

## 核心不变量

1. Coding 没有执行第二个 Agent 循环。
2. Product 默认值和领域策略不会泄露到 Harness。
3. 共用机制有一个规范负责方；Coding 只保留适配器和兼容性投影存在 Product 含义的地方。
4. LSP 和 Arch 是可选的 Coding 能力，而不是强制的 Agent/AI 依赖。
5. 轻量级 Session 轮次不需要 Method，Work 或 Channel。
6. 持久化 Work 事实不崩溃为 Session 会话记录或模型待办事宜状态。
7. 最终 Product UI 仍与终端原语和与 Product 无关 HarnessTUI 相互作用分离。
