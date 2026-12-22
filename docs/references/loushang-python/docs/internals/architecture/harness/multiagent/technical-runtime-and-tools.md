# 多智能体运行时、调度与工具

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/multiagent/technical-runtime-and-tools.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/technical-runtime-and-tools.md)（机器辅助翻译）

## 决策摘要

多 Agent 有两个故意分开的层：

```text
technical multi-agent runtime     scheduling multi-agent
how agents cooperate             why, when, and until what outcome they run
```

技术运行时先行实施。它拥有 Agent 标识，上下文隔离，訊息，决定权，执行附着和实时事实。它不知道一个 Method 计划，一个 Work 运行，一个验收规则或者一个 Product 交付物。

Product 选择了任务策略和验收条件。它可以将 Method 计划与持久化 Work 绑定到 [HarnessWork](../../harnesswork/README.md)。技术的运行时坐标为活 Agent，且不依赖于 Method 或 Work。

## 技术 Runtime

### 物理模块

第一个实现刻意有四个架构职责模块，而不是每候选项职责个一个模块。任务职责归属被保存在一个控制拥有的支持模块中，因此纯同步控制面不会吸收 asyncio 生命周期代码：

```text
loushang.harness.multiagent/
  types.py
  registry.py
  context.py
  control.py
  run_handle.py  # control-owned async task lifecycle helper

loushang.harness.session/
  multiagent.py   # live Product-session adapter
```

| 模块 | 负责的事项 | 重复使用而不是重现 |
|---|---|---|
| `types.py` | `AgentPath`，`AgentTypeSpec`，`SpawnRequest`，`AgentFact`，决定权，使用量和工作区协议 | — |
| `registry.py` | 树地址，reservation/commit/rollback，open/closed 条目，后裔查找 | 内存中数据结构 |
| `context.py` | fresh/fork 上下文计划，会话记录水印，确定性历史重建，承认工具名称，审批来源信息 bubbling | 会话记录仓库与 `ApprovalRequest` |
| `control.py` | 创建子进程，消息路由，生命周期状态转换，关闭，决定权检查，事实发布 | 注册表与不可变事实 |
| `run_handle.py` | 每回合一个拥有的任务，醒悟，interrupt/await，在关闭前处置 | `HostRuntime` 和 `run_agent()` 通过窄圆驱动程序 |
| `session/multiagent.py` | 生活动句柄职责归属，`AgentInputFacade`，明确 `SessionSubagentBinding`，会话树操作，完成通知策略，生命周期钩子装配 | `HostRuntime`、`HostInputQueue`和会话生命周期钩子 |

`LifecycleProjection` 和 `Limits` 仍为职责名称，而非强制文件。`AgentInputFacade` 位于薄的会话适配器中，因为它包裹着已经存在的 Product 队列；这不是第二个队列。`SubagentRunHandle` 是一个有意的异步支持文件，因为任务职责归属和取消竞态需要独立测试边界。

### 执行与 Workspace

第一阶段有一个实际执行环境：即当前的会话。纯 `control.py` 仍为同步；`session/multiagent.py` 由现有的 `HostRuntime` 和 `HostInputQueue` 组成，而 Product 子项工厂则通过 `SubagentRoundDriver` 调整其准备的 `run_agent(AgentRunSpec)`/会话回合。它确实**不**引入一个 `AgentExecutionPort`，只是为了隐藏一个实现。

`SessionSubagentFactory.create()` 返回一个有类型的 `SessionSubagentBinding`：圆驱动程序，一个可选的输入活动端口和一个可选的初始工作区引用。驱动处理返回 `SubagentDisposeResult`，包括可选释放的工作区快照和清理错误。这些显式值在保留当前由会话负责的执行结构的同时，取代属性检测。它们都是进程内装配契约，不是远程协议对象。

远程放置不会自动添加第二个多剂运行时。远程扩展接口遵循满足使用大小写的最弱交互契约：

```text
one-shot capability
  invoke(request) -> result

asynchronous job
  submit(request) -> RunRef
  await_result(run_ref)
  cancel(run_ref)

continuous collaboration
  spawn / send / wait / list / interrupt / close

```

前两个是普通的 Harness 能力，不只因为实现使用 Agent 远程而输入 `harness.multiagent`。对于持续协作，`MultiAgentToolPack` 仍然是对模型可见的外观，其注入的实时协作扩展接口会将当前本地的 `SessionMultiAgentRuntime` 或 Session / 能力配置的一个远程协作客户端绑定。工具模式和远程传输协议仍然不同。

`AgentExecutionPort` 仍然是推迟的可选提取，而不是阶段 - 1 公用接口。单靠远程客户端并不能证明这样做是合理的。Harness 只有在至少两个物理的后端必须透明地参与同一逻辑树或共享附着，租约，栅栏，检查点，孤立项和恢复语义的情况下，才会提取最小的被验证的内部端口。宿主基础设施供应这些物质后端。`loushang.harnesswork` 不执行端口：Work 拥有接受业务生命周期和持久化事实；Product `WorkDomainExecutor` 映射业务步骤到 Harness 执行和执行事实映射回 `WorkEvent` 值。

client/server 依赖方向和状态模型号的编号参见 [远程 Agent 能力边界](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/multiagent/remote-agent-capability-boundary.md)。

Workspace 隔离是独立有用的，因此其内部的协议现在被定义，但在每个创建子进程上是可选的：

```text
WorkspaceLeasePort
  acquire(request) -> WorkspaceLease
  snapshot(lease) -> WorkspaceLeaseSnapshot
  release(lease) -> WorkspaceLeaseSnapshot
```

当一个创建子进程没有工作区请求时，子项以 Agent 型的默认只读语义继承父级工作区；没有获得租约。`GitWorktreeLease` 是 Coding 的第一个具体实现，不是勘探的前提条件，评审或集合 Agent。

`WorkspaceLease` 有意比 Git 工作树宽：

```text
Coding  -> shared directory, Git worktree
PPT     -> deck revision or deck branch
Design  -> canvas branch
Research-> document revision or draft sandbox
```

它的 `execution_ref` 是不透明到 Harness：Coding 将其解释为一个管理的文件系统路径，而另一个 Product 可能将其解释为甲板，帆布或修订版本句柄。

多 Agent 运行时携带不透明工作区和交付物引用；它不解析 Git 差异、幻灯片文档，也不解析模型。

### 会话适配器

`loushang.harness.session.multiagent` 是一个薄的会话适配器。它为根会话 / tree 创建一个控制实例，并将实时的会话对象转换为核心端口：

```text
session transcript       -> TranscriptSource
session approval exit    -> ApprovalExitPort
session runner/queue     -> direct HostRuntime/HostInputQueue composition
session event consumers  -> AgentFact listeners
session before_release   -> close session-owned executions
```

它不得实施叉过滤、审批策略或工具形状；这些规则仍保留在 `harness.multiagent.context` 中。

Harness 定义了 `SessionSubagentFactory` 契约，并使用现有的 Agent Session 契约为产品提供了受限的 `AgentSessionSubagentFactory`。Product 运行时建造、模型、工具、沙箱和持久化仍然是明确的 Product 投入；残疾或缺席的绑定仍为失败时拒绝操作。共享的工厂拥有创建，圆调适和依赖有序的清理，重用现有的输入外观接口，历史安装器，结果投影器和 workspace/approval 端口。它不构建任意的 Product 本身。

用户授权的 [子会话合并](child-session-composition.md) 取代了之前的双生产产品这个限定提取的先决条件。Coding 是目前生产的使用方；非 Coding 测试使用方验证扩展接口的构件，而非 Product 较广的采用中的声明。

完成通知默认至 `queue_only`：不可变通知进入父 Agent 的系统邮箱，但闲置的父级并未意外启动。Agent 循环在下一个安全边界的采样前排出邮箱，包括在工具结果之后立即排出。该通知从未输入可编辑的 steering/follow - 上队列或它们的 TUI 预览。`wake_if_idle` 是一个明确的策略。异步通知交付任务由会话运行时拥有并排水。

当会话被替换或处置时，其 `before_release` 钩子只关闭由会话负责的执行。持久化 Work 操作是已分离的，没有取消；Work 运行时仍然是它的决定权，后期的会话可能附着在它上。

### 权限与生命周期

`AgentAuthorityPolicy` 在目标解析之后和每个控制操作之前都得到评价。通信决定权刻意缩小范围，单独评价：一个子项可能总是向其直接的父级报告，而交叉分支通信则选择使用。

```text
AgentCaller(path): default authority over self and descendants only
HostCaller:        may manage the complete tree, through the same policy/audit path
Cross-branch:      denied by default; explicitly granted by product policy

CommunicationPolicy
  child -> direct parent: always allowed
  parent -> descendant:   allowed under the parent's control authority
  sibling/cross-branch:   denied by default; explicitly granted by product policy
```

终态事实在通知，清理之前写成或者概括。注册表是实时控制器层面决定权。阶段 - 1 事实使用方是最佳效果，每 Agent 排序；他们不是持久化事件日志。

### 通信模型

有两种不可互换的路径：

```text
agent message       -> target AgentInputMessage -> target HostInputQueue
completion notice   -> target system mailbox -> next model sampling boundary
agent fact/progress -> AgentFact event stream -> TUI / Work / audit consumers
```

`AgentInputMessage` 搭载消息 id，发送器路径，接收器路径，交付模式，文本，结构引用。在目标下一个允许的队列边界上作为普通的用户作用输入注入；它不是同级模块读取的隐藏会话记录。

```text
parent -> child:  send_message(child, text)
child  -> parent: send_message("parent", text)
child terminal:   control publishes terminal fact + completion notice
host   -> agent:  host sends through the same delivery path with HostCaller identity
```

`"parent"` 是一个稳定的相对目标；系统还告诉一个子项它的规范和父级路径。`send_message` 默认值改为后续交付。引导运行的目标是一个截然不同的由策略控制的交付模式，而不是任意同级模块互相打断的方法。交付到一个开放的闲置或终端目标自动启动其下一个运行；交付对运行目标队列，消息对相关边界。

完成通知不是模型作者为消息。控制从终态事实生成其不可变载荷，并通过专用通知槽发布；它确实**不** 执行通知，反复拨打 `send_message`。`AgentInputFacade` 后来将通知提交给系统邮箱，并决定闲置的父级是否应启动轮次。食谱执行器可能直接等待终态事实。这两个使用方不能同时触发一个父级模型轮次。

## 模型可调用的工具

以下是**Harness - 自主协作工具定义**：他们的模式，决定权检查，调用进入 `MultiAgentControl` 在产品之间是常见的。Product 通过正常的实时工具注册表注册被接纳子集，当前 `MultiAgentControl` 关闭；它不重新执行它们的语义，也不通过静态 capability/profile 绑定注册它们。

```text
spawn_agent
send_message
wait_agent
list_agents
interrupt_agent
close_agent
```

| 工具 | 语义 |
|---|---|
| `spawn_agent` | 同步创建一个被接纳的子项任务，注入其第一个提示词，并返回其规范路径。失败的调用生成无子项。结果稍后作为完成通知到达。|
| `send_message` | 交付一个消息。运行中的目标在适当的队列边界接收；一个开放的闲置或终端目标会自动为它的下一个轮次唤醒。|
| `wait_agent` | 等待调用方的输入活动( 完成通知，Agent 消息或用户引导)；它不调查目标，也不返回隐藏的部分输出。|
| `list_agents` | 列出调用方的决定权作用域可见的当前 live 会话树，具有状态，进度以及摘要。|
| `interrupt_agent` | 中止目标当前轮次，同时在策略允许时保留一个开放的执行。|
| `close_agent` | 不断关闭目标及其后代；这释放了由会话负责的资源和开放的 Agent 容量。终端子项在明确关闭前保持开放和可重复使用。|

稳定核心输入至 `spawn_agent` 是故意小的：

```json
{
  "name": "security_review",
  "prompt": "Review the authentication change. Read only; report risks.",
  "agent_type": "security_reviewer"
}
```

`AgentTypeSpec`，不是任意的模型请求，决定正常的模型，推理级别，工具，权限策略，创建子进程权限和工作区默认值。这可以防止协调器意外生成一个无约束的，全决定权，昂贵的工作进程。

产品可能添加受约束的工作区字段。目标 Coding 契约有两个 Claude-Code 型的案例：

```text
workspace.mode = "isolated"  -> request a managed Git worktree lease
cwd = absolute existing path  -> attach to an existing permitted directory
```

`cwd` 与管理的隔离是相互排斥的。一个管理好的工作树的真路径由系统分配并作为 `workspace_ref` 返回；它不是模型选择的。在 Product 允许的根目录下，供应的 `cwd` 必须是现有的目录。同一通用的请求由甲板，帆布代表或非 Coding 产品中的交付物引用代表。

Workspace 共享和 Git 退出标识是独立。目标模型在有效组合上使用命名为配置的：

```text
parent + current   -> children share the parent worktree
agent + detached  -> one child owns an isolated artifact worktree
agent + branch    -> one durable worker owns a branch-backed worktree
group + branch    -> one child group shares a branch-backed worktree
```

一个没有单独工作树的分支不是隔离。第二阶段只执行 `parent + current` 和 `agent + detached`；以分支为后端的配置是为后置的 Work/group 职责归属预留，并不意味着当前合并，提交，push，PR 或 group 生命周期支持。详细的职责归属，交付物适用，清理设计在 [工作区协作与 Git 变更交接](workspace-collaboration-and-git-handoff.md) 中。

已执行的阶段 - 2 模型工具尚未直接接受这两个字段。`AgentTypeSpec.workspace_mode` 选择继承的或孤立的策略；Coding 的 `implementation_worker` 和 `test_runner` 强制使用隔离的受管工作树。Coding 明确获准的 `shared_implementation_worker` 代替使用父会话已经授权，解析的 `cwd`，因此它编辑了相同的工作树和分支，并可以看到现有的未承诺的变更。它以 Product 的普通子项并发限制而不是单写入方限制为界。父级必须指定明确、不相连的文件或职责职责归属；工作进程不能返回对等端变更，父级不能在工作进程运行时编辑一个工作由进程负责的文件。同文件或紧密结合的变更保持序列或使用孤立的工作树。这是 Codex 型的编排契约型，不是通用的文件系统锁型或自动合并的协议。它也不是任意的 `cwd` 附着：模型供给的路径仍然被推迟，直到其允许的根目录策略和用户的 Facing 决定权被执行。

工具暴露为每 Agent。探险者可能没有创建子进程或近工具；协调器可以管理其后代；可要求工作进程使用孤立的工作区。可用的类型列表作为产品上下文注入，而不是烘焙成一个变化的工具模式。

### 进度、用量与通知规则

`AgentFact` 将波动性进展与终态事实区分开来。其最小形状包括：

```text
AgentProgress
  latest_input_tokens       # provider input usage is cumulative; replace, do not sum
  cumulative_output_tokens  # output usage is per turn; sum
  tool_uses
  recent_activity
  summary                   # maintained independently from activity updates

AgentFact
  kind: spawned | started | activity | progress | terminal | closed
  agent_path, parent_path, agent_type, status
  progress: AgentProgress | None
  workspace_ref, artifact_refs
  change_set_ref              # transitional compatibility; Coding leaves null
  terminal: {final_message, usage, duration_ms} | None
```

control/registry 拥有一个 Agent 化身和运行圆键的原子终端通知标记。完成，失败，明确停站，清理或赛车观察者都可能发现一个终态，但为该轮完全发布一个结构化的完成通知。会话输入外观接口将通知插入父级的系统邮箱中。通知中包括保留的 `workspace_ref` 和不透明交付物引用，因此一个父级可以定位一个工作进程的输出，而不读取它的原始侧链会话记录。过渡的 `change_set_ref` 仍然是一个无效的，提供商被解释的兼容性字段，但 Coding 的目标 Git 路径使其空出，并使用不可变 `artifact_refs`；此边界中没有额外的 Product 特有公共类型。

阶段 - 1 取消策略是 `link_parent_cancel = false`：一个异步背景子项存活了它的父级轮次中的取消。球场是内部的执行策略，从未是模型供给的创建子进程参数。它留给未来的 foreground/in 进程执行模式，明确链接子项中止作用域到它的父级。

Workspace 生命周期和版本操作仍为内部端口：

```text
WorkspaceLeasePort.acquire/release
ArtifactRevisionPort.read
ChangeSetPort.compare
ChangeApplyPort.apply
```

Product 以后可能暴露出安全包装器，如 `compare_artifact_revisions` 或 `apply_change_set`；后者总是使用产品特有冲突和审批语义。Git 合并不是通用的多 Agent 工具。

## 持久化事实

Product 映射执行事实到 Work 事件，其中需要持久化跟踪。一个实时的 Agent 树或终端任务列表不能取代 Work 日志。参见 [授权执行](../../goal-method-work/delegated-session-execution.md)。

## 呈现

`loushang.harnesstui.multiagent` 拥有与 Product 无关 `/agents` 命令接口，仅是事实使用方：

```text
AgentFact -> AgentTreeViewModel -> AgentTreeSurface
```

它重新使用 `ScreenSurfaceView`，`ScreenSurfaceCoordinator`，`ScreenSurfaceWorkflow`，状态行，Markdown 渲染，滚动以及审批接口。多 Agent 核心从不导入。

第一个执行的 `/agents` 接口是故意的只读。它从宿主开始初始化授权的实时注册表快照，然后仅通过 `AgentFact` 订阅更新。Coding 是第一个 Product 适配器，只绑定其当前的会话运行时；PPT，设计以及其他产品重新使用相同的命令和接口，与自己的绑定重用。中断和关闭仍为正常的决定权检查过的协作工具而不是 TUI-specific 控制路径。
