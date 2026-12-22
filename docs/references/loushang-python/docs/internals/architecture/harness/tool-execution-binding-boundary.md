# 工具执行的绑定

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/tool-execution-binding-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/tool-execution-binding-boundary.md)（机器辅助翻译）

## 1. 决策

每个对模型可见的工具调用输入一个由 Harness 负责的执行宿主。`ToolDefinition` 描述工具，并精确选择一个由 Harness 负责的执行绑定：

```text
ToolDefinition
  -> DirectExecution
  -> AuthorizedExecution
```

`DirectExecution` 引用了不使用普通保护的资源层面的处理器。`AuthorizedExecution` 编写一个授权请求，并且只能通过会话的授权网关来引用它的处理器。

这结合了两个有用的实现属性，而不复制任何实现批发：

- 每工具调用个常见的执行路径前；
- 有类型的，文件系统，进程，网络，敏感信息，发布，特权以及其他常见的防护资源效果的强制授权路径。

变更是现存 Harness 授权堆栈的结构重构器。它不添加一个策略规则，审批选项，沙箱后端，UI 接口，MCP 能力或持久化工作流程。

## 3. 目标

重构者必须：

1. 给每个可看见的工具调用型机车都划一个自备的调度边界；
2. 明确和强制执行绑定；
3. 使一个受保护的资源处理器通过正常的分发无法到达，直到策略，审批，执行配置解析和执行前的重新验证成功；
4. 从个人 Product 工具定义中删除策略和审批知识；
5. 保存当前用户可见的权限行为；
6. 保留会话局部操作(如多 Agent 控制)的领域特有决定权；
7. 用注册表契约测试取代硬码的7-工具架构断言。

## 4. 范围之外

此设计不为：

- 添加或变更策略规则、审批选择、权限模式、审计字段或 TUI 行为；
- 使 OS 沙箱隔离具有强制性或添加平台后端；
- 分类 MCP 工具或定义 MCP 信任模型；
- 添加持久化审批，Work 检查点或守护进程恢复；
- 将多 Agent 树决定权移动到一般策略；
- Python 类型包含恶意进程内扩展代码的声明；
- 在第二个 Product 之前将当前 Workspace 路径校验器常规化，呈现出一个不兼容要求的具体。

## 5. 术语

### 5.1 直接执行

直接执行表示工具不消耗共同保护的资源层面。这并不意味着操作在数学上是纯的。

实例包括：

- 内存中计算；
- 会话状态投影；
- `list_agents`，其能见度由 `MultiAgentControl` 执行；
- `spawn_agent`，其类型，树型，配额和委派规则由多 Agent 决定权运行时执行。

直接处理器不得通过它的执行上下文接收常见的文件系统，进程，网络，敏感信息或发布服务。

### 5.2 经授权执行

当操作消耗一个共同保护的资源时，需要授权的执行：

- 文件系统读取或变更；
- 本地进程执行；
- 网络接入；
- 敏感信息访问或传输；
- 特权变更；
- 仓库发布或远程变更；
- 外部系统变更。

只读不等同于直接。在被接纳的根目录之外读敏感信息或路径，仍为授权操作。

### 5.3 执行绑定

执行绑定是 `ToolDefinition` 存储的已关闭的由 Harness 负责的值。它选择分发路由；这不是由 Product 提供的策略判决。

## 6. 目标 API

常见的元数据保留在一个定义中：

```python
@dataclass(frozen=True, slots=True)
class ToolDefinition:
    name: str
    label: str
    description: str
    parameters: dict[str, object]
    execution: DirectExecution | AuthorizedExecution
    operation_binding_key: str | None = None
    # existing prompt, rendering, and concurrency metadata
```

没有默认执行绑定。无定义是无效的。

两个绑定是故意小的：

```python
from loushang.ai.types import ToolCall


class DirectToolHandler(Protocol):
    async def __call__(
        self,
        call: ToolCall,
        context: DirectToolContext,
    ) -> AgentToolResult[object]: ...


@dataclass(frozen=True, slots=True)
class DirectExecution:
    handler: DirectToolHandler


class ToolActionAdapter(Protocol):
    def prepare(
        self,
        call: ToolCall,
        context: ToolCallContext,
    ) -> PreparedToolAction: ...


@dataclass(frozen=True, slots=True)
class PreparedToolAction:
    tool_name: str
    authorization_arguments: Mapping[str, object]
    execution_arguments: Mapping[str, object]
    cwd: str | None
    policy_subject: ToolPolicySubject | None = None


@dataclass(frozen=True, slots=True)
class AuthorizedToolAction:
    tool_name: str
    authorization_arguments: Mapping[str, object]
    execution_arguments: Mapping[str, object]
    cwd: str | None
    fingerprint: str
    actor_id: str = "root"
    execution_profile: EffectiveExecutionProfile | None = None
    policy_code: str | None = None
    approval_action_id: str | None = None


class AuthorizedToolHandler(Protocol):
    async def __call__(
        self,
        action: AuthorizedToolAction,
        context: AuthorizedToolContext,
    ) -> AgentToolResult[object]: ...


@dataclass(frozen=True, slots=True)
class AuthorizedExecution:
    action_adapter: ToolActionAdapter
    handler: AuthorizedToolHandler


class ToolExecutionHost:
    async def dispatch(
        self,
        definition: ToolDefinition,
        call: ToolCall,
        context: ToolCallContext,
    ) -> AgentToolResult[object]: ...
```

`ToolCall` 是现有的 `loushang.ai.types.ToolCall`；Harness 没有引入第二个调用记录。

`ToolCallContext` 是一个独立的，非模型调用记录。它携带调用标识，取消，更新交付以及 Product 批准有类型的操作端口。Runtime 服务从未在 `ToolCall.arguments` 或冻结的参数映射中编码过。宿主根据绑定将这个记录预测为 `DirectToolContext` 或 `AuthorizedToolContext`。

这种分离也取代了当前的会话命令惯例，即通过一个私有 `__operations` 参数通过 Bash 操作。命令桥将它选定的 `BashOperations` 装入调用上下文；授权的 Bash 处理器通过 `AuthorizedToolContext` 接收。服务对象既不是对模型可见，指纹，也不是深冻。

适配器分离了两个不可变快照：

- `authorization_arguments` 包含每个影响受保护的资源，策略决定，审批授权，审计形状的输入或前执行重新验证。它的规范形式保留了当前的指纹行为。
- `execution_arguments` 包含处理器需要的完全正常化的输入，包括非决定权字段，如读数抵消和输出限制。

在策略评价前，映射两个都被深深冻结。适配器必须把每个副作用改变值放在 `authorization_arguments` 中；注册表契约测试对内置的工具执行此操作。这既避免了不安全的后审批变更，也避免了不必要的变更到现有的指纹。例如，一个读动作会授权它解决的路径，而它的不可变执行参数也会携带 `offset` 和 `limit`。

`AuthorizedToolAction` 为与 Product 无关。现有的 `AuthorizedWorkspaceAction` 在迁移期间折叠成这个契约；Workspace 路径解析和重新验证仍然是 Workspace 实现的细节，而不是 `harness.tools.execution` 的依赖。

以上名称表示职责。执行可以使用通用的结果类型，但不得增加另一个公用兼容性协议。

装饰的工具使用明显的便利绑定器：

```python
@tool(name="calculate", description="Calculate in process")
async def calculate(expression: str) -> str:
    ...

definition = direct_tool(calculate)

@tool(name="read", description="Read a protected path")
async def read(path: str, context: ToolContext) -> str:
    ...

definition = authorized_tool(
    read,
    action=prepare_read_action,
)
```

对于手写定义，作者用 `DirectExecution(handler)` 或 `AuthorizedExecution(action_adapter, handler)` 构建 `ToolDefinition`。两种形式生成相同的 `ToolDefinition`；它们不创建 Product 特有的子类。

## 7. Runtime 流程

### 7.1 通用宿主

会话拥有一个 `ToolExecutionHost`：

```text
AgentLoop or admitted session command
  -> existing argument preparation, schema validation, and pre-tool hooks
  -> ToolExecutionHost.dispatch(
       definition,
       final prepared ToolCall,
       non-model ToolCallContext,
     )
  -> select definition.execution
```

宿主是故意缩小的。它不拥有模式校验，`prepare_arguments`，`before_tool_call`，流式输出更新，时间，常见的 start/finish/cancel 生命周期或结果渲染。`AgentLoop` 已经拥有这些关切。宿主只有在任何输入重写完成并重新验证后，才能收到最终被接纳的调用。

因此，输入转换在授权之前。更新的输入生成了新编制的动作和指纹；原输入的审批不能授权更新的输入。策略审计仍归授权网关所有。

### 7.2 直接路径

```text
ToolExecutionHost
  -> DirectExecution
  -> DirectToolHandler
```

`DirectToolContext` 包含调用标识，取消，呈现更新，并明确承认领域端口。它不包含策略，审批，授权网关，生 `ExecService` 或通用 filesystem/network 客户端。调用作用域保护资源操作端口只能投射到 `AuthorizedToolContext`。

领域端口保留了自己的决定权。此设计不将多 Agent 树决定权重新解释为策略。

### 7.3 授权路径

```text
ToolExecutionHost
  -> AuthorizedExecution.action_adapter.prepare(...)
  -> session AuthorizationGateway
     -> freeze authorization and execution arguments
     -> fingerprint canonical authorization arguments
     -> evaluate Policy
     -> resolve Approval when required
     -> intersect the effective execution profile
     -> revalidate the frozen action
     -> emit execution_started
     -> AuthorizedToolHandler
     -> emit execution_completed / execution_failed
```

处理器接收已授权的不可变动作+一个 `AuthorizedToolContext`。上下文只暴露出执行该动作所需的活服务，例如携带有效配置的会话 `ExecService`。

`AuthorizedToolContext` 是闭合的调用状态契约，而不是能力注册表或服务定位器。其现有的 `exec_service` 和 `operation_bindings` 字段支持会话 - scoped 执行覆盖。动作适配器在授权之前没有接收到实时的操作绑定。主机还准备了处理器视图，通过定义的单可选 `operation_binding_key` 过滤，然后将该视图传递到网关；它只在授权成功后才能到达处理器。未申报的键从未达到任一阶段。装饰的工具只接收作为 `ToolContext.operation_binding` 的选定对象，而不是字符串键的映射。标准文件系统定义使用这个一个端口来消耗它们的有类型的 Workspace 使用方面，同时保留它们现有的网关重验证。新的网络，发布，凭据或 Product 服务客户端不得加入这些上下文。第二种证明需要活保护——资源端口需要根据真实的使用方，而不是另一个可选的上下文字段，单独使用边界决策。

处理器没有收到 `PolicyEngine` 或 `ApprovalResolver`。

实现保留了 `WorkspaceToolAuthorizationGateway` 后面经过验证的 Workspace 授权序列。其执行辅助函数是私有的；网关是唯一的生产入口。Workspace 路径校验仍然是具体的再验证器，而不是成为投机性的通用资源校验器。

## 8. 职责归属

```text
harness.tools.core
  ToolDefinition and presentation/schema metadata

harness.tools.execution
  ToolExecutionHost
  private structural definition port (name + execution binding)
  DirectExecution
  AuthorizedExecution
  PreparedToolAction
  AuthorizedToolAction
  ToolAuthorizationGateway

harness.tools.authoring
  @tool schema metadata
  ToolContext
  direct_tool / authorized_tool
  typed filesystem, process, network, and publication action adapters

harness.effects
  immutable protected-resource effect records
  capability and redacted-audit projections

harness.tools.workspace.authorization
  session-owned Workspace Gateway and path revalidation

harness.tools.workspace
  authorized handlers for the seven core workspace tools
  Workspace-specific Gateway revalidation

Product
  selects and contributes ToolDefinitions
  selects the standard Policy evaluator or supplies a specialized one
  supplies Product-specific action facts when required
  does not own Policy, Approval, or Gateway dispatch
```

依赖是故意单向的：`harness.tools.core` 导入是 `ToolDefinition` 存储的执行绑定型，而 `harness.tools.execution` 通过它的私有结构端口发送，而非导入 `ToolDefinition`，包括 `TYPE_CHECKING` 下。

`ToolRegistry` 存储定义并可能与其执行范围提供的宿主绑定。它不选择策略，保留审批，构造一个网关或执行效果。

`SessionToolController` 拥有一个编组的会话的实时 `ToolExecutionHost`。其 `WorkspaceToolAuthorizationGateway` 接收有类型的策略评估器和活审批解析器一次；调用上下文提供审计接收端，执行服务，执行环境和配置上限。`ToolDefinition` 和个人工具工厂没有收到这些会话服务。实现授权定义的独立调用方必须用 `create_workspace_tool_execution_host(...)` 构建一个明确的宿主；没有注册表回退能静默地选择一个策略或审批解析器。因此，新的 Product 在不执行策略、审批或网关分发的情况下定义和贡献工具；Product 的会话装配选择标准策略评估器。

## 9. 注册不变量

在注册时：

1. `ToolDefinition.execution` 是强制性的；
2. 只允许 Harness -- -- 拥有的绑定类型；
3. `AuthorizedExecution` 既需要动作适配器，也需要处理器；
4. 注册表拒绝将一个生可调用对象作为执行绑定；
5. 迁移退出关卡中去除任意 `AgentTool.execute` 的隐含转换；
6. 动态或外部贡献的定义还必须选择明确的绑定；没有隐含的直接回退；
7. 标准 Harness 会话需要一个注册表，并通过它的 `ToolExecutionHost` 实现每个对模型可见工具；
8. 预设的原始 `AgentTool` 实例被拒绝，而不是作为候补执行路由保留。

这些规则防止意外绕行。它们没有装入宿主进程的声明到沙箱恶意 Python。

## 10. 上下文和依赖简化

移民后：

- Workspace 工具定义不再接受 `policy_engine` 或 `approval_resolver`；
- `ToolsOptions` 不再将这些值串入每工具工厂；
- `SessionCompositionPorts` 收到有类型的由 Product 选定的策略评估器和现有的审批、审计、环境和执行上限投入；
- 会话从这些实时输入中构造一个授权网关，然后实现工具；
- 子项会话通过执行主体范围会话网关将同一种根由目录负责的审批协调器绑定起来；
- 动作适配器从 `ToolCallContext` 接收执行主体和环境事实，而不是从 Product - 全球状态接收。

无头和互动的会话仅在与会话网关绑定的审批解析器中继续有差异。授权的绑定没有 `None` 策略回退：产品允许授权的工具必须提供策略评估器。这个先决条件在批次 A 中确定后，每工具依赖被删除。

### 10.1 Extension 编写

Extension 生命周期钩子可能继续获得标准 `ExtensionContext`。对模型可见的扩展工具并没有隐含地收到这个完整的上下文，因为它目前暴露了 `exec_command`，并且将使 `DirectExecution` 能够启动进程。

作者迁移明确表示：

```python
api.register_tool(direct_tool(decorated_tool))

api.register_tool(
    authorized_tool(
        decorated_tool,
        action=prepare_extension_action,
    )
)
```

现有的 `@tool` 装饰机可能继续描述模式和渲染元数据，但 `register_tool` 只接受一个完成的 `ToolDefinition`。`DecoratedTool` 中的注册或生 `AgentTool` 在退出关卡中被移除；两者都没有被悄悄地归为直接。

Direct 扩展处理器接收一个限制性的工具时间上下文，没有 `exec_command` 或通用资源服务。核定扩展处理器收到准备的动作和范围的核定上下文。Current 扩展实例和 API 文档在同一分支中迁移。这是执行安全性迁移，不是新的扩展权限贡献项功能。

### 10.2 类型化的通用副作用

授权的动作描述通用保护的资源与不可变 Harness 记录：

```python
FilesystemEffect("write", (resolved_path,))
ProcessEffect(("git", "status"))
NetworkEffect("https://service.example/api", mutation=False)
PublicationEffect("refs/heads/main", repository=repo, remote="origin")
```

动作适配器与授权参数一起冻结了这些记录。网关将其包含在动作指纹中，将它们反馈到策略副作用检测中，并使用文件系统效果进行执行配置再验证。普通审计事件只收到经编辑的能力摘要；原始命令，路径，URLs，仓库名称和远程不会通过副作用记录输入事件流。

`FilesystemActionAdapter`，`ProcessActionAdapter`，`NetworkActionAdapter`和 `PublicationActionAdapter` 是作者方便，而不是一个关闭的工具列表。`ToolActionAdapter` 仍为扩展点，用于保护资源的自定义。
