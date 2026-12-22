# 沙箱运行时

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/sandbox-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/sandbox-runtime-boundary.md)（机器辅助翻译）

## 1. 决策

Harness 为进程执行提供基于协议且与具体产品无关的沙箱运行时。Session 和运行时装配组件管理 `SandboxService`，并把它的执行后端注入 `ExecService`。产品、工具和子 Agent 继续使用 `ExecService`，不选择操作系统实现，也不包含平台分支。

首版采用进程内运行时服务，不启动守护进程。调用路径如下。

```text
Product / tool / child Agent
          |
          v
authorization runtime
          |
          v
ExecService
          |
          v injected ExecBackend
SandboxExecBackend
          |
          v
SandboxService -> selected SandboxBackend
          |
          v
restricted child process
```

模块依赖方向与运行时箭头不同：

```text
loushang.harness.sandbox
  -> loushang.harness.workspace.exec

loushang.harness.session composition
  -> both packages
```

`workspace.exec` 严禁导入 `sandbox`。Sandbox 执行一个 `ExecBackend`，session/runtime 装配将实现注入 `ExecService`。

" 服务 " 一词描述一个具有状态的对象，作用域职责归属和清理。它不需要独立安装的后台进程。未来的守护进程客户端可能在不改变调用方的情况下执行相同的协议。

沙箱隔离是可选的，被默认禁用。一个缺席的沙箱配置行为类似克劳德代码的默认：正常的执行通过现有的本地 `ExecService` 和语义策略继续活动。启用沙箱本身不能导致常规沙盒命令请求审批。这也并不意味着网络隔离：一个作用域保留宿主网络命名空间，除非授权的作用域配置明确请求 `restricted` 或 `denied` 网络访问。因此，普通的 `git`，`gh`，`curl`，依赖查找和类似的开发命令不能仅仅因为沙箱隔离被启用而被禁用。

Coding 通过标准分层设置文件曝光常见设置：

```json
{
  "sandbox": {
    "enabled": true,
    "requirement": "best_effort"
  }
}
```

Omitting `sandbox` 或留下 `enabled` 假，保留了准确的注入的 `ExecService` 对象，不探测宿主或构造后端。

## 2. 范围

运行时涵盖通过普通 Harness 执行路径发出的进程，最初：

- Shell 命令；
- Python 和作为子进程推出的其他解释器；
- 格式化器、测试运行器、编译器和本地 Git 命令；
- 进程基于根目录和子 Agent 使用的工具。

后期的使用方可能包括长期存在命语言内核和本地推出的 MCP 服务端。它们必须在其进程创建时进入沙箱。

运行时没有：

- 将命令意图分类；
- 决定动作是否需要审批；
- 创建 Git 工作树或分支；
- 批准敏感信息、发布、部署或特权升级；
- 保证进程内 Python 文件 APIs 的安全；
- 提供第一阶段的持久化或远程执行。

要严格隔离进程内工具，必须将其移入子进程。运行时替换 Python API 的做法无法提供沙箱隔离。

## 3. 默认与失败语义

常见的设置形状是故意小的：

```python
SandboxRequirement = Literal["best_effort", "required"]

@dataclass(frozen=True)
class SandboxSettings:
    enabled: bool = False
    requirement: SandboxRequirement = "best_effort"
```

`enabled=false` 与 `requirement="required"` 无效配置。要求在服务构建前由 managed/Product/user 配置解决一次。作用域调用方不能削弱它。

状态表为：

| 配置 | 后端状态 | 结果 |
|---|---|---|
| 省略或 `enabled=false` 数据 | 任何 | 沙箱已停用；正常执行 |
| `enabled=true`、`best_effort` | 备有 | 沙箱已启用 |
| `enabled=true`、`best_effort` | 不可用 | 警告一次，不使用沙箱执行 |
| `enabled=true`、`required` | 备有 | 沙箱已启用 |
| `enabled=true`、`required` | 不可用 | 创建子进程之前的激活或执行失败 |

如果初始检测成功但后端初始化，作用域创建或请求的能力的强制执行失败，则同样规则适用：

- `best_effort` 创建明确描述为 `degraded`，记录 one 诊断的作用域，并代表本地执行后端；
- `required` 在请求的进程派生前失效；
- 没有失败路径报告部分强制执行是成功的沙箱。

运行时状态和诊断信息必须明确显示回退情况。Policy 绝不能把已禁用或已降级的沙箱视为正在强制实施隔离。

管理下的配置可能需要沙箱隔离。Product 和会话层可能会缩小管理下的设置，但不能将轮次 `required` 缩小为 `best_effort`或者禁用管理下的必需的沙箱。

## 4. 与策略及审批分离

三个层回答了不同的问题：

| 层 | 问题 |
|---|---|
| 策略 | 这个执行主体尝试这个动作可以吗？|
| 审批 | 可否请一位审查员批准这个异常？|
| Sandbox | 由此产生的进程能实际访问什么？|

执行命令为：

```text
materialize ExecRequest
  -> canonicalize ActionRequest
  -> evaluate Policy and resolve Approval when required
  -> produce one validated effective permission profile
  -> derive and open a bounded SandboxScopeRequest
  -> verify the same action snapshot against actual scope enforcement
  -> execute through the scope
  -> publish result and audit facts
```

Approval 只能在管理策略和 Product 设定的权限上限内，批准范围更大的请求。强制启用的沙箱不得因此关闭。即使有沙箱，破坏性操作、发布操作、涉及机密或需要特权的操作也并非天然安全。这些操作仍须通过 Policy 检查。

开放后的核查不是第二个策略引擎。它证实动作快照没有改变，作用域实际上执行已经授权的权限配置。Sandbox 代码执行结构路径，作用域和后端能力校验；它不分类语义意图。

## 5. 公共协议

以下例子定义了预期的契约，而不是最终的来源语法。

### 5.1 服务

```python
class SandboxService(Protocol):
    def status(self) -> SandboxStatus: ...

    async def open_scope(
        self,
        request: SandboxScopeRequest,
    ) -> SandboxScope: ...

    async def close(self) -> None: ...
```

每个会话装配实例绑定一个已启用的服务，由该服务初始化后端并管理经它创建的所有作用域。若配置为禁用，则只记录禁用状态，不构造平台后端。

### 5.2 范围

```python
class SandboxScope(Protocol):
    @property
    def descriptor(self) -> SandboxScopeDescriptor: ...

    def __call__(
        self,
        request: ExecRequest,
        *,
        signal: object | None = None,
        on_update: ExecUpdateCallback | None = None,
    ) -> Awaitable[ExecResult] | ExecResult: ...

    async def close(self) -> None: ...
```

`SandboxScope.__call__` 有意匹配现有的可调用对象 `ExecBackend` 形状。这不是第二个执行 API。

当前内置的本地子进程路径应在沙箱集成之前被提取为可重复使用的本地执行后端。后端的作用域代表退化；执行作用域包装或替换其进程启动。工具不能获得第二个子进程路径。

装配将一个由会话负责的 `SandboxExecBackend` 注入 `ExecService`。每个调用从不可变得到作用域请求，已经授权的执行配置加上已实现的请求，打开一个作用域，调用，在 `finally` 中关闭：

```text
ExecService.execute(materialized request)
  -> SandboxExecBackend.__call__
  -> SandboxService.open_scope
  -> SandboxScope.__call__
  -> SandboxScope.close
```

在省略或禁用配置的情况下，装配直接使用提取的本地执行后端，不初始化 `SandboxService`。

### 5.3 后端

```python
class SandboxBackend(Protocol):
    backend_id: str

    def probe(
        self,
        environment: HostEnvironment,
    ) -> SandboxBackendStatus: ...

    async def open_scope(
        self,
        request: SandboxScopeRequest,
    ) -> SandboxScope: ...

    async def close(self) -> None: ...
```

后端由注册表每会话创建，完全归其 `SandboxService` 所有。外部调用方不直接关闭一个后端。`SandboxService.close()` 关闭剩余的作用域，然后关闭它的后端。

平台执行可能使用不同的原生机制，同时保留常见的作用域契约：

```text
LinuxBubblewrapBackend
MacOSSeatbeltBackend
WindowsRestrictedTokenBackend
```

第一阶段并不要求每个后端都执行相同的可选特性。`probe()` 报告能力；作用域构造拒绝一个需要的能力，因为选中的后端无法执行。

### 5.4 请求与状态

```python
NetworkAccess = Literal["denied", "restricted", "allowed"]

@dataclass(frozen=True)
class SandboxScopeRequest:
    cwd: Path
    readable_roots: tuple[Path, ...]
    writable_roots: tuple[Path, ...]
    denied_roots: tuple[Path, ...]
    network: NetworkAccess

@dataclass(frozen=True)
class SandboxStatus:
    state: Literal["disabled", "enabled", "degraded", "unavailable"]
    backend_id: str | None
    enforced_capabilities: frozenset[str]
    reason: str | None = None

@dataclass(frozen=True)
class SandboxScopeDescriptor:
    state: Literal["enforcing", "degraded"]
    backend_id: str | None
    enforced_capabilities: frozenset[str]
    reason: str | None = None
```

环境值和敏感信息不重复为作用域描述符，诊断信息，审批记录或会话记录。环境物化继续使用现有的 `ExecRequest.effective_environment` 边界。

最初的请求刻意避开了一般的能力语言。只有当一个真实的后端和使用方需要一个可移植语义时，才会添加一个新的字段。

## 6. 宿主环境检测

### 6.1 一个共享的事实模型

OS 探测器是 Harness 事实来源，与后端选择分离的：

```python
OperatingSystemFamily = Literal["linux", "macos", "windows", "other"]

@dataclass(frozen=True)
class HostEnvironment:
    os_family: OperatingSystemFamily
    platform_name: str
    architecture: str
    is_wsl: bool

class HostEnvironmentProbe(Protocol):
    def detect(self) -> HostEnvironment: ...
```

若调用方注入了值，`LocalHostEnvironmentProbe` 就读取这些值。否则读取 `sys.platform`、`platform.machine()` 及少量环境或宿主标记。检测过程是纯函数，没有副作用。

### 6.2 重用现有代码

Harness 目前没有一台通用的宿主环境探测器。现有代码提供了有用的模式：

- `harness.tools.workspace.external_tools` 已经接受确定性二进制文件选择注入的 `platform_name` 和架构；
- 几个文件系统模块在小辅助函数后面隔离其 Windows 检查；
- 原生 TUI 拥有更丰富的终端环境检测，包括 WSL，但模型也包含终端特有事实。

沙箱设计重用注入值图案和现有的 `sys.platform` 词汇。它不将导入原生 TUI 输入 Harness，也不使沙箱代码依赖于工作区外部工具下载器。新的最小 `HostEnvironmentProbe` 以后可能取代重复的 Harness OS 检查，如果这样做是独立证明的清理。

终端能力检测仍由 TUI 负责。宿主环境检测不得接管终端协议、剪贴板行为或渲染信息。

### 6.3 静态事实与后端健康状态

宿主探测器报告进程的运行地点。每个后端报告它的机制是否真的在那里工作：

```text
HostEnvironmentProbe
  -> Linux, x86_64, WSL

LinuxBubblewrapBackend.probe()
  -> bwrap present
  -> user namespaces available
  -> seccomp available or unavailable
  -> backend supported or unavailable with reason
```

之所以需要这种区分，是因为相同的 OS 可能因安装的依赖，内核设置，WSL 版本，巢穴限制或管理下的策略而有所不同。

## 7. 集中选择后端，避免分散的操作系统分支

调用方从未选择平台后端。注册表在运行时装配期间一次执行选择：

```python
class SandboxBackendRegistry:
    def resolve(
        self,
        environment: HostEnvironment,
    ) -> SandboxBackendResolution: ...
```

默认注册表包含了懒惰的后端工厂。每个工厂可以安全检查每个平台，其后端 `probe()` 返回 `not_applicable`，`available` 或 `unavailable`。适用性是明确的：

| 宿主 | 适用的后端 |
|---|---|
| Linux，包括 WSL | Linux 泡泡包装 |
| macOS / 达尔文 | macOS 安全带 |
| 原生 Windows | Windows 限制令牌 |
| 其他 | 无默认后端 |

已执行的默认注册表目前只包含懒惰的 Linux 气泡包装注册。它的作用域从一个最小的运行时文件系统视图开始，添加了可读化的明显目录根，覆盖了可写化的明显目录根并最后应用了拒绝根口罩。`/dev` 和 `/proc` 是新的挂载；`/tmp` 是私有的，除非一个明确的根目录交叉。

阶段 B 故意只接受目录根目录。它拒绝缺失根目录，缺失路径低于被获准的根目录或自相矛盾的 cwd/root/deny 请求而不是报告部分强制执行。`restricted` 网络请求缩小为孤立的网络命名空间，直到管理下的代理后端存在；`allowed` 保留宿主网络命名空间。这些是明确的第一后端限制，而不是调用方中的可移植决策嵌入式限制。`SandboxScopeRequest.network` 默认为 `allowed`；网络限制是一个明确的策略决定，而不是构建一个沙箱的副作用。

注册表探测器只对适用的候选项进行健康检测。这保持了"不支持的平台"与"缺少依赖或内核能力的支持的平台"的区别。

```text
runtime composition
  -> HostEnvironmentProbe.detect()
  -> SandboxBackendRegistry.resolve(environment)
  -> LocalSandboxService(selected backend)
  -> SandboxExecBackend(service, authorized scope profile)
  -> ExecService(backend=SandboxExecBackend)
```

后端选择只有一个入口。Bash、Python、Coding、子 Agent、TUI 和 Product 包均不包含 `if linux / if darwin / if windows` 沙箱分支。后端模块可以封装各自的原生实现细节。

这台注册表不是第一阶段的插件市场或动态包装器。

## 8. 进程与 Session 生命周期

`SandboxService` 是会话负责用于交互式 Agent 工作。注册表为该服务制造一个后端；服务是它唯一的生命周期负责方：

```text
session create
  -> resolve settings
  -> detect host
  -> initialize service if enabled

each tool or child process execution
  -> open bounded scope
  -> execute the admitted process and its descendants
  -> close scope in finally

session replace / resume / exit
  -> close remaining scopes
  -> terminate owned helper processes
  -> close service
```

最初的实现每 `ExecService.execute()` 调用精确使用一个作用域。可重复使用的子 Agent 可重复使用其会话和服务的轮回，但每个进程执行都得到新的作用域。长期存在命语言内核作用域再利用被推迟，直到其有具体使用方和生命周期测试。

清理是幂等的。关闭作用域终止由沙箱负责的辅助函数和进程根据现有的执行取消契约。Session 处置关闭作用域泄漏，然后后端作为最后安全性网；TUI 呈现不拥有清理。

## 9. 多 Agent 与 Workspace 绑定

Product 在请求沙箱作用域之前解决子项工作区租约：

```text
shared workspace or isolated worktree/branch lease
  -> execution_ref
  -> SandboxScopeRequest roots
  -> child execution scope
```

Workspace 供给和 Git 移交仍然是单独的 Harness 工作区能力。沙箱消耗了规范根目录；它不创建，提交，合并，应用或清理工作树。

子项作用域来源于父级授权的上限加上子项角色：

```text
parent ceiling
  intersect Product child policy
  intersect AgentTypeSpec execution policy
  intersect workspace lease roots
  -> child SandboxScopeRequest
```

子项不能得到比其委派许可证更广泛的有效作用域。子项会话是否是持久化，仍然是 Product/session 决策，而不是沙箱决策。

第一个 Coding 绑定生成作用域如下：

| Session/角色 | 读取根目录 | 写入根目录 |
|---|---|---|
| 根目录 Coding 会话 | 当前工作区 | 当前工作区 |
| explorer/reviewer/debate 角色 | 已解决子项工作区 | 无 |
| 共享实现工作进程 | 当前共享工作区 | 当前共享工作区 |
| 孤立的实现 worker/test 运行器 | 已获取工作树 | 已获取工作树 |

Coding 在构建一个子会话之前解决了一个工作区租约。每个子项然后拥有自己的 `SandboxExecutionRuntime`；它不会重复父级的活作用域。Coding 也通过现有的 Harness Git 元数据辅助函数发现了当前仓库。对于链接的工作树，它会曝光与会话相同的只读或可写角色边界的特定 worktree/common Git 元数据目录，而不挂载用户的整个家目录。

阶段 C 为启用的 Coding 作用域保留了宿主网络命名空间。这保持了正常的 `git`，公开或已经认证的 `gh`，`curl` 和软件包元数据访问的可用性。沙箱不发明凭据或挂载整体凭据目录：认证命令继续使用通过进程环境或未来的策略授权项已经获准的凭据。沙箱隔离被禁用时，准确的前沙箱 Coding 执行服务和网络行为保持不变。

## 10. Runtime 能力绑定

服务与现有的 Product 运行时装配模型合为一个独有的运行时能力：

```text
slot: execution.sandbox
shape: exclusive
scope: session
refresh_boundary: sealed
required: false
```

默认选择保留了现有的本地 `ExecBackend`，不构建沙箱服务。启用的 Product/user 配置选择自动本地沙箱实现；管理下的层可能需要执行实现。

已启用的绑定持有一个运行中的 `SandboxService`。已禁用的绑定只保留禁用状态和现有的本地执行后端。配置和会话记录仅保存 JSON 配置及稳定的后端和状态标识，绝不保存运行中的对象、辅助进程 PID、原生句柄或凭据。

具体阶段 C 绑定为 `SandboxExecutionRuntime`。它由 Coding 的会话工厂在 configuration/model/resource 激活成功到足以构建会话后创建，并被会话的运行时配置处置钩子关闭。这提供了由会话负责的独家能力语义，而没有将异步 live 服务放入持续能力配置。

Workspace Bash 定义仍可共享和静态。物化时，常见的会话工具上下文注入当前会话的 `ExecService`；相同的服务被注入会话 Bash 命令运行时和扩展命令上下文。因此，根目录，共享子项以及孤立的子项会话无法通过注册表时间或父级执行服务意外执行。

## 12. 安全和正确性不变量

1. 进程工具不能绕过装配所选择的执行路径。
2. 一个已实现的 `ExecRequest` 不会在授权之后重建。
3. 必须能区分已禁用、已降级和正在强制执行这三种状态。
4. 策略从不假定 `SandboxStatus` 不报到的封存。
5. `required` 从不降解为未装箱的执行。
6. 审批无法删除管理下的沙箱。
7. 作用域在创建后无法扩展其根目录或网络访问。
8. 子项作用域不能超过其委托的决定权或工作区根目录。
9. 辅助函数进程和作用域为会话负责，清理为幂等的。
10. 诊断信息不暴露继承的环境，凭据或敏感信息值。
