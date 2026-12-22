# 工作区协作与 Git 变更交接

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/multiagent/workspace-collaboration-and-git-handoff.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/workspace-collaboration-and-git-handoff.md)（机器辅助翻译）

## 设计决策

是否共享工作区与 Git 检出的是哪一份代码，需要分别判断。

```text
WorkspaceScope = parent | group | agent
GitCheckoutMode = current | detached | branch
```

设计只允许以下具名配置，不允许任意组合。

| 配置 | 作用域 | 检出方式 | 含义 | 交付方式 |
| --- | --- | --- | --- | --- |
| 与父级共享 | `parent` | `current` | 子 Agent 直接修改父级当前工作树 | 修改立即可见 |
| Agent 隔离并交付制品 | `agent` | `detached` | 一个子 Agent 独占一棵处于分离 HEAD 状态的受管工作树 | 不可变的补丁制品 |
| Agent 隔离并交付分支 | `agent` | `branch` | 一个长期运行的工作单元独占一棵绑定到分支的工作树 | 分支及可选制品 |
| 组内共享分支 | `group` | `branch` | 一组子 Agent 共享一棵与父级隔离且绑定到分支的工作树 | 由该组管理的分支或制品 |

单独创建分支无法隔离工作区。多个 Agent 不能安全地在同一棵父级工作树中来回切换分支，Git 通常也不允许在多棵工作树中同时检出同一分支。因此，两种绑定分支的配置都使用独立的物理工作树。

首个交付执行器仅：

```text
parent shared
agent isolated artifact
```

基于分支的配置仍是显式扩展点。第二阶段不因此新增 Agent 类型、组生命周期、提交、合并、推送或 PR 行为。

## 层职责归属

```text
                         loushang.coding
                    implements /       \ uses
                              v         v
loushang.harness.multiagent       loushang.harness.workspace.git
  WorkspaceLease contract          Git worktree, capture, catalog,
  opaque workspace/artifact refs   preflight, apply, cleanup mechanics

              no import in either direction
```

`harness.workspace.git` 严禁导入 `harness.multiagent`。它的请求可能携带一个不透明 `owner_ref`，但从不携带 `AgentRef`，Agent-型，审批，CLI 或 TUI。Coding 的 `CodingGitWorktreeLeasePort` 仍然是适配器，将一个被获准的 `WorkspaceLeaseRequest` 转换为下 Git 机制。

共享的 Git 层拥有安全性不变量和结构化的结果。Coding 拥有一个操作是否被允许，它可能瞄准的地方，审批是如何获得的以及冲突是如何呈现的。`harness.multiagent` 从不解析一个 Git 补丁或执行应用，合并，提交，推或分支删除。

目录是 Git——此阶段中的特殊模型。跨产品保留工作区目录被推迟到另一个后端显示相同的契约。

## 与父 Agent 共享的配置

父级共享配置遵循 Codex 协作学科：

- 每个工作进程接收相同的解析父级 `cwd` 并看到对等编辑；
- 父级为各子项分配互不重叠的文件范围或职责；
- 工作进程保存无关的变更，并适应并发编辑；
- 父级在工作进程运行时不编辑工作由进程负责的文件；
- 重叠或紧凑的写入仍然是连续的；
- 提交，重置，退出，合并，推动，并发布 stay 父级负责。

这是编排契约，不是文件系统锁或自动合并的协议。Coding 现有的 `shared_implementation_worker` 是它的首个 Product 绑定。

## 各 Agent 的交付物隔离配置

隔离配置以不可变的基准提交为起点，创建一个受管理且处于分离头指针状态的工作树。

```text
base_oid = rev-parse HEAD^{commit}
git worktree add --detach <managed-path> <base_oid>
```

第二阶段默认以分离 HEAD 的方式检出，因为提交与发布由父级负责。它避免了暂时的分支职责归属和删除危险。后期的由 Work 负责的分支配置在需要长期存在的人类继续执行，推力或 PR 标识时，可以选择一个命名为分支。

管理好的根目录由 Coding 注入，必须在每一个注册的仓库工作树之外。Harness 将路径条形体化，并在创建或移除前证明封存。2B 阶段用仓库以外的 Product state/session 路径和所有注册的工作树取代 Coding 当前 `<repository>/.loushang/worktrees` 默认；初始化失败时拒绝操作如果配置的根目录被嵌入到一个内。

### 持久化记录

Git 后端在 Product 提供状态根目录下每工作区写一个记录：

```text
<state-root>/workspaces/<repository-id>/
  records/<workspace-id>.json
  artifacts/<patch-digest>.patch
  manifests/<manifest-digest>.paths
  descriptors/<artifact-ref>.json
  locks/
```

仓库标识来源于规范常见的 Git 目录。用于以后核查的标识和路径原型的记录存储；它不把可移动的分支名称当作变更标识。

最低状态机是：

```text
allocating -> active
active | retained -> capturing
capturing -> retained             # immutable artifact published
capturing -> active               # no changes relative to base_oid
retained -> applying -> applied
active | retained | applied | needs_inspection -> discarding -> discarded
any live state -> missing | needs_inspection
```

创建首先写入一个包含固定 `workspace_id`，管理的路径，`base_oid`，仓库标识和不透明 `owner_ref` 的 `allocating` 记录。只有在 Git 确认工作树创建后，修订版本比较和设置才能将记录移动到 `active`，并返回租约。重新启动核对完成确认的分配或安全清理；它还检查物理工作树和交付物，而不是盲目信任记录状态。

记录使用独立文件，跨进程加锁，修订版本比较和设置，操作 IDs，持久化临时写入以及原子替换。保留下来的工作区可能会再次进入 `capturing`，以进行后一轮后续赛。空抓取发布无交付物并返回工作区到 `active`。

取消在进入 `capturing`，`applying` 后或 `discarding` 在宣传取消前将记录移动到 `needs_inspection`。这样一来，一个实时的 Product 进程就无法将一个记录搁在瞬时状态上，否则重启核对就会离开该同为 PID 拥有的。

### 轮次交付物

子项回合在终态事实被提交之前，同时实现它的终态载荷，同时执行定界捕捉。预期超时或 Git 捕获失败离开工作区记录为 `needs_inspection`，保留工作树并用它的 `workspace_ref` 和空 `artifact_refs` 返回 `WorkspaceLeaseSnapshot`；它不升入或替换已完成的模型结果。会话驱动器通过快照进入 `SubagentRoundResult`，然后提交进入终态事实。编程错误和破损的内部不变量可能仍然会响亮的失败。清理仍然严格在终端提交之后。

每轮为独立。后续变更的工作区产生一个新的按内容寻址交付物，而不是从早先的完成通知中变换引用。

抓取代表相对于 `base_oid` 的最后文件树；层没有单独保存。一个临时索引包括履带式变更和无标记的无履带式文件：

```text
GIT_INDEX_FILE=<temporary-index>
git read-tree <base_oid>
git add -A -- .
git diff --cached --binary --full-index --no-ext-diff --no-renames <base_oid>
```

一个单独的 NUL-delimited 清单记录触摸到路径。补丁和清单字节被持久地写成散列。不可变交付物描述符装有 `patch_digest`，`manifest_digest`，`base_oid` 和仓库标识；其规范摘要为不透明 `artifact_ref`。描述符，补丁和清单在引用进入 `WorkspaceLeaseSnapshot` 之前以原子方式发布。内部 Git 命令禁用导出和钩子和运行通过已有的绑定的执行服务。Git 路径输出使用带有 `surrogateescape` 的 UTF-8，保存包含任意非 NUL 字节的 POSIX 文件名，而不是将成功的模型回合转换成解码失败。

`WorkspaceLeaseSnapshot` 收益不透明 `artifact_refs`。Coding 停止使用可变值 `git-branch:` 作为其变更标识；过渡性通用 `change_set_ref` 字段不包含新的 Coding Git 路径。

## 评审并应用

共享的 Git 层曝光结构化读取并应用机制：

```text
list / show / diff
plan_apply(artifact_ref, target) -> GitApplyPlan
apply(plan) -> GitApplyResult
discard(workspace_ref) -> GitDiscardResult
```

所要求的目标首先与装有仓库的根目录实现正常化；从嵌入的目录运行 CLI 无法使 Git 静默忽略根目录级补丁路径。`GitApplyPlan` 绑定：

```text
catalog revision
artifact digest
repository identity
target HEAD plus content-level staged/unstaged/untracked fingerprint
touched paths
```

应用是工作区的最终移交。规划要求发布运行时职责归属，一个 `applied` 工作区不能接受另一个子项后续，也不能再次输入 `capturing`。进一步的工作是从一个新的被获准的基座开始一个新的工作区，而不是回放更早的全树补丁。

规划重排描述符，补丁和清单，验证每条绑定的标识，并拒绝路径越狱，仓库不匹配，交付物腐败，并在一个触摸的路径上进行舞台，未舞台或未跟踪到的目标变更。非重叠的肮脏目标路径可能仍然存在。

Product 审批之后，应用获得一个仓库宽跨进程锁，重新验证完整的计划，重复 `git apply --check`，并且使用严格的 `git apply`，没有 `--index`，`--3way` 或 `--reject`。因此，预期的冲突在写入之前就失败了。契约不包含声明文件系统断电时的事务性，也不包含忽略锁的外部进程。

指纹哈希值 Git 的二进制文件级和未分级的 diffs，状态元数据以及路径，模式，目标以及每个无标记的未跟踪的文件的内容。因此，改变一个已经肮脏的文件的内容，即使它的瓷质状态标签没有变化，也会使一个已经批准的计划无效。

Coding 最初通过明确的 CLI 命令曝光操作：

```text
loushang workspace list
loushang workspace show <workspace-ref>
loushang workspace diff <workspace-ref>
loushang workspace apply <workspace-ref> --yes
loushang workspace discard <workspace-ref> --yes
```

应用和弃置需要明确的 Coding 确认；非交互使用必须经过 `--yes`。Model 可调用对象变更工具被推迟至审批路径被验证。应用不会提交，合并，发布或自动丢弃来源。

丢弃移除实时管理的工作树并标注墓碑，同时为审计保留不可变交付物并稳定终端引用。永久交付物清洗是一种单独的，后来具有破坏性的操作。

`WorkspaceLeasePort.release` 只释放运行时职责归属。它可以自动清理一个不变的工作区，但改变后，保留，应用或 `needs_inspection` 工作区仍然可供评审使用。因此，Session 关闭不能删除保留的工作。只有通过明确确认的 `discard`，才能对保留下来的工作区进行破坏性清除。

## 以分支为基础的配置

由分支支持的工作树被故意推迟：

- `agent + branch` 属于持久化 Work 执行和人类继续执行；
- `group + branch` 为整个组拥有一个物理工作树和分支；
- 组成员可能编辑脱节的文件，但只有组协调器拥有 Git 索引，提交，重置，退出和发布操作；
- 个人子项通知引用组工作区，而一个组检查点则生成集合交付物。

这些规则为后续一致的扩展预留空间，第二阶段无需引入 `WorkspaceGroup`、引用计数、分支目录或组级收尾 API。
