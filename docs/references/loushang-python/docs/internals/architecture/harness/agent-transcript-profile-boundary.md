# Agent 会话记录的类型和编解码

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-profile-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-profile-boundary.md)（机器辅助翻译）

## 层和职责归属

`loushang.harness.conversation` 是中立的核心层，负责通用的 `ConversationHeader`、`ConversationRecord[T]`、仓库、树、分叉、回放、目录、检查点机制及压缩规划。它不得导入 AI、Agent、Coding 或其他 Product 包。

`loushang.harness.transcript` 是建立在核心层之上的可选配置，负责定义使用 Agent 的各个 Product 共同需要的持久化语义。

- Agent 消息及其稳定的传输编解码器；
- 模型和思维选择快照；
- 命令执行记录、上下文压缩检查点和分支摘要记录。
- 应用程序消息、扩展数据、说明和会话元数据；
- 记录编解码器注册，不透明保存，状态还原，模型上下文投影，检查点解析和标准 writer/committer；
- 配置处理器中的编译进入现有的会话回放和压缩端口。

它不引入第二个仓库，分支关系图，回放文件夹或压缩引擎。导入 `loushang.harness` 绝不能急于导入此可选配置。

Product 选择此配置并只注册其不可减少的领域载荷和投影。Product 种类使用命名空间，如 `coding.patch`，`research.citation`，`design.frame` 或 `ppt.slide` 等。

## 原生传输契约

原生文件使用一个明确的会话标题区分符和版本的记录消息封装。稳定的逻辑形状是：

```python
ConversationRecord(
    record_id: str,
    parent_id: str | None,
    kind: str,
    payload_version: int,
    created_at: str,
    payload: PayloadT,
    metadata: Mapping[str, JSONValue],
)
```

JSONL 记录代表是：

```json
{"type":"conversation","version":1,"conversationId":"...","createdAt":"..."}
{"type":"record","kind":"agent.message","payloadVersion":1,"recordId":"...","parentId":null,"createdAt":"...","payload":{}}
```

`ConversationHeader.version` 版本是 file/envelope 模式的缩写。`ConversationRecord.payload_version` 版本的一种记录类型是载荷。后者必须是大于或等于一个的整数，而 `bool` 不是这个契约的整数。混合载荷版本可能发生在一个会话中。普通负载、重写或分叉从不暗中升级载荷版本；迁移是一个明确的操作。

消息封装元数据和 JSON-backed 载荷使用严格的 `loushang.foundation.json.JSONValue` 代数。

## 标准记录类别

初始配置拥有这些稳定的类型字符串：

| Current Coding 值 | 原生记录类别 |
| --- | --- |
| `SessionMessageEntry` | `agent.message` |
| `ThinkingLevelChangeEntry` | `agent.thinking_selection` |
| `ModelChangeEntry` | `agent.model_selection` |
| `BashExecutionMessage` | `command.execution` |
| `CompactionEntry` | `context.compaction_checkpoint` |
| `BranchSummaryEntry` | `context.branch_summary` |
| `CustomMessageEntry` | `application.message` |
| `CustomEntry` | `extension.data` |
| `LabelEntry` | `record.annotation_patch` |
| `SessionInfoEntry` | `conversation.metadata_patch` |

这些名称表示会话记录的类型，与 Python 模块、Agent 消息角色或事件名称无关。`agent.message` 直接携带现有的受支持 Agent 消息。模型和思考记录保存稳定的值快照，不得持久化模型注册表对象、Provider 配置或凭据。

`command.execution` 将现有的 Harness `CommandExecutionRecord`. 包起来。Harness 提供可重复使用的默认模型上下文投影，而 Product 则可能凌驾于措辞，能见度或呈现之上。

`context.compaction_checkpoint` 和 `context.branch_summary` 故意将语义区别。只有检查点型才能解决 `ConversationCheckpoint`；分支摘要是普通可见的上下文记录，从不截断历史。

说明使用明确的 set/remove 操作而不是超载 `None`。会话元数据是一个只有附件的补丁，带有脱节值，并删除了键。两者都沿着选定的会话路径进行定型减小，并且默认可以隐形到模型上下文。

## 隐藏的模型调用事实

配置还拥有三种隐藏的记录类型，用于持久化预发发送前闭合：

- `model.input.component` 保留了一个规范严格- JSON 值及其 SHA-256 内容指纹；
- `model.input.prepared` 保留有序的引用、逻辑和最后准备的载荷指纹、调用标识、来源和提交时钟以及提交的 Profile/Mount/registration 引用；
- `model.call.outcome` 在内部 Provider 重试，链接之后关闭一个逻辑调用，其完整的订制完成快照序列到一个安全完成，失败或取消最终结果。

这些记录有编解码器，但没有模型上下文或制成会话记录正文投影。可移植导出数据保留权威事实，一棵条目树可能保留其类型和记录标识，而不保留渲染它们的载荷。重复的内容被祖先记录 ID 和内容哈希值引用，而不是复制到每个快照中。被选中的路径分叉保留了历史事实不变：他们的 `conversation_id` 仍然是创造来源信息，而他们的来源和提交修订版本仍然是从那个创造会话产生的时钟。父级链接的记录祖先证明在分叉中可达；分叉本地记录位置不会重置这些原产地时钟的基数。分叉式中的新事实使用分叉式会话标识，并可能再利用可达到的组件。

v1 写入方对每个编码的默认 JSONL 记录，包括其消息封装和新线，都采用了精确的 1 MiB 上限。在记录附件和提供商传输附件之前，内容超标失败；它永远不会被截断。上限适用于两种保留 Model 输入型的共同工作单位提交边界。装配可以选择一个下限，但不能提高 v1 上限。载荷版本 2 用绑定的带类型的节点绑定，大值块，序列尾巴以及根目录仅制备的快照来取代单体值。版本 1 事实仍可读，从未重写。由于存储只作为附件，在后期组件或快照失败之前提交的组件可能仍然作为无害的可重复使用事实。只有提交的 `model.input.prepared` 记录是 Model 输入快照。

`prepared` 只证明了 AI 的最终对模型可见请求通过了其冻结的请求屏障，并且 Harness 提交其可重建的事实。传输被尝试、接受或失败并非声明。AI 拥有准备的请求值和前传输提交端口；Harness 执行的端口没有 `AI -> Harness` 依赖。单独的 `model.call.outcome` 事实可能随后关闭调用；缺失的事实仍然不明，而不是使准备的快照发生变更。这波证明了一个明确的主——轮次装配，其逻辑投影包含系统提示词，消息，工具模式以及相关的请求选项，加上 restart/source——去除重建。连接所有管理的 Session 调用和重试路径仍然是后来的闭合。

v1 快照模式要求包含名为 `system_prompt`、`messages`、`tools` 和 `request_options` 的引用，以及一个 `model_visible_headers` 引用。重建时还要求消息和工具为数组，请求选项为对象。对提供商专用的准备载荷字段不另加约束。

## 编解码器与不透明契约

会话编解码器总是验证和解码消息封装。配置然后用 `(kind, payload_version)` 选择一个载荷编解码器：

- 未注册的配对产生相同的 `ConversationRecord`，其中 `OpaquePayload` 包含防守严格的 JSON 快照，除非活动配置标记为核心，并且是重建所需的；
- 一个未知的载荷版本，用于所需的核心型失败时拒绝操作，而不是成为不透明；标准 Agent 配置将这一规则适用于两种 Model 输入；
- 注册的编解码器，拒绝其载荷报告；腐败的已知记录，不得退回不透明；
- 不透明记录仍为父级关系图的一部分并存负载，选定路径分叉，并重写为 JSON-semantic 等效；
- 不透明载荷为状态归约器 no-ops，不可见于模型上下文，不通过默认解决检查点。

保存承诺是语义 JSON 平等，而不是字节平等，场秩序，白空或逃逸拼写。

## 配置装配

`AgentTranscriptProfile` 是一个带有正交注册轴的装配根：

```text
record codecs by (kind, payload_version)
stable state reducers
model-context projectors
checkpoint resolvers
compaction dispositions
Product presentation dispositions and overrides
```

传输版本和运行时语义不共享一个生命周期。配置验证其能力矩阵，并将处理器编译为现有的 `ConversationReplayPorts`，记录端口和压缩端口。缺少减压器默认改为无操作，缺少上下文投影器改为隐形，缺少检查点解析器改为无检查点。缺失的编解码器表示不透明数据，而非第二回放路径。

选定的会话记录配置、对话存储和压缩机制通过同一个 `AgentTranscriptProfileRuntime` 绑定。`harness.session` v2 将这一绑定作为由图管理的单个生命周期候选项接管，不创建三个逻辑释放器，也不重建已选定的机制。轮次边界处可以通过现有配置绑定改变内部压缩机制的选择，无须虚构新的挂载代次。

持久化记录面向不同使用方分别投影。配置代码投影状态及 Agent 和模型的上下文，Product、Work、RPC、HTML 和 TUI 适配器分别负责各自的展示或传输投影。UI 不得从投影生成的模拟 Agent 消息反推持久化记录的含义。

## 应用消息提交

消息应用程序带有一个稳定的 `application_message_id`，与持久化 `record_id` 不同。单 `TranscriptCommitter` 拥有持久化，用于直接应用消息和消息，通过扳机轮次，下轮次，引导或后续路径。`harness.session.ApplicationInputRuntime` 拥有交付拆分；控制器，队列和 Agent 事件路由器不独立附加这些记录。

在一个进程和会话生命周期之内：

- 同一应用程序 id 和载荷返回已提交的记录 id；
- 具有不同载荷的同一应用程序 ID 引起标识冲突；
- 附录失败既不推进活叶，也不推进所提交的记录 id；
- 事件分发重试可以重复投影，但不得再次附加。

这是进程内幂等的会话记录提交。它不完全是防撞的交付。普通用户，助手和工具消息不能从这个契约中获得完全的声明。

## 会话 JSONL 与外部数据

会话 JSONL 消息封装从版本 1 开始。在 1.0 之前，早期的只开发格式不会创建兼容性承诺。特别是，Session v3 不是普通的发现或恢复的一部分。

现有的 Session v3 导入商只是明确的迁移用途：

```text
current Loushang Session format (version 3)
  -> Conversation JSONL format
```

它不参与 Conversation JSONL 的读取。1.0 之后，当前解码器必须能够单独读取所有已发布版本的 Conversation JSONL。载荷演进仍通过各记录的 `payloadVersion` 管理。

未知的未来会话 JSONL 版本被明确拒绝，并且不能输入空会话恢复。部分尾巴可能使用文件记载的日志恢复策略，但未知的配置载荷是有效的不透明记录，可能不会由 `invalid_record="skip"` 处理。

Pi、Claude Code、Codex 等生态系统的格式均视为外部数据。未来的导入器只读访问来源，通过标准写入方输出符合 Conversation JSONL 模式的数据，并记录来源信息和导入诊断。本阶段暂不实现外部导入器，这项职责也不属于 Conversation JSONL 读取器。

## 依赖边界

中性会话核心可能依赖于 `loushang.foundation.json`，但不依赖于 AI 或 Agent。可选的 Agent 会话记录配置可能只依赖于这些 AI/Agent 数据，传输编解码器，并预制请求契约模块：

- `loushang.ai.types`
- `loushang.ai.json_codec`
- `loushang.ai.prepared_request`(纯制备请求值和提交协议值)
- `loushang.agent.types`
- `loushang.agent.json_codec`

也可能依赖于 `loushang.foundation.json` 和中性 Harness 软件包。不得使用导入 AI API，认证，provider/providers，模型注册表或选择软件包，事件流，模型调用或任何 Product。本地纯值的 `ModelSelectionSnapshot` 避免了导入 `loushang.ai.model`，其软件包初始化能负载更广泛的模型基础设施。

AI 和 Agent 决不能依赖 Harness。

## Product 内核

切换之后，Product 保留：

- 目标、领域语言、完成标准、系统提示词、提示词部分、技能及其默认激活；
- 领域普通工具包的工具、选择和激活策略；
- 上下文显要，准确的 compaction/summary 提示词，交付物语义和领域具体会话记录载荷；
- 风险分类，审批默认值，权限策略，Product 命令，设置默认值，资源根目录/约定，UI 和 display/transport 投影；
- 存储根目录，命名，保留，导入验收和 Product index/search 策略。

它不保留常见的消息记录，编解码器，仓库，回放，压缩机制或应用程序消息提交路由的重复。

## 不涉及的范围

此波不执行：

- 第二条会话仓库、回放文件夹、分支关系图或压缩引擎；
- v1/v2 原生迁移或通用历史迁移注册表；
- Pi，Claude Code，Codex 或其他外部导入商；
- 字节保存 JSONL 重写；
- 持久化交付队列、事务日志或事件发包箱；
- 提供商调用、模型发现、认证、凭据或 Product 策略；
- 切换之后的旧 Coding 消息 APIs 或旧传输格式兼容性。
