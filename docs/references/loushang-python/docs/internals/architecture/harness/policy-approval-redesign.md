# 权限策略与审批设计

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/policy-approval-redesign.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/policy-approval-redesign.md)（机器辅助翻译）

## 1. 决策

使用产品无关 **授权运行时** 代替 Product 本地，工具形状 Policy/Approval 执行：

```text
Action proposal
  -> canonical action + requested effects
  -> policy evaluation
  -> allow / deny / require approval
  -> optional approval and scoped grant
  -> execution-time revalidation
  -> constrained execution
  -> audit events
```

运行时是焦 Harness 模块的装配，而不是要求，用于将每一个关注放在一个软件包中：

```text
loushang.harness.tools             explicit authoring and execution bindings
loushang.harness.policy            decisions, subjects, normalization, traces
loushang.harness.approval          consent lifecycle and bounded grants
loushang.harness.authorization     effective execution-profile intersection
loushang.harness.tools.workspace   live Gateway and common action adapters
```

`Policy` 仍然是这个装配里面的决策机制。`Approval` 是单独的同意生命周期。沙箱或另一个执行器是强制执行机制。这三个概念绝不能崩溃：

| 关切 | 问题 | 负责方 |
|---|---|---|
| 策略 | 这执行主体尝试能用动作吗？| 授权运行时 |
| 审批 | 谁可以授予一个有界限的异常，并给予多长时间？| 审批协调器 |
| 强制执行 | 进程能读、写、执行或到达什么？| executor/sandbox 使用授权的配置 |

`PolicyDecision(allow|deny|ask)` 故意仍然是狭义的判决。Action 指纹、有类型的效应、执行主体来源信息、授权项、审批选项和执行配置是围绕该判决分开的不可变值；这些字段不能作为可选字段堆积在同一个决策对象上。`ApprovalDecision` 区分允许，否定，中止以及 local/session 生命周期的设定范围保留元数据。超时、取消和过期响应是协调器状态转换，它们决定或拒绝那些受约束的决策。持久化职责归属和还水作用将增加存储和记录，而不将决策拓宽为运行时容器。

## 2. 范围

此架构规范有效的动作由：

- 用户或 CLI 命令；
- 根目录或子 Agent；
- Product 运行时；
- 扩展；(中文(简体) )；
- MCP 服务端或连接器；
- Method/Work 执行器；
- 一个守护神。

其范围包括：

- 工具调用和进程执行；
- 文件系统和工作区效应；
- 网络接入；
- Git 发布和工作区集成；
- 敏感信息访问；
- 子项 Agent 创建和授权能力；
- MCP 连接和工具调用；
- 守护进程和持久化 Work 控制动作；
- Product 导出或上传等特定效果。

它**不会**替代以下内容

- 扩展激活策略；
- 软件包或资源来源信任；
- Product 规划策略；
- 模型选择策略；
- Method 调度语义。

这些域可能在副作用前是调用的授权运行时，但它们保留了自己的领域模型。

## 5. 尽量减少干扰的默认策略

目标经验是：

> 普通 Coding 应该有运行的几十个工具调用没有审批。中断
> 仅用于破坏性、出版、特权、含敏感信息的或
> 外部效果动作。

这是一个硬产品要求，不是可选的呈现改进。审批计数是一个质量度量。

### 5.1 根据跨越的边界决定审批要求

策略不应该问，因为一个参数已经改变。只有在新动作跨过安全边界时才应询问。

```text
typed action
  -> capability family
  -> resource scope
  -> gated effects
  -> effective execution containment
  -> allow or require approval
```

标准 Coding 配置自动允许：

| Action | 默认 |
|---|---|
| 读、grep、列表、检查 | 允许 |
| 活动工作区中的 edit/write | 允许 |
| 格式化，测试，类型检查，编译 | 允许 |
| 本地 Git 检查、中转、承诺、安全删除分支和可回收的整合 | 允许 |
| 被接纳的 build/test 工具内部执行的清理 | 允许 |
| 公共网络不读凭据或执行 | 允许通过网络策略 |

当其中任何关卡存在时，它要求审批：

| 关卡 | 示例 |
|---|---|
| 破坏性或可回收性差 | 递归删除，`git reset --hard`，`git clean -fdx`，覆盖 broad/untracked 数据 |
| 发布或外部变更 | `git push`，部署，发布软件包，发送消息，上传交付物 |
| 特权或系统逃逸 | `sudo`，系统配置，外部写入根目录 |
| 敏感信息访问 | 凭据，私有键，保护的环境值 |
| 外部代码/副作用 | 软件包安装脚本，下载代码执行，认证 POST，远程管理 |

这比提示词只用于 `rm -rf` 的规则要更广泛和安全。解构行为也可以通过 Git，重定向，Python，`find -delete`，`dd`，安装者脚本或 Product 专用的 APIs 来表示。

### 5.2 安全的编程操作范围

多数自动权限来自封装，而不是信任命令名称：

```text
active workspace roots    read/write
declared temporary roots  read/write
repository metadata       bounded local VCS operations
outside roots             read-only or denied
secrets                    absent unless explicitly granted
network                    public read profile or denied
privilege escalation      denied
external publication      denied
```

当启用和可用时，胶囊让一个未知的命令运行没有审批，同时防止5个门的效应。这是一种防御深入的机制，也是减少审批频率的一种方法；这不是默认配置中普通 Coding 的先决条件。默认配置无法使用 OS 沙箱。

如果没有平台沙箱，`standard` 模式就回到有类型的动作分类，Product 风险规则：

- 获准的常规本地 Coding 仍自动允许；
- 探测到的门状效应仍需要审批；
- 模棱两可的动作可能要求审批，但会话并不仅仅因为 OS 沙箱后端缺席而失败。

Coding 适配器可能额外使用 Git/checkpoint 恢复使宽工作区变更可逆。恢复可以减少不必要的提示词，但并不授权发布，特权升级，敏感信息访问或检查点之外的效果。

### 5.3 按能力授权，避免对完整参数授权

“为这名会话而战”存储为有类型的匹配器。它通常不存储是完整的参数向量。

例如

```text
uv run pytest tests/a.py -q
```

可提议：

```text
capability: process.run_tests
runner: uv
test_runner: pytest
workspace: <current workspace>
scope: session
```

授权项也涵盖 `pytest tests/b.py`，但不涵盖 `uv publish` 或工作区以外的一个进程。

与安全有关的参数仍然是配对者的一部分：

| Action 个类别 | 参数保留在授权项中 |
|---|---|
| tests/format/lint | 标识，工作区，内装配置 |
| Git 读取/本地操作 | 仓库和允许的子命令家族 |
| Git 发布 | 远程，仓库，参考作用域，强制策略 |
| 网络 | 方案，宿主，端口，方法，凭据并上传策略 |
| 文件系统删除 | 规范目标、宽度、可回收性 |
| MCP | 服务端标识、工具标识、模式版本 |

如果适配器不能安全地概括动作，它只提供“允许一次”。Raw 模型授权前缀从不直接坚持。

### 5.4 由策略生成审批选项

常见的接口使策略结果携带的选项精确。典型的边框发布提示词可能显示：

1. **一次问起**
2. **给会话的能力。**
3. **永远允许此有类型的能力用于此项目**
4. **德尼和让 Agent 继续**

这不是固定的四件菜单。破坏性动作通常只提供允许和拒绝；安全通用的仓库动作可添加会话和项目选择；Product 可以选择用户作用域。逃逸不是另一种否定的拼写：它解决了未决的请求作为 `abort`，并停止了活性的轮次。`/permissions` 列出并撤销了会话，项目以及用户权限。

`once` 和 `session` 是审批作用域. “永远允许”是单独的持久化策略修正，作为有类型的 capability/resource 匹配器储存。它从未被代表为 `ApprovalScope("always")`，也从未坚持一个原始的模型作者的命令前缀。

审批总结与跨边界领先：

```text
Publish commits to origin/main
External effect: updates a shared remote branch
```

完整的警衔命令仍然可以提供，但权限身份并非“永远允许”。

### 5.5 未分类命令的回退处理

```text
known safe semantic adapter
  -> execute within its profile

unknown action + all gated effects enforceably blocked
  -> execute in the restricted capsule

unknown action + detected gated effect
  -> require approval

unknown action + no detected gated effect + standard mode
  -> allow with audit, using the best available containment

incomplete semantic classification in standard mode
  -> allow or require approval according to detected effects

invalid action schema or canonicalization
  -> deny

unavailable enforcement when the deployment explicitly requires a sandbox
  -> deny
```

这避免了默认体验中的审批疲劳，同时保留了失败时拒绝操作强制执行设置，用于明确需要的部署。

### 5.6 可测量的验收目标

Coding 回放套房必须包括代表会话，其中包含：

- 密码检查；
- 几经编辑；
- 格式化器、测试和类型检查；
- 本地 Git 检查和提交准备检查；
- 一个破坏性动作；
- 一个发布动作。

标准配置：

- 常规本地 Coding 应生成零审批请求；
- 破坏力和公布动作应各自产生一个请求；
- 改变测试参数的非安全性不应使会话能力授权项失效；
- 更改远程，目标根目录，凭据模式或副作用类必须使其无效。

遥测和诊断信息应报告每 100 工具调用的审批，由动写入方族分组，并匹配规则，而不存储敏感信息或全敏感参数。

## 6. 安全不变量

实现必须执行这些不变量：

1. **每个有效执行有一个规范动作快照.**
2. **审批.** 无法推翻受损害和受管理的否认
3. **子项获得的权力不能超过其授权范围。**
4. **授权项由执行主体、动作配对者、资源作用域、生命周期和决定权发放。**
5. **动作已执行的必须与批准的动作相符。**
6. **待决审批最多有一个接受终端解析.**
7. **过期，重复的，未经认证的或不匹配的解析没有副作用.**
8. **非交互式执行从不永远等待介绍者。**
9. **策略或适配器失败不能成为默示允许。**
10. **审计数据足以解释决策而不泄露敏感信息.**
11. **审批不能取代执行器沙箱。**
12. **持久化授权项只能通过预先审定的提案，而不是任意模型 -- -- 授权的规则案文来创造。**

## 7. 核心领域模型

下面的例子定义了持久化目标形状，而不是当前公共的 Python 语法。local/session 实现使用 `PreparedToolAction`，`AuthorizedToolAction`，`ToolPolicySubject`，`PolicyDecision`，`ApprovalRequest`，`ApprovalDecision` 和 `EffectiveExecutionProfile`。`ActorRef`，`ActionRequest`，`PolicyVerdict` 等名称，以下持久化存储等名称仍为设计词汇，直到 Work/daemon 提供其第二运行时使用方。

### 7.0 术语约定

已执行的 policy/approval 集群为不同的概念重新使用一小组单词。文档、文件串和新代码必须使用以下限定术语；“规则”、“权限”和“授权项”等词含义模糊，没有限定词就不应出现。

| 合格任期 | 含义 | 已执行类型 | 不要被混淆与 |
| --- | --- | --- | --- |
| **策略规则** | 输入：匹配一个对象并生成 allow/deny/ask | `PolicyRule` (`loushang.harness.policy.evaluators`) | 保留审批规则 |
| **保留审批规则** | 当用户在审批期间选择“ 总是允许 ” 时，已设定的规则 | `ApprovalPolicyRule` (`loushang.harness.approval.rules`) | 策略规则 |
| **权限配置** | Product -- -- 选择会话(e.g)的决定权上限。Standard/Cautious/Full 访问) | `PermissionProfile` (`loushang.harness.permissions`) | 有效执行配置；审批权限快照 |
| **有效执行配置** | 一个执行尝试的非扩宽决定权冻结 | `EffectiveExecutionProfile` (`loushang.harness.authorization`) | 权限配置 |
| **审批权限快照** | 请求、会话授权项中的读取模型项，保留规则 | `ApprovalPermissionsSnapshot` (`loushang.harness.approval.grants`) | 权限配置 |
| **授权项提案** | 拟议，尚未印发会话作用域决定权，附在请求上 | `ApprovalGrantProposal` (`loushang.harness.approval.requests`) | 授权项 |
| **授权项** | 已发行会话作用域决定权存储，供预先授权 | `ApprovalGrant` (`loushang.harness.approval.grants`) | 提案授权项 |

将类型名称与这些术语对齐的公用类型重命名被故意推迟：已执行的契约是兼容性基线，任何重命名都必须在第二次 Product 使用方修改契约后跟随弃用策略。

### 7.1 执行主体

```python
ActorKind = Literal[
    "user",
    "root_agent",
    "child_agent",
    "product",
    "extension",
    "mcp_peer",
    "work",
    "daemon",
]

@dataclass(frozen=True)
class ActorRef:
    kind: ActorKind
    actor_id: str
    product_id: str
    session_id: str | None
    parent_actor_id: str | None = None
    work_run_id: str | None = None
```

执行主体标识是明确的。工具调用不再意味着根 Agent 是调用方。

### 7.2 Action

```python
@dataclass(frozen=True)
class ActionRequest:
    action_id: str
    revision: int
    actor: ActorRef
    kind: ActionKind
    parameters: JsonObject
    resources: tuple[ResourceClaim, ...]
    effects: EffectSet
    context: ExecutionContext
    origin: ActionOrigin
    fingerprint: str
```

`action_id` 识别逻辑提案。`revision` 任何与安全有关的输入变更的递增。每个实际运行在事件流中也得到一个不同的执行尝试 ID。一次许可授权项与一个动作修订版本挂钩，由一个执行尝试消耗；重试不要静默地重复使用它。

`ActionKind` 可扩展但名称空格：

```text
tool.call
process.exec
filesystem.read
filesystem.write
filesystem.delete
network.connect
secret.read
workspace.create
workspace.integrate
vcs.publish
agent.spawn
mcp.connect
mcp.invoke
daemon.control
product.export
```

动作适配器必须：

- 验证和冻结参数；
- 相对于实际执行目录的路径；
- 识别资源和效应；
- 校正敏感信息呈现和事件的含值；
- 产生一个确定性指纹超过可执行文件快照。

指纹涵盖与安全有关的价值，例如：

- 执行主体和委派消息封装；
- 动作类；
- executable/arguments/stdin；
- 已解决 cwd 和路径；
- 相关的环境名称和非敏感信息值；
- host/port/protocol 网络；
- MCP 服务端标识、工具名称和 schema/version；
- 工作区和分支标识；
- 请求的权限增量。

### 7.3 资源声明与副作用

```python
@dataclass(frozen=True)
class ResourceClaim:
    kind: Literal[
        "path", "network_host", "secret", "workspace",
        "repository", "mcp_server", "agent_tree", "product_resource"
    ]
    identifier: str
    access: tuple[str, ...]

@dataclass(frozen=True)
class EffectSet:
    filesystem: frozenset[str]
    process: frozenset[str]
    network: frozenset[str]
    vcs: frozenset[str]
    external: frozenset[str]
    orchestration: frozenset[str]
```

工具特有的语义适配器比通用的子字符串规则更受欢迎。例如，Coding 的 Bash 适配器可能会解析命令前缀和管道，而一个 PPT 适配器则描述了一个外部资产上传，而不假装是一个 Shell 命令。

### 7.4 权限配置

```python
@dataclass(frozen=True)
class PermissionProfile:
    filesystem: FilesystemPermissions
    process: ProcessPermissions
    network: NetworkPermissions
    secrets: SecretPermissions
    tools: ToolPermissions
    workspace: WorkspacePermissions
    agents: AgentPermissions
    mcp: McpPermissions
```

这个配置是最大有效决定权传递给执行的。策略可能会缩小范围。审批可在适用的最高限额内选择授权项。任何决策都不得将其扩大至超出管理范围，Product，父级授权限制或执行器限制。

`harness.authorization.EffectiveExecutionProfile` 搭载了目前可执行的文件系统根目录和网络决定权，与请求的配置与其上限相交，将当前的 Policy/Approval 决策，项目调整为 `SandboxScopeRequest`。敏感信息过滤、特权和外部副作用权限仍留在授权交付批中；在其网关迁移前，不得声称其为沙箱强制执行。

### 7.5 策略判定

```python
PolicyDisposition = Literal["allow", "deny", "require_approval"]

@dataclass(frozen=True)
class PolicyVerdict:
    disposition: PolicyDisposition
    code: str
    reason: str
    risk: RiskLevel
    trace: PolicyTrace
    effective_permissions: PermissionProfile
    obligations: tuple[PolicyObligation, ...]
    approval_plan: ApprovalPlan | None = None
```

`PolicyTrace` 记录评价了来源，并匹配规则 IDs。`obligations` 代表要求的行为，如审计，沙箱隔离，校对，速率限制或者一个明确的用户审查员。

旧的模棱两可的 `ask` 名称被 `require_approval` 所取代：它是策略判决，而不是对某个特定的 UI 的指示。

## 8. 策略模型

### 8.1 约束与决策规则的区别

一个简单的“最后规则胜”命令是不安全的。运行时采用两个阶段：

1. **计算决定权上限**
   - 硬 Harness 不变量键；
   - managed/organization 制约因素；
   - Product 制约因素；
   - executor/sandbox 能力；
   - 父级对子项委派。
2. **在上限内选择行为**
   - 明确否认；
   - 现有授权项；
   - user/project/session 规则；
   - 模式回退。

一个允许规则只能在上限内选择行为。它不能抹去上限上的否认。

### 8.2 策略来源

```text
hard Harness invariant        immutable
managed policy                organization-controlled, read-only locally
Product policy profile        Product-owned semantic constraints
user policy                   user-owned durable preferences
trusted project policy        repository-local, trust-gated
session policy and grants     ephemeral
action grant                  one-shot
```

对于在同一个合法决策权限上竞争的行为规则：

```text
deny > require_approval > allow
```

用户可能总是缩小决定权。内容项目不能静默地给予自己更多的决定权。一个扩展只在扩展注册的信任和能力消息封装范围内贡献规则。

### 8.3 模式

模式选择回退行为；它们不能超越限制：

| 模式 | 默认行为 |
|---|---|
| `standard` | 允许例行的局部 Coding 和动作而不检测出门效应；需要审批来扩大效果 |
| `plan` | 允许有界限的读物；拒绝变更和发布 |
| `accept_workspace_edits` | 允许绑定的工作区编辑；仍为关卡 Shell，网络，敏感信息和发布 |
| `non_interactive` | 除非存在有效的授权项，否则将未解决的审批要求转换为拒绝 |
| `unrestricted` | 允许最高达到所配置的上限；硬不变量仍为 |

产品可能选择一个默认模式和呈现的标签，但以上含义是常见的。

Sandbox 配置与这些模式是正交的。由于没有配置，OS 沙箱被禁用，`standard` 依赖于语义策略。当沙箱隔离被明确启用时，`sandbox_requirement=best_effort|required` 是独立的，默认值是 `best_effort`；不可用的最佳效果强制执行优雅地降解为语义策略。管理好的部署可以在没有后端的情况下选择 `required` 并失败启动或执行。仅启用阶段 A-C 沙箱就保留了宿主的网络，如此例行的 `git`，`gh`，`curl`和依赖发现继续工作。未来有效的权限配置，而不是沙箱允许切换，将个人动作缩小为公共阅读，限制或拒绝网络访问。

### 8.4 评价失败

每一份策略贡献项都声明失败是否意味着：

- `deny`；
- `require_approval`；
- `abstain`。

只有受信任的非强制性咨询来源才能弃权。管理，Product 约束，犬科化和动作适配器失败失败时拒绝操作。默认值没有通用的异常路径允许。

## 9. 授权

审批生产一个解析，并可以创建授权项：

```python
GrantScope = Literal[
    "action",
    "turn",
    "session",
    "work_run",
    "workspace",
    "project",
    "user",
]

@dataclass(frozen=True)
class AuthorizationGrant:
    grant_id: str
    subject: ActorMatcher
    action: ActionMatcher
    resources: tuple[ResourceConstraint, ...]
    permissions: PermissionProfile
    scope: GrantScope
    issued_by: ReviewerRef
    issued_at: datetime
    expires_at: datetime | None
    source_request_id: str
    revocable: bool = True
```

### 9.1 授权提案

审批屏幕可以提供：

- 允许这个动作精确一次；
- 允许会话的安全匹配器；
- 添加经验证的 user/project 规则；
- 否认；
- 拒绝反馈；
- 中止为拥有的轮次或运行。

这些选项由策略和动作适配器生成。模型不能发明持久化目的地或无约束匹配者。

示例：

- 进程：允许精确的规范命令一次；
- 进程：允许会话在此工作区中有一个经过验证的可执行文件前缀；
- 网络：为会话允许一个宿主；
- 文件系统：允许在一规范工作区根目录以下写；
- MCP：允许一个 server/tool/schema 拖转；
- 子 Agent：允许当前父级以下一个允许的 Agent 类型。

持久化提案需要比会话更严格的校验器授权项。

## 10. 审批生命周期

### 10.1 请求与解析

```python
@dataclass(frozen=True)
class ApprovalRequest:
    request_id: str
    action: ActionSnapshot
    policy_verdict: PolicyVerdictRef
    available_options: tuple[ApprovalOption, ...]
    presentation: ApprovalPresentation
    created_at: datetime
    expires_at: datetime | None
    revision: int

ApprovalOutcome = Literal[
    "allow_once",
    "allow_with_grant",
    "deny",
    "abort",
    "expired",
    "cancelled",
    "superseded",
]

@dataclass(frozen=True)
class ApprovalResolution:
    request_id: str
    expected_revision: int
    action_fingerprint: str
    outcome: ApprovalOutcome
    selected_option_id: str | None
    reviewer: ReviewerRef
    feedback: str | None
    resolved_at: datetime
```

### 10.2 状态机

```text
proposed
   |
   v
pending -------------------------------+
   |                                   |
   +-> allowed_once                    |
   +-> allowed_with_grant              |
   +-> denied                          | terminal
   +-> aborted                         |
   +-> expired                         |
   +-> cancelled                       |
   +-> superseded ---------------------+
```

只有 `pending` 接受一个解析。协调器将请求标识，修订版本，动作指纹，审校决定权和选项 ID 比作一个原子完成操作。

### 10.3 评审通道

协调器可能会将同样的待处理请求暴露给：

- 本地 TUI；
- CLI/RPC 客户端；
- 经认证的守护进程客户端；
- 策略钩子；
- 受约束的自动审查员。

首个有效的终端解析获胜。后来的响应被记录为过期，并被忽略。钩子或自动审查员只能在所配置的上限内作出决定；高风险动作可能要求用户审查员。

### 10.4 呈现是一个投影

关闭 TUI 接口不变更授权状态，除非用户明确选择否定或中止。在已执行的会话基线中，解析一个演示人将请求留在实时协调器中。一个未来的 Work/daemon 负责方可能会持续请求直到期或者另一个由策略定义的终态转换。

呈现模型包括：

- 执行主体和 parent/child 来源信息；
- 可读动作摘要；
- 有类型的 resource/effect 摘要；
- 风险和符合策略理由；
- 准确可用的选项；
- 到期和持久化目的地；
- 已编辑技术细节。

### 10.5 职责归属与关闭

每个请求有一个连续性负责方：

- `session`：取消或替换该会话取消有待请求的授权项并撤销其会话授权项；
- `work_run`：TUI/session 分遣队不取消；Work 生命周期解决取消并重新启动；
- `daemon`：守护进程存储拥有到期并重新附着；
- `action`：请求以一个执行尝试结束。

关闭一个子 Agent 取消它的会话负责等待请求。关闭根会话递归取消由会话负责的子项请求，但不会删除已经转移到持久化 Work 负责方的请求。持久化因此是一种明确的职责归属传输，而不是将一个请求写入磁盘的意外后果。

### 10.6 跨异步等待确认同一动作

`InteractiveApprovalResolver.confirm(request)` 为协调的 Product 动作提供麻黄 `ApprovalConfirmation`。它可以重新使用目前匹配的原生会话授权项或保留策略规则。没有这种事实，发放需要接受的交互式 `handle_result` 响应；plain 允许来自无头回退的决策不发出确认。普通 `resolve` 和工具授权保留现有的行为。

`require_current_confirmation(confirmation, request=...)` 验证了发行的解析器对象标识，确切的冻结请求及其当前 grant/rule，如果适用的话。复制字段或回放放序列化值不会创建决定权。`allow_once` 的确认与动作的准确协调一致；它不会成为工具授权项或可重复使用的能力匹配器。产品继续在每个副作用边界分别检查当前执行主体，策略和执行的上限。

解析器最多承认64个未确认的动作。`release_confirmation` 释放或撤销交付的事实。执行主体取消和执行主体批准撤销执行主体交付的事实无效。Session close/dispose 将所有确认事实无效，包括当同一解析器重新开放时。现有的会话呈现近处的授权项留存额保持不变。Cancelled/denied 服务生没有离开确认事实。混合请求可重新使用接受的会话授权项；一个动作的 `allow_once` 响应不能确认另一个动作。

Coding 的恢复权限请求绑定了确切的目标 Session/leaf，祖先，计划，主体，候选项时代和负责方观测到的权限扩张到这个原来的负责方。这个确认先决条件并不计算活策略，解决激活效果或使恢复自行准备。

恢复可以将原生 `EffectiveExecutionProfile` 附加于其确切确认请求。授权负责方的 `execution_profile_expansion_codes` 比较 readable/writable 根目录，否定子树和网络排名。缺少的基线显然不明。比较以每个字段的 64 根目录为界，只是数据：一个历史基线或空差不能证明一个活主体，策略或审批。

Coding 的原生审批请求带有可审查的当前作用域数据和一个指纹，与 16 KiB 绑定的扩展码。重排需要一个与确认的作用域匹配的明确提供的作用域流，然后检查相同的原解析器的确认。选择或修改作用域无法借用事实。Current actor/Policy 生产方和副作用收尾仍然是单独的强制关卡。

最初的 `ScopeBoundProcessLauncher.execution_profile_ceiling` 将其冻结的网关上限暴露为读数据。这不是进程启动授权项，也不是 OS 的证据限制。特别是，一个残疾的 Sandbox 的 ExecService 可能没有执行配置，而原来的进程网关仍然有一个管理下的上限；使用方必须分别检查正确的负责方和 Sandbox 状态。

恢复也可以将当前值原生策略配置绑定在这个准确的请求上。`PolicyEngine.configuration_fingerprint` 观测到有序的原生规则输入，每个字段最多有 256 规则，16 KiB 编码数据。`PermissionProfilePolicyEvaluator.configuration_fingerprint` 包括实时 requested/effective 配置和上限加上选定的原生规则输入。默认 Workspace 策略选择从最初的设置负责方读取了管理的规则，用于观测结果和评价；已存在的选择，从而拒绝新配置的荣誉。注入自定义策略工厂保留了现有的评价契约，需要自己的观测结果条目。

与策略绑定的确认要求重新验证时明确提供流原生策略。原审批负责方将重建的精确请求与其保留事实进行比较，包括变更在等待确认时。此指纹是一个配置依赖，而不是执行主体准入，策略判决，可执行文件编码标识或外部副作用收尾。在执行之前仍然需要这些负责方检查。

## 11. 必经的权限执行网关

每个效果的工具或 Product 操作都使用一个网关：

```python
result = await authorization.execute(
    proposal=tool_adapter.propose(call),
    executor=tool_executor,
)
```

执行器消耗网关的冻结规范动作，而非原可变的工具调用对象。否则，一个调用方可以为一个快照获得审批，并执行另一个。

网关拥有此序列：

```text
1. validate and canonicalize proposal
2. freeze ActionRequest and fingerprint
3. derive resource claims and requested effects
4. compute authority ceiling
5. evaluate policy and existing grants
6. deny, or create/wait for approval if required
7. validate and install any selected grant
8. materialize the executable request again
9. compare the execution fingerprint with the authorized fingerprint
10. re-evaluate if security-relevant state changed
11. execute with the effective PermissionProfile/sandbox
12. publish terminal audit events
```

步骤 8 – 10 防止由于改变 cwd，环境，symlinks，MCP 模式，工作区标识或命令材料而导致 check/time-使用时间错误。

工具保留其执行者。他们不再各自执行自己的审批算法。

当前的 Workspace 网关发布如下具体 Session 事件序列：

```text
tool_action_frozen
tool_policy_evaluated
[tool_approval_requested -> tool_approval_resolved]
tool_execution_started
tool_execution_completed | tool_execution_failed
```

拒绝在策略或审批事件之后结束，因为执行从未开始。使用 `phase=pre_execution` 进行执行前的重新验证或观测结果钩子失败发布 `tool_execution_failed`；执行器失败使用 `phase=execution` 键。一台尝试的所有事件都携带同样的动作指纹。

`tool_execution_started` 前的审计传输失败为失败时拒绝操作，副作用不引用。在成功非幂等的副作用，失败发布 `tool_execution_completed` 之后被登录，但没有轮次承诺的副作用输入可重试的工具失败。如果执行器本身失败，则原失败仍然为主，一个终端审计失败作为诊断上下文附上。

## 12. Runtime 组件与端口

这是持久化装配的概念。已实施的 local/session 装配是 15 节中的重点模块布局；它故意不发布单体 `AuthorizationRuntime` 对象或持久化存储端口。

```text
AuthorizationRuntime
  |- ActionAdapterRegistry
  |- PolicyRuntime
  |- GrantStore
  |- ApprovalCoordinator
  |- EnforcementGateway
  |- AuthorizationEventSink
  `- PermissionEnforcerPort
```

### 12.1 策略运行时

```python
class PolicyRuntime(Protocol):
    async def evaluate(
        self,
        action: ActionRequest,
        context: PolicyContext,
    ) -> PolicyVerdict: ...
```

对所提供的快照的评价是确定性。追踪型机车无 UI 型或执行器型机车可检查，可试制。

### 12.2 存储

```python
class GrantStore(Protocol):
    async def applicable(self, action: ActionRequest) -> tuple[AuthorizationGrant, ...]: ...
    async def put(self, grant: AuthorizationGrant) -> None: ...
    async def revoke(self, grant_id: str) -> bool: ...

class ApprovalStore(Protocol):
    async def create(self, request: ApprovalRequest) -> None: ...
    async def get(self, request_id: str) -> ApprovalRecord | None: ...
    async def resolve(self, resolution: ApprovalResolution) -> ResolveResult: ...
    async def pending(self, query: ApprovalQuery) -> tuple[ApprovalRecord, ...]: ...
```

初始交互会话使用内存中执行。Work/daemon 使用同为语义的持久化实现。

### 12.3 评审者端口

```python
class ApprovalReviewChannel(Protocol):
    async def publish(self, request: ApprovalRequest) -> None: ...
    async def withdraw(self, request_id: str, revision: int) -> None: ...
```

评审通道发布分辨率回协调器。他们不会直接从 `publish()` 返回布尔。

### 12.4 权限执行者

```python
class PermissionEnforcerPort(Protocol):
    async def execute(
        self,
        action: ActionRequest,
        permissions: PermissionProfile,
        operation: AuthorizedOperation[T],
    ) -> T: ...
```

Coding 可以绑定进程和工作区沙箱隔离。PPT 可能约束 file/export 约束。Harness 契约并不假装所有产品执行 Shell 命令。

## 13. 事件与审计

授权发布产品无关事件：

```text
authorization.policy_evaluated
authorization.approval_requested
authorization.approval_presented
authorization.approval_resolved
authorization.approval_expired
authorization.approval_cancelled
authorization.grant_created
authorization.grant_revoked
authorization.action_authorized
authorization.action_revalidated
authorization.action_started
authorization.action_completed
authorization.action_failed
```

每个事件携带稳定的引用：

- action/request/grant ID；
- actor/session/work 引用；
- 动作型和指纹型；
- 策略代码、规则 IDs 和风险；
- 解析来源和作用域；
- 已编辑的资源声明；
- 序列和时间戳。

常见的事件流记录只是结构上经编辑的动作摘要：动作指纹，能力分类，安全命令形式和识别 executable/operation 名称，参数和命令计数，策略代码，审批 ID，执行配置 counts/network 模式以及结果。它不包含完整的命令，cwd，路径或文件名，文件内容，stdin，环境名称或值，Policy/Approval 自由形式的原因，异常消息，符号或凭据。

如果部署需要原始完整的命令作为证据，它必须绑定一个明确允许的限制性证据存储，并有单独的访问，保留以及编辑策略。通用的 Session/Work 事件流不是存储，决不能作为生证据的方便拷贝。

Session，Work，守护进程，CLI，TUI 和诊断信息对这些事件进行项目，而不是发明单独的审批生命周期。

## 14. 与现有 Loushang 系统集成

### 14.1 Workspace 工具与 Coding

每个工具在其执行器之外注册一个动作适配器：

| 工具/动作 | 适配器职责 |
|---|---|
| `read`、 `grep`、 `ls` | 规范路径与读取范围 |
| `write`、 `edit` | 规范写集和工作区边界 |
| `bash` | 实现命令，cwd，env，stdin，解析效果 |
| Git 发布 | remote/ref/repository 和外部发布副作用数据 |
| 工作区集成系统 | 来源工作区，目标分支，patch/diff 标识 |

Product 拥有其策略配置，风险副本以及执行器绑定。Harness 拥有默认语义适配器，并授予提案契约；Product 可能额外贡献有类型的适配器，但不会叉掉审批状态机或坚持原命令前缀。

活动模式和经过编辑的能力概要可以显示给模型，这样它就可以避免徒劳的调用，但提示词和工具描述是咨询性的。强制执行从来不相信模型对其权限的理解。拒绝或取消的动作返回一个绑在动作 ID 上的结构化工具结果；它不是作为第二合成用户消息注入的。

### 14.2 Harness TUI

审批仍是常见的 Harness TUI 能力。当前布尔 `ApprovalSurfaceDecision` 成为有类型的选项选择：

```python
ApprovalSurfaceDecision(
    request_id=...,
    revision=...,
    option_id=...,
    feedback=...,
)
```

接口读取待发记录，可在 `/agents`，会话导航后重新开放或客户端重新接载。产品可能添加细节投影仪，但常见的选项语义和过期结果处理仍然为 Harness 负责。

### 14.3 多 Agent

子项收到明确授权 `PermissionProfile`：

```text
effective child ceiling
  = managed ceiling
  ∩ Product ceiling
  ∩ parent delegated envelope
  ∩ AgentTypeSpec limits
  ∩ workspace/executor limits
```

子项审批发送到根目录审批协调器时有：

- 子项 `ActorRef` 和父级链；
- Agent 路径和运行轮；
- 工具调用/动作来源；
- 准确的动作指纹。

它不是通过普通的模型邮箱交付的。审批不唤醒父级模型。父级或用户只能在子项授权的上限内批准。

### 14.4 Work 与 Method

Work 项目授权事件并拥有持久化等待：

```text
running
  -> waiting_for_approval(request_id)
  -> running | denied | cancelled | expired
```

`WorkStepRun.approval_ref` 指向共享的审批记录。Method 可以宣布一个审批关卡，但它不能解决或坚持审批本身。

### 14.5 守护进程

守护进程绑定一个持久化 `ApprovalStore`，并认证评审客户端。重新启动时：

1. 等待请求的重新装入；
2. 恢复拥有 Work 检查点；
3. (a) 仍为有效的请求；
4. 过期无效的请求；
5. 以修订版本和指纹拒绝过期客户端响应。

非交互式守护进程默认值未解决的审批拒绝或持久化根据 Work 配置等待；它从来没有静默地自动发音。

### 14.6 MCP

MCP 使用两个独立的动作：

1. `mcp.connect`：此 server/connector 是否可信并启用；
2. `mcp.invoke`：是否授权使用此确切的服务端工具调用。

指纹包括服务端标识，连接器标识，工具名称和 schema/version。管理许可列表和拒绝列表都制约着动作。服务端不能批准自己的调用，除非明确信任的策略通道允许缩小行为。

### 14.7 扩展

目前“排他性审批替换”扩展槽位被删除。扩展可贡献：

- 有类型的动作适配器用于其本身的动作；
- 范围决策规则；
- 咨询审查员；
- 呈现详细投影仪。

它们不能取代 `ApprovalCoordinator`，`GrantStore` 或 hard/managed 约束阶段。贡献项申报为信任类和失败行为类。

### 14.8 设置与 CLI

首款共享实现曝光3个用户造型权限模式：

| 模式 | 审批行为 |
|---|---|
| `standard` | 保持经验第一默认：常规工作区工作收益；门形效果询问 |
| `cautious` | 在直接的工作区写和编辑前询问 |
| `full_access` | 在明确确认后跳过自行酌定的 `ask` 结果 |

这些模式是实时 Product 的偏好，而不是每动作强制执行配置冻结。Coding 在授权每个新动作之前，先为 Standard/Cautious 选择工作区执行权限，为宿主执行权限选择 Full Access。`full_access` 不能在管理下拒绝轮次允许或超过明确的执行器上限，即要求的工作区沙箱，父级委派或 `AgentTypeSpec` 上限。管理中的 `PermissionProfileCeiling` 可禁用模式；已停用的模式随其原因而可见，但无法选中。

有效的模式按以下顺序解决：

```text
session choice
  over project choice
  over user choice
  bounded by the managed ceiling
```

项目和用户默认值在现有设置层中持续存在；会话选择是内存中。交互式 `/permissions` 选择总是立即适用于当前会话。选择工程或用户也会在应用会话覆盖之前保存该默认。保存一个默认必须在更改当前会话之前成功；错误没有报告为成功模式变更。这样在保存用户默认时，现有的工程偏好会完好无损。新会话继续使用以上优先。基础的 SettingsManager 范围设定器保留其层只保留语义。策略包装器读取每个评价的活性设置，所以改变一个模式会影响下一个工具动作而不重建工具注册表。

`/permissions` 是一个常见的 Harness TUI 中心，有两个制表符：

- **模式** 选择 `standard`，`cautious` 或 `full_access` 为会话，会话 + 项目默认或会话 + 用户默认。`full_access` 在允许它或保存一个持久化默认时，包括当当前的会话已经是 Full Access 时，需要第二次确认。
- **保留** 在请求之前重新开放，并撤销 session/project/user 权限。

状态行可能将有效的模式显示为 `perm=<mode>`。模式变更发布已编辑的 `session.permission_profile_changed` 事件与先前的，请求的，有效的以及作用域字段。刷新后的权限页也保留了即时会话应用程序和保存的默认的确认，因此重新打开的页面无法隐藏在会话的瞬态行后面的反馈。

额外曝光设置：

- 当前授权模式；
- 有效的制约；
- 带有来源信息的 user/project/session 规则；
- 活期和过期授权项；
- 待定请求；
- 无法本地编辑的管理字段。

CLI 和 TUI 变更在持久化之前被验证。建议命令是：

```text
/permissions
/permissions mode <mode>
/permissions grants
/permissions revoke <grant-id>
```

产品可以选择别名，但在共享的运行时上运行。

### 14.9 不同 Shell 中可恢复的 Git 操作

标准模式不只因为 Git 变更本地历史或参考而问。相同的字形 Git 分类适用于直执行，POSIX 贝壳，PowerShell 和 Cmd。范围包括常规检查、暂存、提交和修改提交、分支与标签变更（含强制移动或删除本地引用）、合并、变基、拣选、回退提交、非硬重置、仅恢复索引、暂存栈操作（含删除本地暂存栈引用）、非强制工作树变更、远端配置、获取和拉取，以及模拟发布。Repeated/attached `-C`，仓库路径，理解仅数据 `-c` 选项和字面 Git 专用命令 chains/pipelines 使用相同的规则。本地 ref 变更离开 Git 对象，直到 pruning；它们不承诺永久恢复或新的检查点服务。

分类器检查链中的每个命令，将引用的消息保存为数据。它不能授权一个非 Git 尾部，动态扩展，混合处理流程，重定向，可执行文件配置覆盖或未知的 Git 别名，只需识别一个脚本的起始。这些脚本保留了方言现有的回退。所管理的规则和所宣布的效果会像以前一样得到评价。

标准仍然要求发布，uncommitted/untracked 内容损失(`reset --hard`，强制 checkout/switch/rm/mv，工作树还原，`clean`，强制工作树移除)，恢复 object/reflog 普鲁士并明确执行附加程序(`rebase --exec`，`submodule foreach`，`bisect run`，外部 diff/merge 工具)。全面进入继续抑制在现有执行上限内随意提出要求。

设置优先级仍为存储契约。交互式应用程序为 AgentSessionApprovalRuntime 所拥有；前会话 Coding 恢复适配器不批准恢复准入则适用相同的选择语义。Git 语义分类仍然由策略拥有，而不是由介绍者或审批经纪人拥有。这只修改了本地的互动和分类；它不选择新的沙箱模式或回放坚持审批回执作为决定权。

#### 完全访问执行选择

接受契约：根目录 Coding 会话 's Full Access 选择适用于文件系统工具，Shell 命令和托管进程立即启动，不重启会话或重建能力图。Standard/Cautious 选择工作区配置；全程选择宿主配置，与不可变 Product 交叉，注入执行器，并下放上限。宿主访问指的是 POSIX `/`或 Windows 驱动根目录和工作区 UNC 共享，在现有 OS 账户下。它不给予 OS 权限，也不给予绕行管理下的否认。`required` 沙箱保留了工作区上限及其现有的失败时拒绝操作后端行为。启用的 `best_effort` 沙箱通过现有的后端接收选定的作用域；更改模式不禁用后端。

Coding 拥有实时选择到 `CodingExecutionAuthority`。Harness 提供 `ExecutionProfileProvider` 和 `select_execution_profile`，使选择与不可变的上限相交。ExecService，工作区操作和托管进程网关也参考了相同的负责方。Standard/Cautious 文件工具仍限于工作区本身；链接工作树进程所需的额外共享 Git 元数据根目录不允许文件工具访问。持久化输出适配器转发了代表当前配置，而不是复制其启动值。设置优先级，用户默认持久化和恢复准入保持不变。

进程和 Exec 网关在异步策略和审批工作之前冻结选择；切换到 Full 无法扩展等待的授权。关系图负责的文件系统维度在自己的路径准入边界读取 live 选择。切换到 Standard/Cautious 限制了新的操作；它不会终止已经运行的进程。沙箱作用域也与任何供应的冻结动作配置相交，因此一个介入的模式变更无法扩展动作的封装作用域。无模型工具参数选择可信任的提供商或提高其最大值。
