# 对话持久化设计

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/conversation-persistence-refactor.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/conversation-persistence-refactor.md)（机器辅助翻译）

## 决策摘要

目标为依赖图，而不是三个可互换的存储层：

```text
harnesswork.event_log ─────────────────────> journal
conversation.jsonl_codec / stores.file ──> journal
transcript ─────────────────────────> conversation
transcript.jsonl_file ─────────────> journal
harness.session / Product runtime ────────> transcript
CLI / TUI ────────────────────────────────> Product operations
```

`transcript` 也可能构成原生日志编解码器和文件布局工厂，但不能绕过 `ConversationStore` 为权威写法。

职责归属最短的有用语句是：

```text
journal
  I safely append, load, and rewrite typed JSONL. I do not know record meaning.

conversation
  I know conversation envelopes, branches, revisions, storage ports, and
  rebuildable discovery/index mechanics. I do not know AgentMessage.

transcript
  I know Agent payload codecs, replay, commit coordination, and Agent session
  summaries. I do not define another durable-store protocol.

harness.session / Product runtime
  I choose and bind providers, project Product events, prepare resume
  candidates, and atomically replace the active session.

CLI / TUI
  I turn user input into Product operations and present their results. I do
  not load snapshots or choose storage providers directly.
```

## 软件包职责归属

### `loushang.harness.journal`

`journal` 只拥有物理，模式参数化的 JSONL 机制：

- 附加、装填和重写；
- 文件加锁、原子替换、刷新缓冲区和 `fsync`；
- 页眉和记录编解码器协议；
- 格式、耐久性和负载策略；
- 物理的诊断信息，如变形的行和截断的尾巴。

它不能拥有：

- 会话记录，父级链接，分支，树或增量；
- 会话键，快照，修订版本或比较和扫描；
- 会话发现或产品搜索字段；
- Agent 消息、回放、压缩或恢复行为；
- 一个通用的 JSON 快照指数，仅仅因为其实现使用文件。

`journal` 仍为独立，因为超过一个领域适配器需要同样的物理原始。例如，Work 拥有自己的 `EventLogBackend` 契约，其 JSONL 适配器可能使用 `journal` 而不共享会话模式或存储契约。

### `loushang.harness.conversation`

`conversation` 拥有中性会话领域：

- `ConversationHeader`，`ConversationRecord`，不透明载荷，树节点和分支增量；
- 分支校验，活性路径，子项，树，最低常见的祖先，叉，增量和折叠；
- 原生会话消息封装编解码器和载荷编解码器路由；
- 单内存中 `ConversationRepository`；
- `ConversationStore`，其 key/snapshot/receipt 类型，比较和扫描语义和存储错误；
- 文件和内存存储适配器；
- 后端 -- -- 中性计数和负载描述符；
- 可重建的投影索引契约和本地引用适配器；
- replay/folder 和投影器端口。

不得使用导入 Agent，AI，Coding，Work，Method，Product 或 TUI 类型。

### `loushang.harness.transcript`

`transcript` 是 Agent 特有的配置和应用程序层：

- Agent 会话记录载荷型和编解码器型；
- 映射介于会话记录和 `AgentMessage` 之间；
- Agent 回放和 model/thinking 状态的恢复；
- 提交协调乘以仓库 + `ConversationStore`；
- Agent 特有的 `AgentTranscriptSummary` 投影和搜索语义；
- 原生文件布局和编解码器装配；
- 需要 Agent 含义的会话记录 import/export 和迁移；
- 会话工厂，被动会话记录资源生命周期，压缩集成和交互辅助函数。

它没有第二个持久化协议或第二个权威写入方。`AgentTranscriptSessionStore` 和 `AgentTranscriptFileStore` 等名称目前模糊了边界，应该在迁移期间以应用程序或装配导向名称替换。

Agent 特有的目录仍然有效：`conversation` 可以列举会话来源和宿主一个通用的投影索引，但它不能得出 Agent 标题，预览，消息计数，模型字段或 Agent 搜索文本。Agent 目录因此拥有投影和查询词汇，而非物理发现，Product/project 标识或持久化会话记录存储。

`transcript` 不得导入 `harness.session`，CLI，TUI 或者一个具体产品。它的提交层返回一个回执加中性 Agent 会话记录数据；它不发布 Product 事件或替换活动 Product 会话。

### Harness Session 与 Product Runtime

session/Product 层拥有：

- 选定和注册的 `ConversationStore` 提供方；
- 存储根目录，项目标识，worktree/repository 标识，保留和最终文件名策略；
- (a) 当前目录和交叉工作树恢复作用域；
- 资源，策略，信任，扩展以及运行时在恢复之后的绑定重排；
- 活跃会话切换时的加锁、等待静止、指针交换与资源释放；
- Product 事件投影和最佳指数刷新调度；
- 决策将继续存在，重新启用初始化或为属于另一个上下文项目的会话重新启用。

Agent 原生配置可以提供默认文件名常规和纯布局工厂。Product 选择了根目录，并可能推翻该约定。

### CLI 与 TUI

CLI 和 TUI 自有旗，`/resume`，选择器交互，诊断信息措辞和呈现。它们构造 `ResumeRequest` 值并引用 Product 操作。它们不持有存储，加载一个快照，解释 Agent 记录或执行活动会话互换。

恢复不是存储的原始词。它在会话和 Agent 会话记录层上方是 Product 编排。

## 仓库与存储模型

### 单一内存仓库

目标有一个规范 `ConversationRepository`。当前的 `TranscriptRepository` 实现和授权 `ConversationRepository` 被合并到这个名称下。

其目标职责是：

- 从 `ConversationSnapshot` 构造状态；
- 验证和生产候选项附件；
- 显示头部、修订版本、记录、活动路径、分支、树、增量和折叠操作；
- 创建叉形内存中状态；
- 返回新的仓库状态或候选项记录，而不做 I/O。

其目标 API 应类似于：

```python
repository = ConversationRepository.from_snapshot(snapshot)
candidate = repository.with_appended(records)
```

最终仓库不得：

- 接受 `JsonlJournal`；
- 曝光 `load(journal)`，`rewrite()` 或直接持久化附加方法；
- 拥有 `path`、`source_path`、文件锁或编解码器工厂；
- 暴露出一个 `.transcript` 内逃舱门；
- 变更在持久化比较和泳成功前接受了状态。

在结构迁移期间，旧的持久化接口可能暂时停留在私有兼容性适配器之后。当权威写入路径被聚合时它会被移除。

### 一个权威存储端口

`ConversationStore` 拥有持久化快照和修订版本语义。目标保留当前单记录附件模型，并使负载诊断信息部分契约：

```python
@dataclass(frozen=True)
class ConversationLoadResult:
    snapshot: ConversationSnapshot
    diagnostics: tuple[ConversationLoadDiagnostic, ...]

@dataclass(frozen=True)
class ConversationHead:
    key: ConversationKey
    revision: int
    updated_at: datetime

@dataclass(frozen=True)
class ConversationPage:
    heads: tuple[ConversationHead, ...]
    next_cursor: str | None

@dataclass(frozen=True)
class ConversationCommitResult:
    receipt: CommitReceipt
    diagnostics: tuple[ConversationLoadDiagnostic, ...] = ()

class ConversationStore(Protocol):
    async def create(
        self,
        key: ConversationKey,
        header: ConversationHeader,
        initial_records: Sequence[ConversationRecord] = (),
        *,
        operation_id: str,
    ) -> ConversationSnapshot: ...

    async def load(
        self,
        key: ConversationKey,
        *,
        policy: ConversationLoadPolicy,
    ) -> ConversationLoadResult: ...

    async def append(
        self,
        key: ConversationKey,
        record: ConversationRecord,
        *,
        expected_revision: int,
        operation_id: str,
    ) -> ConversationCommitResult: ...

    async def delete(
        self,
        key: ConversationKey,
        *,
        expected_revision: int,
        operation_id: str,
    ) -> DeletionReceipt: ...

    async def scan_page(
        self,
        namespace: str,
        *,
        cursor: str | None = None,
        limit: int = 100,
    ) -> ConversationPage: ...
```

契约拥有：

- `ConversationKey`；
- `ConversationSnapshot`；
- `ConversationLoadResult` 和负载策略；
- `CommitReceipt`、`ConversationCommitResult`和 `DeletionReceipt`；
- 没有发现、已经存在、冲突、腐败和无支持的操作错误；
- 比较和-wap 行为和修订版本的含义。

修订版本是持久化会话记录的计数。空创建有修订版本 `0`；具有初始记录的原子创建器为修订版本 `len(initial_records)`；一个成功的单附件递增一个。`create` 使头部和每个初始记录以原子方式可见，因此叉和导入不能离开一个部分创建的目标。

`ConversationHead.updated_at` 来源于权威会话内容：最后一个持久化记录's `created_at`或为空的会话的页眉的 `created_at`。这不是文件系统 `mtime`，所以复制一个文件不会是变更最关闭会话命令。

`operation_id` 在重试之间是稳定的，通常来源于不可变记录 id。提供商或者在无法分辨持久化提交是否发生时，会使其变质或者提出 `StoreCommitOutcomeUnknown`。调用方在重试前由 operation/record id 重新装入并调节。它不能盲目重复丢失的响应后的一个附件。原生适配器使用现有的记录 id，并添加无 JSONL 字段。

创建和删除也是幂等的操作。重复相同的操作标识，相同的请求返回原始结果；为不同的内容重用它是一个标识冲突。删除是修订版本有条件的，所以过期保留扫描不能删除随后更新的会话。它的回执记录是被删除的修订版本和操作标识。

`load` 总是只读。策略区分了检查兼容性，恢复安全性以及可写入提示性校验，但没有策略默修或迁移一个来源。文件附件只可修复明确可回收的部分尾翼，同时持有用于负载的同样独有的锁，CAS，附件和 `fsync`；`ConversationCommitResult.diagnostics` 报告恢复。完全不健全的记录仍然是腐败。

`MemoryConversationStore` 和 `FileConversationStore` 为引用适配器。SQLite，PostgreSQL，对象存储或远程服务提供方可以在不改变仓库或 Agent 会话记录语义的情况下添加。

存储为权威。一个索引，缓存或选择器条目，从来不是证据，一个会话记录提交成功。

### 维护与标识

- 叉和导入对新键使用原子 `ConversationStore.create(..., initial_records=...)`；
- 保留使用 `ConversationStore.delete`；
- 不支持语义在位替换，因为记录计数修订版本不能区分等长快照；
- `ConversationKey` 从未再利用，包括删除后；提供方保留墓碑或等同的持久化标识记录；
- 遗留迁移表示读取遗留来源，验证它，以原子方式创建新的原生键，然后让来源不动；
- 物理维护只有在解码头和记录序列完全相同时才能重写原生文件；它不能表示变更会话的含义或修订版本的含义；
- 导出写了一个非权威衍生的交付物，在权威存储不变量之外。

直接原生写入被静态地允许列表到文件存储及其标识保存物理维护辅助函数。Agent 布局，仓库，目录，Product 和普通的迁移辅助函数可能不能直接调用日志 append/rewrite。现位 `migrate_session_v3_file` 行为型机车退役后作为故意 API 行为变更型机车录制。

### 提交顺序

当前的 `AgentTranscriptSessionStore` 应变为 `AgentTranscriptUnitOfWork`；它拥有绑定的键，修订版本，仓库和单曲的提交锁。现有的 `AgentTranscriptSession` 仍然是该工作单元的 Agent 语义外观接口：

```text
AgentTranscriptUnitOfWork
  1. validates and builds candidate records in ConversationRepository
  2. calls ConversationStore.append(..., expected_revision, operation_id)
  3. accepts the candidate state only after ConversationCommitResult
  4. returns AgentTranscriptCommit(record, receipt, diagnostics)

harness.session / Product runtime
  5. projects Product events
  6. schedules rebuildable catalog-index maintenance
```

回执之后的每件事物都是提交投影后的东西。报告并计划修理事件或索引失败；它不能将一个已经成功的会话记录附加物卷回、模糊或轮次，并输入一个失败的附加物结果。产品需要可靠的事件发布使用一个发包箱而不是一个可谬误的同步回调。

`FileConversationStore` 是唯一的权威原生文件写入方：(简体中文)：

```text
ConversationStore.append
  -> FileConversationStore
  -> JsonlJournal
  -> lock / CAS / append / fsync
```

任何迁移帮助器，Agent 文件放行帮助器，仓库，目录或 Product 会话都不得通过平行路径附加相同的对话 JSONL 会话记录。

## 诊断信息

诊断信息跟随可以解释它们的层：

- `JournalDiagnostic` 描述物理 JSONL load/recovery 事实；
- `ConversationDiagnostic` 描述了无效的父级，重复的记录 ids，周期，缺失的分支叶以及其他会话不变量；
- Agent 和 Product 诊断信息增加解码，回放，绑定和 UX 上下文。

`BranchGraph` 在移动到 `conversation` 后不得返回 `JournalDiagnostic`。

存储载荷总是返回存储契约定义的 `ConversationLoadResult`，从不空快照。物理诊断信息在那个边界被转换为稳定的 `ConversationLoadDiagnostic` 变体。`ConversationRepository.open(load_result)` 然后返回一个包含仓库的 `ConversationOpenResult` 加上分支校验添加的任何语义诊断信息。Agent 和 Product 层可能装饰该结果，但他们不必重新打开来源来回收诊断信息。

```python
@dataclass(frozen=True)
class ConversationOpenResult:
    repository: ConversationRepository
    diagnostics: tuple[
        ConversationLoadDiagnostic | ConversationDiagnostic,
        ...,
    ]
```

严格的腐败是异常。兼容的恢复与诊断信息是成功的结果。保存代码，严重程度，路径，行，细节和恢复模式每个诊断。

## 发现、目录、与索引

这三个概念不同：

| 概念 | 权限 | 职责 |
| --- | --- | --- |
| 存储提供商 | 权威 | 假设、创建、装入、附加、删除和比较修订版本 |
| 联邦目录 | 决定权保留读取模型 | 一个或多个绑定提供方的条目项目 |
| 投影索引 | 可重建 | 加速摘要、过滤、排序和搜索 |

### 绑定提供商的发现机制

目录决不能通过递归扫描 `.jsonl` 文件来发现未来的数据库备份的会话。它消耗了同一绑定的 Sore 提供商的 `scan` 和 `load` 能力，它们将接收一个后继的附加。没有第二个目录 `load` 路径。

```python
@dataclass(frozen=True)
class ConversationLocator:
    provider_id: str
    key: ConversationKey

@dataclass(frozen=True)
class ConversationDescriptor:
    locator: ConversationLocator
    source_revision: int
    updated_at: datetime

@dataclass(frozen=True)
class ConversationProviderBinding:
    provider_id: str
    store: ConversationStore

@dataclass(frozen=True)
class ProductConversationProviderRegistration:
    provider: ConversationProviderBinding
    project: ProjectIdentity
    repository: RepositoryIdentity | None
    worktree: WorktreeIdentity | None
    trust_domain: str
    lifecycle: Literal["persistent", "process", "request"]
```

`ConversationProviderBinding` 是中性的，可以在不导入 Product 型的情况下被 Agent 目录消耗。`ProductConversationProviderRegistration` 为 Product 负责，并增加了作用域，信任和提供商生命周期策略。Product 注册表使用提供商 id 稳定在进程之间；重命名保留一个别名，直到 locators/index 行迁移为止。联邦目录将每个存储结果与该 ID 包裹在一起；恢复将定位器解回准确的存储，并验证 Product 注册。两个提供方可能包含相同的 `ConversationKey` 而不发生碰撞，因为定位器包括提供商标识。

Provider 内部路径，数据库行代号，服务代号留在提供商内部。一个明确的外部路径在成为定位器之前，由 Product 策略解析为 temporary/read 专用文件提供商绑定或导入操作。没有物理定位器位于 `ConversationRepository` 上。

`scan_page` 是异步，在提供商边界上标注。取消和部分页失败必须可观察。这刻意避免了模棱两可的协议拼写 `async def scan() -> AsyncIterator`；以后选择流式输出的实现将转而声明 `def scan(...) -> AsyncIterator[...]`。

文件提供商加锁，目录扫描，全文件读取，修复，附加和 `fsync` 正在阻断工作，必须在专用 worker/executor 中运行。持久化提交一旦进入其不可取消的关键区段，就会被屏蔽并返回一个回执或 `StoreCommitOutcomeUnknown`。

### 可重建的投影索引

会话拥有中性信封和投影 CRUD；查询语法是通用的，所以 Agent 搜索字段不会漏出：

```python
@dataclass(frozen=True)
class IndexedProjection(Generic[ProjectionT]):
    locator: ConversationLocator
    source_revision: int
    projection: ProjectionT

class ConversationIndex(Protocol[ProjectionT, QueryT]):
    async def upsert(self, item: IndexedProjection[ProjectionT]) -> bool: ...
    async def delete(
        self,
        locator: ConversationLocator,
        *,
        through_revision: int,
    ) -> bool: ...
    async def get(
        self,
        locator: ConversationLocator,
    ) -> IndexedProjection[ProjectionT] | None: ...
    async def query(
        self,
        query: QueryT,
    ) -> Sequence[IndexedProjection[ProjectionT]]: ...
```

`upsert` 拒绝一个较老的修订版本覆盖一个较新的。索引删除通过删除的修订版本保留墓碑，并拒绝延迟上升；存储键不重复使用。完整的重建只有在每次需要的提供商扫描完成后才能以原子方式发布新的代次；部分扫描保留了以前的好代次，并报告每描述符诊断信息。Delete/reconcile 移除鬼行。

Agent 目录型机车提供可序列的 `AgentTranscriptQuery` 型和投影器型机车。现有的基于可调用对象的 `ProjectionQuery` 仍然是进程内的收集工具；这不是 Redis/SQL 协议。选择器选择总是通过权威存储重新装入并验证返回的修订版本。

当前的 JSON 投影指数从 `journal` 中移动出来：它会写一个普通的 JSON 快照并执行发现加速，而不是只执行附件的日志语义。

### 重写策略

Redis 通过默认适用于可重建的会话指数或定界的缓存，而不是唯一完整的会话记录。

合理 Redis 投影字段包括：

- 提供商 id，会话键和来源修订版本；
- Agent 会话记录标题、预览、时间戳、消息计数和模型名称；
- 标签、Agent 状态、持久化头和边框搜索文本；
- TTL-based 选择器或搜索缓存。

Product 可以将一个 `AgentTranscriptSummary` 装饰成单独的 `ProductSessionSummary`，带有项目仓库，工作树，信任和恢复作用域。这些 Product 字段不会变成 Agent 会话记录语义。

全记录，工具输出，交付物，大检查点，会话记录的唯一副本仍留在权威存储中，除非单独设计的 Redis 存储明确定义耐久性，容量，持久化，备份，大值，原子 CAS 和恢复保证。

Redis upserts 使用事务或 Lua 检查，所以旧的修订版本不能替换新的。键是 tenant/Product/provider 命名空间。ACL，传输加密，保留和删除的传播是强制性的部署关切。即使是有边框的搜索文本也可能包含敏感的提示词或代码，因此共享的 Redis 索引是选入的。TTL 到期表示缓存失传，从不会话记录删除或权威不存在。

## Agent Transcript 文件装配

当前的 Agent 会话记录文件模块有有效的 Agent——特定的工作，但其名称应该描述装配而不是第二个存储。

目标 `transcript.jsonl_file` 可能拥有：

- 原生 header/record 编解码器组装；
- 载荷编解码器注册；
- 默认文件名约定和 Agent 产品共用的纯布局辅助函数；
- 创建已配置的 `FileConversationStore`；
- 只读 import/export 和格式识别辅助函数；
- 原生迁移解码需要 Agent 载荷意义，并在新的键下提交结果到原子存储创建。

它不能在 `FileConversationStore.append` 旁边拥有直接的持久化附件路径。

同样，`transcript.session_catalog` 可能拥有：

- 投影从装填的 Agent 会话记录到 `AgentTranscriptSummary`；
- 标题、预览、消息计数、模型、状态和搜索域衍生；
- Agent 特有的过滤器，排位以及宽容的投影策略。

在最终架构中，它必须使用已绑定的存储提供方与 `ConversationIndex`，不能直接扫描文件系统。容错列举操作会记录单条记录或描述符的失败，禁止用部分结果静默替换有效的索引代次。

## 恢复流程

### Current 基线

恢复不是从零开始。当前 Harness/Coding 堆栈已经提供了：

- CLI 解析 `--continue`，`--resume` 和 `--resume <reference>`；
- 通过共享的会话解析和生命周期端口直接恢复；
- 标准会话命令包中的 `/resume <session-id-or-path>`；
- 最近的会话选择和原生在 `AgentTranscriptSessionFactory` 中恢复；
- 文件后置 Agent 会话目录和当前 root/all 根目录查询。

缺失的目标能力主要是交互式选择，感知 project/worktree 分组以及不与原生文件结合的发现。迁移必须保留直接恢复，同时替换其文件特有的查找输入。

### 边界对象

绑定在装入权威头之前无法安全解决。恢复因此使用两个 Product 自主的阶段：

```python
@dataclass(frozen=True)
class ResolvedResumeLocator:
    locator: ConversationLocator
    project_hint: ProjectIdentity | None = None

@dataclass(frozen=True)
class PreparedResumeCandidate:
    locator: ConversationLocator
    load_result: ConversationLoadResult
    repository: ConversationRepository
    agent_state: AgentTranscriptContext
    binding_input: ProductBindingInput
    product_session: ProductTranscriptSession
```

CLI 文本，一个选择器行或者一个明确的路径首先解决到 `ResolvedResumeLocator`。严格的只读载荷验证标题；只有这样，Product 策略才能构造信任的 `binding_input`，解析资源，并准备候选项。两种类型都不是中性持久化状态。

### Runtime 顺序

```text
/resume argument or picker selection
  -> CLI/TUI emits ResumeRequest
  -> Product resolves provider-bound locator
  -> exact provider performs strict read-only load
  -> ConversationRepository opens the load result
  -> Agent profile decodes/replays the durable head
  -> Product resolves resources and prepares candidate binding/session
  -> session lifecycle commits one active-pointer/UI-model swap
  -> old session disposal, events, and index refresh run post-commit
```

活性会话状态转换明确为2-阶段：

1. 准备隔离中的快照、仓库、Agent 回放、资源、绑定和候选项会话定位器；
2. 获取状态转换锁，quiesce 旧的会话，执行所有剩余的可掉落的绑定工作，然后执行一个非抛射活动 - pointer/UI 模型互换作为提交点。

第一个实现拒绝 `/resume`，而一个轮次，审批，会话记录提交或队列变更活动。后期的实现可以提供 wait/cancel，但在互换前必须消耗提交。准备失败释放候选项，并离开当前的会话活动。任何在问答后但在互换前的失败必须处理候选项，解析旧的会话，并恢复 input/queue 验收。活性指针和 UI 模型是一个不可分割的集合——状态任务，而不是两个谬误的写法。互换后，旧会话处置，Product 事件或索引失败成为诊断；它不会使调用方相信恢复失败。

任何将不可回滚的进程 - Global 状态变更的绑定都不具备进程内切换的资格。跨项目恢复使用一个 relaunch/copyable 命令，直到 Product 能够证明事务的准备。

恢复绝不应作为“读取任意 JSONL 并替换消息列表”执行。它将修订版本、完整的分支树、路径到持久化头、profile/version、模型和思考状态、Product 状态和运行时绑定一起恢复。

对于这个无格式的变更迁移，持久化头是最后一个成功附加的会话记录。选择一个没有附件的较老的分支是 ephemeral UI 状态，在进程重新启动后不恢复。坚持选择以后需要单独附加的选择记录或修订版本 CAS 元数据提案；可重建索引绝不是权威。

### CLI 与命令行为

建议语义：

- `--continue`：恢复是默认作用域中最新兼容的会话；
- `--resume`：在 TTY 可用时打开交互选择器，并在非交互模式的引导下失效；
- `--resume <id|name|path>`：决心和恢复直接；
- `/resume`：在活动交互式会话内打开选择器；
- `/resume <id|name|path>`：直接解决和替换。

改变非交互性，参数自由 `--resume` 从其最新会话别名中是故意的 CLI 兼容性变更：`--continue` 仍然是毫不含糊的最新会话命令。

引用解析是确定性：先确认一个明确的路径；其它精确的 id，独有的 id 前缀和独有的名称按此顺序进行尝试。模糊的火柴为错误。已经激实时的定位器是无操作的。外部或遗留格式的路径作为导入提供，从未被恢复准备修复，迁移或重写。

不符合条件的 id/prefix/name 查找仅限于当前的 project/worktree 提供商集。Cross-worktree/project 选择使用选择器或明确稳定的 `provider_id:reference` 修饰剂。Provider 别名使注册表重命名在受控迁移期间可以重新溶解；从未使用隐含的全局搜索。

建议的选择器作用域：

1. 由默认选择的当前 project/worktree；
2. (a) 同一仓库的其他工作树；
3. 所有明确注册的项目。

`ProjectIdentity` 是一个已注册的 Product 项目 id，为未注册的项目回落到规范项目根目录。`RepositoryIdentity` 来源于 Git 常见的目录，而非工作树根目录。`WorktreeIdentity` 将仓库标识与工作树 Git directory/root 结合。非 Git 项目没有仓库汇总。移动或删除的工作树在明确注册表条目更新之前仍然无法使用；规范标识拒绝复制注册。

`--continue` 从未跨越当前的 project/worktree 作用域. “ 最新” 由权威更新时间命令，然后定位为稳定断结。候选项经验证为只读；腐败或不相容的条目被报告，而不是自动修复。报告的是负载竞态，而不是静默地切换到不同的会话。

不要将模型“上目录历史”作为无约束的递归父级扫描。Repository/worktree 标识更稳定，避免了表面的不相关或不信任的会话。路径仍然是明确的逃生舱门。

从另一个项目中恢复一个会话不能静默地保留当前项目的运行时绑定。Product 必须：

- 完全重置初始化目标上下文中的运行时；或
- 提供目标目录中的 relaunch/copyable 命令。

如果进程内 re- 绑定尚未成交，则后者是可以接受的第一个实现。

## 兼容策略

会话型不要进入下层日志软件包，以防止循环依赖。

会话 JSONL 使用一个兼容性面向方向的解码器：

- 新的会话写入 `CURRENT_CONVERSATION_FORMAT_VERSION`；
- 解码器接受通过当前版本从最小支持的版本中释放的每个版本；
- 模式演化是添加剂：新字段是可选的，缺失字段接收默认值，未知的可选字段被忽略；
- 现有字段名称、类型和含义在 1.0 之后不更改；
- 打破载荷变更使用 `payloadVersion` 或一个新的记录 `kind`；
- 外部 JSONL 家族在发现期间被跳过，并且永远不会被重写。

Session v3 是一个单独的前 1.0 格式家族。它不是恢复发现或会话 JSONL 兼容性承诺的一部分。

## 架构不变量

```text
journal             must not import conversation, transcript, or Product
conversation        must not import Agent, AI, Coding, Work, Method, Product, TUI
transcript    may import conversation and compose journal codecs
harness.session /
Product runtime     may import transcript and owns active transitions
CLI / TUI           invokes Product operations and owns presentation only
```

与：

1. 每个权威会话写十字 `ConversationStore`；只有标识保留物理维护才可以在其变更接口之外重写相同的逻辑快照；
2. 每个投影指数都是可支配和可重建的；
3. 仓库包含会话状态，而非物理来源定位器；
4. Agent 目录语义不漏入中性会话；
5. (a) 假定 Redis 不是持久化会话记录来源；
6. 恢复还原一个已准备的，与提供商绑定的 Product 会话，而不仅仅是解码的消息；
7. 纯分支选择保持麻黄，直到一个单独的持久化提案变更，原生格式或存储元数据。
