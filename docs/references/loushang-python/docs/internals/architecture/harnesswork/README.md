# Loushang HarnessWork Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harnesswork/README.md)

## Definition

[Work 事实留存与重放](key-designs/fact-retention-replay.md)和 [Transcript 引用](key-designs/transcript-references.md)规定事实记录与共享边界，见 [ARD-019](../decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md)。

通用 Goal 控制归入 `harnesswork.goal`，Product 保留领域策略与装配；
其身份、要求版本、状态、批次关联、通用记录/reducer 和完成提交检查为共享职责，
具体方法准备、业务真值、存储根及 Session 资源 owner 仍属于 Product。
[Goal 环境与子组件](goal/README.md)明确内部保留 Controller 和记录组件，Codec/Reducer
属于记录组件内部，外围按真实职责适配。

依赖保持单向：可选 Goal 使用原 Work，Work 不依赖 Goal，基础 Harness 不依赖
HarnessWork。Goal 共享代码不 import Coding/Method 或 Harness 私有 I/O；物理
存储适配复用原机制并由 Product 注入。它不新增 Work 引擎、消息队列或默认调度器。

可选的 `integrations.goal_store` 适配器复用 Journal 提供的写入与存储接口。Product 负责注入和关闭存储，Goal 核心不依赖物理后端。

HarnessWork 是 Harness 的可选持久履约扩展。它负责把一个已接受业务意图推进到可判定、
可查询、可回放的终局，同时复用 Harness 的执行 scope、工具、审批、取消和 presentation
机制。它不是每个 turn、tool call、agent invocation 或进程内 task 的别名。

## 职责边界

`loushang.harnesswork` 负责 Work 类型、运行、日志、投影和 Session 集成。`loushang.work` 仅用于兼容转发。Product 将 Method 的计划绑定到具体 Work，选择存储位置、留存策略及呈现方式。Method 可以复用 Harness 的资源与前置信息解析接口，核心不依赖 HarnessWork。

## Package And Dependency Topology

```text
Product / App composition root
  ├── loushang.harness
  ├── loushang.harnesswork       (optional -> harness)
  ├── loushang.harnesstui        (optional -> harness)
  ├── loushang.method            (optional, standalone definitions)
  └── loushang.ontology          (optional, standalone semantics)
```

允许的目标依赖：

```text
harnesswork -> harness public contracts
harnesstui  -> harness public presentation/runtime contracts

Product method-work adapter
  -> method + harnesswork + Product binding

Product ontology-work adapter (future)
  -> ontology + harnesswork

Product composition
  -> 选择并组装上述可选组件
```

禁止的依赖：

```text
harness     -/-> harnesswork / method / ontology / Product
harnesswork -/-> method / ontology / Coding / Channel / Harnesstui / TUI / Agent / AI / Product
method core -/-> harnesswork
ontology core -/-> harness / harnesswork
harnesstui  -/-> method / ontology domain types
```

物理目录不是判断边界的充分条件。只有同时需要领域包与 HarnessWork 类型的代码，才能进入
领域包的 `integrations.harnesswork`；不能把跨层代码塞进 HarnessWork core。

## Ownership

| Owner | Owns | Does not own |
| --- | --- | --- |
| Harness | execution scope、tool/capability、approval mechanics、policy enforcement、interrupt、sandbox、runtime/presentation event envelope | Work admission、业务终局、Method/Ontology 语义 |
| HarnessWork | operation admission、run/plan/step lifecycle、journal mechanics、replay、WorkHandle、cancel/settle、artifact/evidence refs、handler registry | 领域 payload、方法定义、ontology action、产品 policy/default/UI、storage root/provider/retention policy |
| Method | method resource、selection、compile、tailoring、MethodPlan | Work persistence、工具执行、业务终局 |
| Ontology | schema/fact/query/decision/action/outcome 语义，ActionPlan/MutationPlan | Work lifecycle、审批队列、tool/sandbox 实现 |
| Product | 用户意图、领域 payload、capability binding、具体 artifact、错误解释、最终 UI | 通用 Work/Harness 机制 |
| Harnesstui | 中立运行/Work presentation 的终端交互 | Work authority、领域状态解释 |

[ARD-019](../decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md) 规定 HarnessWork 提供通用记录、映射、确认和读取机制，Product 选择场景策略并绑定资源。

## Core Model

Work 核心对象如下。

```text
WorkOperation       已接受边界之前的不可变业务命令，operation_id 是幂等键
WorkRunSpec         一次运行的冻结输入与可选固定 step spec
WorkRun             权威运行聚合根及业务终态
WorkPlanRun         run 内 plan 的 read model
WorkStepRun         step occurrence 的 read model
WorkEventFact       handler 可发布的非生命周期事实
WorkEvent           已相关、排序和持久化的权威事件
ArtifactRef         产品产物的轻量引用
WorkOutcome         结构化业务结果（target）
InvocationRef       与 tool/agent/host invocation 的相关引用（target）
```

以下是访问接口的设计目标，使用时需核对具体版本的可用性。

```text
WorkRef             可序列化的稳定引用
WorkSnapshot        actor/policy-safe 的只读运行投影
WorkEventView       actor/policy-safe 的公开事件投影
WorkHandle          绑定 WorkRef 与 authenticated client 的便利句柄
WorkSubmission      admission receipt；wire 上返回引用而不是 live handle
WorkResultRecord    持久化 typed result/error/reconciliation 的 target 记录
```

`WorkHandle` 不是聚合根、数据库记录或 bearer token。它不缓存权威状态，每次查询或控制都
通过 authenticated `HarnessWorkClient`，principal 来自服务端 transport/session binding，
不能由调用参数伪造。HarnessWork 在读取、订阅和控制入口重新执行 scope/policy projection。

## WorkHandle Contract

SDK 语义示例

```python
class WorkHandle:
    ref: WorkRef
    client: AuthenticatedHarnessWorkClient

    async def snapshot(self) -> WorkSnapshot: ...
    async def events(self, *, after: EventPosition | None = None) -> AsyncIterator[WorkEventView]: ...
    async def wait(self) -> WorkSnapshot: ...
    async def request_cancel(self, *, reason: str) -> CancelReceipt: ...
```

约束：

- wire/API/MCP 返回 `WorkSubmission` 或 `WorkRef`，authenticated SDK client 才构造 live
  handle；
- `submit()` 返回只表示 operation 已被接受，不表示已经成功履约；
- `wait()` 是纯观察操作；调用者 timeout、断连或取消本地 await 只 detach waiter，不能取消
  Work。只有授权后的 `request_cancel()` 可以请求改变 Work；
- cancel 是请求，不保证外部 effect 可以撤销；
- approval 不做成无 actor 的 `handle.approve()`，必须经过带 actor、policy 和审计上下文的
  approval command；
- 公共订阅只返回 `WorkEventView`；包含原始 opaque payload 的 `WorkEvent` 只通过受限
  diagnostics port 访问。长连接在授权变更时必须重新投影、拒绝或终止；
- 第一版 WorkHandle 不承诺 `result[T]`。只有 `WorkResultRecord`、codec owner、handler/version
  mismatch、失败/取消/orphan 行为和 restart hydration 测试明确后，才增加 typed result。

## Lifecycle And Invariants

第一阶段原样保留当前权威状态机：

```text
accepted -> running -> completed
                    -> failed
           running -> cancelling -> cancelled
                                 -> failed
```

等待审批、等待输入、重试调用和 reconciliation 初期作为 blocking reason / fact / read
projection 表达，不立即扩张权威状态枚举。只有它们需要独立 admission、查询或恢复规则时，
再通过单独 ARD 修改状态机。

每个 WorkRun 必须继续满足：

1. operation log entry 的 sequence 为 `0`，后续事件严格递增；
2. HarnessWork Runtime 是 run/plan/step lifecycle event 的唯一发布者；
3. handler 只能发布非生命周期 `WorkEventFact`；
4. step terminal 先于 plan terminal，plan terminal 先于 run terminal；
5. terminal event 恰好一个并且最后出现；
6. terminal 后禁止追加事实或生命周期事件；
7. cancel、tool、agent invocation、approval wait 和 task 必须 settle/dispose 一次；只有全部
   Work-scoped responsibility 已完成、取消或被 fencing 后，才能发布 `WorkRunCancelled`；
8. run-level retry 不重开已终态 run，而是创建带 `retry_of` 的新 operation/run；
9. 已记录的 idempotency、external-effect evidence 和 commit/reconciliation 状态必须可回放；
   Phase 1 允许崩溃窗口产生 `effect_outcome=unknown`，并要求 reconciliation，不能声称未知
   external effect 已有证据；
10. handler 终态不能由一次 tool、turn 或 agent invocation 的完成自动推断。

`settled` 仍是“没有在途责任可能改变结论”的内部截点，不成为第四个公开终态。

当前实现在 cancellation unsupported/timeout 等路径上仍可能乐观地产生 cancelled；这是
已知实现缺口。目标归约规则是：`settled` 才能 cancelled；无法证明 settle 时保持
`cancelling`，或者 failed 并先记录 `reconciliation_required`。并发 cancel、正常完成与迟到
callback 必须通过 revision/terminal CAS 选出唯一胜者；多个 cancel 调用者共享同一
cancel receipt/outcome，不能重复驱动底层取消。

两类 retry 必须分开：同一 Work 内的 tool/invocation attempt retry 使用独立 attempt ID 和
effect idempotency key；已终态业务 Work 的重新履约必须重新 admission，创建带 `retry_of`
的新 operation/run。不得用 invocation retry 暗中重开业务终态。

approval wait 至少持久化 approval ref、request fact、resolution fact 和 pending projection。
Work cancel 必须单次 settle pending wait；terminal 后的迟到或重复 approval 只能得到幂等
结果或结构化拒绝，不能追加事件。第一阶段崩溃后仍只能投影 orphan，不根据 approval fact
自动恢复执行。

## Work Is Not A Harness Invocation

HarnessWork 必须保留不同层级的身份：

```text
WorkRun                    durable business enactment
  ├── zero or more tool calls
  ├── zero or more host/agent turns
  ├── zero or more subagent incarnations
  └── zero or more external effects
```

- `WorkHandle`：可重建、面向 durable Work；
- `SubagentRunHandle`：当前实现中的进程内 agent incarnation 和多轮运行载体；
- tool call handle/task：一次底层执行尝试；
- Session/turn：交互和模型运行边界。

一个 Work 可以跨多个 session/turn/invocation。HarnessWork 通过 `InvocationRef`、correlation
ID 和 evidence 关联这些对象，但不把它们提升为 Work 生命周期。除非出现至少两个真实的
非 agent executor 需要统一 run abstraction，否则不新增泛化的 `HarnessRun`。

`InvocationRef` 只表示相关，不授予 abort/close 权限。`SubagentRunHandle` 当前是
session-owned，父 Work 取消不得直接关闭仍可投递或被共享的 agent handle；HarnessWork 只能
通过 Product execution binding 请求 settle 当前 Work-scoped round/invocation。递归 close、
incarnation dispose 和父子 agent ownership 继续属于 MultiAgent Control。

## Handler And Integration Model

Phase 1 原样保留当前已经验证的 split protocols，不提前合并成一个包含 capability、approval、
cancel 和 typed result 的总 Handler：

```python
class WorkExecutionContext(Protocol):
    run_id: str
    step_id: str | None

    def publish(self, fact: WorkEventFact) -> WorkEvent: ...

class WorkDomainExecutor(Protocol):
    async def execute(
        self,
        operation: WorkOperation,
        context: WorkExecutionContext,
    ) -> object: ...

class WorkDomainCancellation(Protocol):
    async def cancel_and_wait(
        self,
        operation: WorkOperation,
        context: WorkExecutionContext,
    ) -> WorkCancellationOutcome: ...

class WorkExecutionBinding:
    executor: WorkDomainExecutor
    cancellation: WorkDomainCancellation | None
```

composition root 或 Product adapter 通过 `WorkDomainExecutionResolver` 为一次已接受 operation
冻结 binding。所需 Harness execution scope、capability 和 approval ports 注入具体 executor，
不塞入 Work context，也不由 HarnessWork 发明尚不存在的公共 Harness 协议。Product 继续选择
journal backend、storage root 和 retention policy；HarnessWork 只提供 journal mechanics。

只有 handler registry、typed result 或 checkpoint/resume 出现真实 fixture 后才逐项扩展
协议。typed result 需要一个明确的 terminal envelope，例如
`WorkExecutionOutcome[T]`，同时携带 terminal disposition、result/error ref 和
reconciliation requirement；external effect 成功而业务 commit 失败时，必须先持久化
result/evidence/reconciliation fact，再发布 failed terminal。后续 repair 是关联的新 Work，
不得越过 terminal-last 向旧 run 续写。

注册示例：

```text
kind                     adapter owner
---------------------------------------------------------
coding.turn              Coding Product adapter
product.method_run       Product Method-to-Work adapter
ontology.action          Product ontology-work adapter (future)
ontology.outcome.observe Product ontology-work adapter (future)
projection.rebuild       owning subsystem integration
```

HarnessWork 不 import 注册者。composition root 构造 resolver/registry 并注入 Runtime。

## Method Integration

`MethodPlan` 仍是定义，不是运行：

```text
Method resource
  -> select / compile / tailor
  -> MethodPlan
  -> optional structural projection
  -> Product work preparer and execution binding
  -> WorkRunSpec / run-bound WorkPlanSpec
  -> HarnessWork Runtime
  -> WorkHandle
```

Method 的可选 HarnessWork helper 最多拥有无损、产品中立的结构投影：

- MethodPlan 到 run-bound Work plan 的冻结映射；
- Method step identity 与定义侧 expected artifact/acceptance criteria 的保留。

最终 capability、具体 artifact acceptance、operation payload、错误策略和执行 handler 仍由
Product work preparer/executor 拥有。Method helper 不能自行注册一个绕过 Product binding 的
通用 `method.run` handler。Method core 不 import HarnessWork；没有 HarnessWork 时，它仍可在
当前 Harness resource 基础上加载、选择、编译和静态验证，但不能声称已经真实履约。

## Harness, HarnessWork And Harnesstui

HarnessWork 复用 Harness 的：

- capability composition 和 execution scope；
- tool execution、effects 和 sandbox；
- policy/approval mechanics；
- cancellation/interrupt primitives；
- runtime event envelope、diagnostics 和 presentation projection seams。

HarnessWork 自己拥有：

- Work admission 和 idempotency；
- Work lifecycle 与 terminal authority；
- journal、query、subscribe、replay；
- WorkHandle/WorkSnapshot；
- handler resolution；
- Work artifact/evidence correlation。

Harnesstui 只消费中立 presentation projection，例如：

```text
Work waiting for approval -> approval_required presentation
Work retrying              -> progress/status presentation
Work completed             -> result_available presentation
```

Harnesstui 不读取 Method/Ontology payload，也不拥有 Work 状态机。

## Optional Composition Matrix

| Harness | HarnessWork | Method | Ontology | 合法能力 |
| --- | --- | --- | --- | --- |
| yes | no | no | no | 普通 session、agent、tool、approval、capability execution |
| yes | yes | no | no | 通用 durable operations 和 Product handler |
| yes | no | yes | no | Method authoring/compile/static validation；不形成真实 Work |
| no | no | no | yes | Ontology schema/fact/query/decision 和受限 inline Action |
| yes | yes | yes | no | Method-guided durable enactment |
| yes | yes | no | yes | durable ontology Action/Outcome observation |
| yes | yes | yes | yes | Method + Decision + Action + Work + Tool + Outcome 闭环 |

HarnessWork 不支持脱离 Harness 独立安装；这正是取消独立 Work 包后的所有权选择。如果未来
出现不允许依赖 Harness、但又需要相同 durable Work runtime 的第二执行底座，应重新评估
是否提取更低层 kernel，而不是预先保留两个 runtime。

## Persistence And Recovery

HarnessWork 通过 Memory 或 JSONL 事件日志提供顺序记录、查询、订阅、重放和投影。启动时将未完成的历史运行标记为 `orphaned`。持久化保证运行事实可回放。进程中断后，界面和 API 必须明确显示孤立或需要核对的状态，不能将回放报告为执行已自动恢复。

## Non-Goals

- 不让每个 Agent turn 或 ToolCall 自动成为 Work；
- 不把 HarnessWork 做成通用 BPMN/DAG workflow engine；
- 不把 Method 或 Ontology 类型移入 HarnessWork；
- 不让 WorkHandle 代替授权、审批或 Action commit；
- 不把可回放日志等同于跨进程自动恢复；
- 不在本设计中确定数据库、队列或分布式调度技术；
- 包装层不得改变业务终态或旧日志语义。
