# Agent 会话记录的生命周期

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-lifecycle-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-lifecycle-boundary.md)（机器辅助翻译）

## 设计目的

`loushang.harness.transcript.lifecycle` 为单份可选的 Agent 会话记录提供可复用的生命周期装配。`AgentTranscriptLifecycle` 负责创建、恢复、分离、分叉和释放 `AgentTranscriptSessionStore`，无须了解 Product 如何选择配置、根目录或恢复策略。

中性 `harness.conversation` 和 `harness.storage` 核心仍为 Agent 和 AI 的独立。此可选 Agent/AI 配置可能使用当前会话 JSONL 会话记录辅助函数，但不会使用导入 Coding 或其他 Product。

## 绑定契约

Product 首先决定其标题元数据，`cwd`，持久化模式，选定 `ConversationStore` 和 `AgentTranscriptProfile`。它通过三个小的价值观提供这些选择：

- `AgentTranscriptLifecycleContext` 搭载了选定的位置，标题，持久化模式以及可选的原生文件路径。持久化非文件存储不提供文件路径。
- `AgentTranscriptRuntimeBinding` 供应一个密封的 `ConversationStore[ConversationHeader, AgentTranscriptRecord]`，它的键，会话记录配置，不透明 Product 绑定和异步处置器。标准以配置为后端的产品也提供规范 Runtime 配置快照和动态选择的压缩端口。现有通用 Product 绑定可省略这些添加字段；AgentProduct 采用后冻结了快照和旧 Session 装配路径使用的同样 default/custom 压缩选择的明显旧版。
- `AgentTranscriptLifecycleSession` 返回绑定的会话记录，标准标签索引，并在会话的持续时间内返回 Product 绑定。

运行时绑定器是唯一的 Product 回调。它可以绑定标准原生文件提供方、内存、SQL、Redis 或其他符合契约的提供方。生命周期组件既不选择也不实现提供方，构造完成后不得改动已选定的绑定。

`default_jsonl_session_file()` 只是会话 JSONL 文件名的辅助函数。Coding 调用在选择其原生文件策略后；数据库或 Redis Product 不为调用，可能使用无文件路径的持久化上下文。

## 生命周期语义

当 `create()` 保留初始记录时，通过已绑定的存储将其持久化。创建空的持久化会话时，默认只进行临时初始化，即绑定运行时、构建内存仓库，暂不调用 `ConversationStore.create()`。此时可将管理记录暂存到仓库。收到首条用户 Agent 消息或应用消息时，才调用 Store 的创建操作，以原子方式写入头部、全部暂存记录和触发持久化的消息。若会话记录仍处于临时状态，释放时只需解除绑定，无须删除空的权威记录或索引行。

显式指定 `defer_materialization=False` 时，即使会话记录为空也通过同一 Store 创建。这样 Product 就能在首条消息到达之前发布持久化标识，无须引入第二个权威来源。生命周期上下文规范化父目录并保留选定的文件名，由 Store 强制执行不跟随符号链接的限制。常规路径发现与从显式绑定的来源恢复仍是两种独立操作。

`restore()` 加载一个已经实现的持久化存储，而非持久化则在任何新的记录可以写入之前将快照的当前会话 JSONL 来源还原到选定的已分离的存储中。已分离的因此还原了它的来源文件从未变更。

`fork()` 仅复制选中的祖先路径到新绑定的会话记录。新的会话记录有由 Product 选定的标题元数据和存储标识；复制的记录保留其记录标识。`delete_agent_transcript_jsonl()` 只拥有会话 JSONL 文件删除，拒绝一个路径，即活动会话记录。

如果在获得运行时绑定之后创建或恢复失败，Harness 在宣传错误之前释放绑定。返回的独立生命周期会话释放其根由目录负责的绑定完全一次。同一生命周期会话通过 `root_owned -> graph_constructing -> graph_owned -> disposed` 转移的 AgentProduct 挂载 `harness.session` v2；兼容性处置不再与关系图负责方竞争。失败的处置保留其负责方状态值为重试。关系图从不重建 Store/Profile/Compaction 三体，也不拆分其处置者。提交，队列，重试，压缩任务职责归属和 Product 事件呈现仍然停留在这生命周期边界之外。

## Product 边界

Coding 保留运行时和能力配置解析，标题快照校验，会话根目录和 cwd 策略，persist/default 决策，Product 特有的元数据和索引字段，CLI/TUI 行为，诊断信息以及兼容性 `SessionManager` 外观接口。它通过 `ProductRuntimePlan` 供应绑定；它不会重现生命周期算法，原生已分离的复制行为，分支路径分叉机制或活动文件删除保护。

其他产品可能提供不同的标题，文件名策略，存储和会话记录配置。Product 特有的语义记录仍然留在 Product 的配置或投影中，而不是扩展这个常见的生命周期。
