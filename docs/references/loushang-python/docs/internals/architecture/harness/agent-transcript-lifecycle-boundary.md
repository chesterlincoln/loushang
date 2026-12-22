# Agent 会话记录的生命周期

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-lifecycle-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-lifecycle-boundary.md)（机器辅助翻译）

## 设计目的

`loushang.harness.transcript.lifecycle` 拥有一个可选 Agent 会话记录的可重复使用的生命周期组装。`AgentTranscriptLifecycle` 创建，还原，解析，叉，并处置一个 `AgentTranscriptSessionStore`，而不知道一个 Product 的配置选择，根目录选择或恢复策略。

中性 `harness.conversation` 和 `harness.storage` 核心仍为 Agent 和 AI 的独立。此可选 Agent/AI 配置可能使用当前会话 JSONL 会话记录辅助函数，但不会使用导入 Coding 或其他 Product。

## 绑定契约

Product 首先决定其标题元数据，`cwd`，持久化模式，选定 `ConversationStore` 和 `AgentTranscriptProfile`。它通过三个小的价值观提供这些选择：

- `AgentTranscriptLifecycleContext` 搭载了选定的位置，标题，持久化模式以及可选的原生文件路径。持久化非文件存储不提供文件路径。
- `AgentTranscriptRuntimeBinding` 供应一个密封的 `ConversationStore[ConversationHeader, AgentTranscriptRecord]`，它的键，会话记录配置，不透明 Product 绑定和异步处置器。标准以配置为后端的产品也提供规范 Runtime 配置快照和动态选择的压缩端口。现有通用 Product 绑定可省略这些添加字段；AgentProduct 采用后冻结了快照和旧 Session 装配路径使用的同样 default/custom 压缩选择的明显旧版。
- `AgentTranscriptLifecycleSession` 返回绑定的会话记录，标准标签索引，并在会话的持续时间内返回 Product 绑定。

运行时绑定器是唯一的 Product 回调型机车。它可能绑定标准原生文件提供商，内存，SQL，Redis 或者另一个符合提供商的。生命周期既不选择也不执行这些提供方，在建造后它从不选择变更所选择的绑定。

`default_jsonl_session_file()` 只是会话 JSONL 文件名的辅助函数。Coding 调用在选择其原生文件策略后；数据库或 Redis Product 不为调用，可能使用无文件路径的持久化上下文。

## 生命周期语义

`create()`，保留首字母记录，通过绑定的存储使它们长期存在。一个持久化空创建是默认的临时的：它将运行时绑定起来，并在不调用 `ConversationStore.create()` 的情况下构建内存中仓库。行政记录可以在该仓库中进行。第一个用户 Agent 消息或应用程序消息以原子方式调用存储与标题一起创建，全部是阶段记录以及实现消息。处置一个仍然暂时性的会话记录只释放其绑定，所以不存在空的决定权或索引行可以删除。

显式 `defer_materialization=False` 转而通过相同的存储产生甚至一个空的会话记录。因此，产品可以在第一个消息之前发布一个持久化标识，而不引入第二个决定权。生命周期上下文号机车在保留所选的文件叶的同时，将父级目录进行配位，将无尾强制执行留给存储。普通路径发现和明确约束的来源恢复仍然截然不同。

`restore()` 加载一个已经实现的持久化存储，而非持久化则在任何新的记录可以写入之前将快照的当前会话 JSONL 来源还原到选定的已分离的存储中。已分离的因此还原了它的来源文件从未变更。

`fork()` 仅复制选中的祖先路径到新绑定的会话记录。新的会话记录有由 Product 选定的标题元数据和存储标识；复制的记录保留其记录标识。`delete_agent_transcript_jsonl()` 只拥有会话 JSONL 文件删除，拒绝一个路径，即活动会话记录。

如果在获得运行时绑定之后创建或恢复失败，Harness 在宣传错误之前释放绑定。返回的独立生命周期会话释放其根由目录负责的绑定完全一次。同一生命周期会话通过 `root_owned -> graph_constructing -> graph_owned -> disposed` 转移的 AgentProduct 挂载 `harness.session` v2；兼容性处置不再与关系图负责方竞争。失败的处置保留其负责方状态值为重试。关系图从不重建 Store/Profile/Compaction 三体，也不拆分其处置者。提交，队列，重试，压缩任务职责归属和 Product 事件呈现仍然停留在这生命周期边界之外。

## Product 边界

Coding 保留运行时和能力配置解析，标题快照校验，会话根目录和 cwd 策略，persist/default 决策，Product 特有的元数据和索引字段，CLI/TUI 行为，诊断信息以及兼容性 `SessionManager` 外观接口。它通过 `ProductRuntimePlan` 供应绑定；它不会重现生命周期算法，原生已分离的复制行为，分支路径叉机制或活动文件删除保护。

其他产品可能提供不同的标题，文件名策略，存储和会话记录配置。Product 特有的语义记录仍然留在 Product 的配置或投影中，而不是扩展这个常见的生命周期。
