# 标准会话命令集

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-command-pack-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-command-pack-boundary.md)（机器辅助翻译）

## 设计决策

现有的负责方仍为规范：

| 关切 | 规范负责方 | Product 职责 |
| --- | --- | --- |
| 命令描述符、目录查找、解析和分发 | `harness.commands` | 选择命令，添加 Product 命令，并给本地 UI/transport 工程。|
| 已有序的动态命令来源装配 | `harness.session.SessionCommandRuntime` | 承认 Product，扩展和资源来源具有优先级。|
| 有类型的提示词，维修，标识，重试，队列和中止操作 | `harness.session.SessionOperationRuntime` | 选择所接纳的能力组和项目结果。|
| Session 创建、恢复、叉、替换和处置事务 | `harness.session.SessionLifecycleRuntime` | 装配 store/CWD 策略，Product 会话构造以及状态转换投影。|
| Transcript 分支导航和可选分支摘要 | `harness.transcript.AgentTranscriptNavigationRuntime` | 绑定 Product 型简易运行器，钩子策略型和事件投影。|
| Workspace 命令工具执行、取消、会话记录结果提交和上下文刷新 | `harness.session.SessionCommandExecutionRuntime` | 宾德工具，工作区，审批，提示词和结果呈现端口。|
| 标准会话命令描述符，参数解析和有类型的结果适应 | `harness.session.command_pack` | 绑定现有的 session/lifecycle/navigation/runtime 端口和 Product 呈现端口。|
| Extension/resource 命令来源投影和分发 | `harness.session.command_sources` | 绑定扩展运行时，资源绑定，Coding 诊断信息和 Product 结果投影。|
| JSONL/RPC 分帧与响应交付 | `channel` | 提供一个 Product RPC 模式和结果投影。|
| 本地命令路由，文本，剪贴板，HTML 和屏幕行为 | Product 与 `harnesstui`/`tui` | 选择路由，措辞，渲染器和终端集成。|

`harness.session.command_pack` 是可选的 Agent/session 集成软件包。在现有的会话配置已经使用的情况下，它可能使用稳定的公用 Agent 和 AI 值契约。它决不能在导入 Coding 中解决一个提供商或凭据，选择一个模型，拥有一个 Product 存储策略或者发出 Product RPC/TUI 字典。

目标装配是：

```text
STANDARD_SESSION_COMMAND_PACK
  + StandardSessionCommandProfile.select()/without()
  + a Product's existing builtin `CommandRuntimeSource`
  + callbacks bound to session/lifecycle/navigation runtimes
  + unchanged extension and resource command sources
  -> SessionCommandRuntime
  -> Product command-result projection
```

有一个命令目录和一个命令的调度器：现有的 `harness.commands.CommandCatalog` 和 `SessionCommandRuntime`。Product 现存的内置来源代表器只有获准的调用进入标准包，保留其描述符顺序。包不得引入第二个目录，命令注册表，来源订单或回退分发循环。

`harness.session.command_sources` 供应扩展和资源来源适配器。其项目仅通过 Product -- -- 绑定的扩展、资源、诊断和结果端口共享描述符和发送；它既不拥有 Product 错误，也不创建第二个来源顺序策略。

## 来源分类

原实现型机车主要集中在 `coding.session.builtin_commands` 型和 `coding.session.command_controller` 型机车。标准会话元数据，解析，有类型的执行和中性结果投影仍然通过 `harness.session.command_pack` 暴露。物理实现在 `harness.session.commands` 下由职责拆分：`catalog.py` 拥有描述符和不可变配置标识符；`execution.py` 拥有有类型的端口，参数解析和分发；和 `projection.py` 拥有中性结果形状。兼容性模块只包含明确的重排导出。通用的本地命令定义在 `harness.commands.DEFAULT_LOCAL_COMMANDS_PROFILE` 中存在。Coding 只保留目录适配器和 Product——特定的命令重叠。

| Current 命令能力 | 3 负责方波段 | Product 注入或保留负责方 |
| --- | --- | --- |
| Session 快照，手动压缩，资源重新装入 | 标准 Harness 命令机制 | Product 供应快照，压缩，并重新装入端口加显示文字。|
| 新建、恢复、叉、克隆、分支和树导航 | 标准 Harness 会话操作适配器 | Product 用品 lifecycle/navigation 端口，接受参数，叉传译和结果投影。|
| 工具选择和扩展库存 | Harness 命令机制仅由现有的中性 tool/extension 端口支持 | Product 供应描述符，准入策略，显示条目和措辞。不要移动 Coding 渲染器。|
| Session 名称变更 | 标准 Harness 命令机制 | Product 绑定会话元数据变更，并预测完成值。|
| Transcript 导出与导入 | 标准 Harness 命令机制 | Product 绑定 HTML/JSONL 导出和导入端口，选择 files/storage 策略，项目结果。|
| 剪贴板副本 | Product/TUI 边界 | 剪贴板后端和助理文本选择是呈现关注。|
| Changelog，模型，设置，终端，热键，退出，共享 | Product 本地命令 | 它们描述的是 Product，客户端，提供商或进程策略而不是可重复使用的会话操作。|
| Coding 命令描述、别名和旧版输出词典 | Coding | Harness 描述符只使用中性标识符和可用性。|

最初的共享子集是有意保守的：

```text
session, name, export, import, compact, reload, new, resume, fork, clone, branch, tree
```

`tools` 和 `extensions` 只有在它们现有的中性结果契约可以携带结构化的库存数据而不导入 Coding 时才能加入。不得仅仅因为其他产品可以显示一个类似名称的命令而予以承认。

## 共享契约

确切名称可能在实现期间进行精细化，但契约形状是固定的。

```text
SessionCommandId
  = session | name | export | import | compact | reload | new | resume | fork | clone | branch | tree

StandardSessionCommandResult
  command_id: SessionCommandId
  disposition: completed | unavailable | invalid_arguments
  value: object | None             # opaque to Harness
  error_code: str | None

StandardSessionCommandPorts
  get_session_info()
  set_session_name(name)
  export_html(path)
  export_jsonl(path)
  import_session(path, cwd)
  compact(instructions)
  reload()
  new_session(options)
  resume_session(reference, options)
  fork_session(record_id, options)
  clone_session()
  navigate_tree(record_id, options)
```

命令包必须把返回的值当作不透明对待，并且永远不能序列化，检查数据类字段，调用 `repr()`或者假设 Coding 结果类型。Product 适配器项目在操作完成后，有类型的值为传输或 TUI 表示。每个回调绑定一个已经构成的 `SessionOperationRuntime`，`SessionLifecycleRuntime`，`AgentTranscriptNavigationRuntime` 或者等效的 Product 适配器。包不会重现他们的事务行为。

参数处理是一个共享的机械契约：

| 命令 | 常态参数 | Harness 拥有的校验 |
| --- | --- | --- |
| `session`、 `reload`、 `clone` | 无 | 忽略遗留的额外参数 |
| `name` | 可选显示名称 | 空的请求清除名称 |
| `export` | 可选目标路径 | `.jsonl` 选择 JSONL 导出端口；选择 HTML |
| `import` | 需要的路径，可选 CWD | 需要第一个位置路径 |
| `compact` | 可选 `instructions` | 保留空白的请求表示缺席 |
| `new` | 可选 `cwd` | 第一个位置值是 CWD |
| `resume` | 所需 `reference` | 需要第一个位置值 |
| `fork` | 可选 `record_id` 与 `position` | 没有参数复制当前位置；显式 `position` 是 `before` 或 `at` |
| `branch` | 需要的 `record_id`，可选 `position` | `position` 为 `before` 或 `at`；TUI 的空窗体打开历史的提示词选择器 |
| `tree` | 需要的 `record_id`，可选 summary/label/instruction 选项 | 保存当前已识别的选项解析 |

解析值仍受 Product 验收。例如，Product 决定一个供给的 CWD 是否可以使用以及记录 ID 是否是一个有效的叉位。Harness 只解析，路由为中性操作。

一个被选中的命令，其回调没有绑定返回 `disposition="unavailable"` 而不调用一个 Product 操作。产品通常只选择由它们现有的操作，生命周期和导航能力支撑的命令 IDs。结果是明确的适配器结果，而不是 `SessionOperationAvailability` 的替代。

## 配置与装配

`harness.session.command_pack` 曝光一个不可变命令 ID 配置而不是一个全球可变命令列表：

```text
StandardSessionCommandProfile
  enabled_command_ids: frozenset[SessionCommandId]
  select(ids)
  without(ids)
```

它的方法返回不可变拷贝。Product 描述符元数据仍然保留在现有的描述符来源中，用于这个切换，所以公开的命令列表保持其当前的订单。Extension 和资源命令仍为单独的运行时来源；标准包在运行时时不会变更一个选中的 Product 配置。

Product 通过小适配器将包绑定起来：

```text
CODING_SESSION_COMMAND_PROFILE
  = STANDARD_SESSION_COMMAND_PROFILE
      .select({session, name, export, import, compact, reload, new, resume, fork, clone, branch, tree})

SessionCommandRuntime(
  sources=(
    coding_builtin_source(delegate_standard_commands(profile, ports)),
    coding_extension_command_source(...),
    coding_resource_command_source(...),
  )
)
```

Coding 继续选择名称，描述，兼容性别名，来源标签以及处理器优先级，如果这些标签是其公共接口的一部分。未来的研究，设计或 PPT 产品可以将相同的标准包与不同的能力和没有 Coding 导入绑定在一起。

## 范围之外

此波不为：

- 添加通用的命令语言，命令持久化，远程命令协议或第二个命令注册表；
- 使 Product 本地 UI 命令自动共享，因为它们有共同的名称；
- 将 HTML，剪贴板，终端，更改日志，设置，模型，认证，提供商或共享行为移动到 Harness；
- 变更的会话记录文件格式，叉策略，存储后端或命令传输模式；
- 轮次命令描述符进入 Product 服务定位器。
