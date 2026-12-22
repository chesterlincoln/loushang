# 会话能力边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-capability-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-capability-boundary.md)（机器辅助翻译）

## 版本 4 决策

`harness.session` 第 4 版将接口分为七个方面，供五个各有专责的使用方调用。

| 接口分面 | 提供方输入 | 使用方 |
| --- | --- | --- |
| `interaction.side_question` | 由 Product 准入、根组件管理的一个 `LegacySideQuestionBinding` 候选项 | `SessionSideQuestionCapabilityConsumer` |
| `conversation.store` | 现有的、归根组件管理的会话记录生命周期候选项 | `SessionTranscriptCapabilityConsumer` |
| `agent.transcript_profile` | 同一个会话记录生命周期候选项 | `SessionTranscriptCapabilityConsumer` |
| `context.compaction` | 同一个会话记录生命周期候选项及动态选定的机制 | `SessionTranscriptCapabilityConsumer` |
| `resource.composition` | 一份已声明的 `harness.resources` 依赖视图 | `SessionResourceCompositionCapabilityConsumer` |
| `workspace.tool_operations` | 一份可选且已声明的 `harness.workspace` 依赖视图 | `SessionWorkspaceToolCapabilityConsumer` |
| `workspace.process_launch` | 同一份可选的 Workspace 依赖视图 | `SessionWorkspaceProcessCapabilityConsumer` |

Product 构造根目录解决了侧题工厂，并绑定了会话记录 Store/Profile/Compaction 三体一次，在 AgentProduct 关系图构造之前。组合 Session Provider 构造时既不是第二个 Runtime 配置绑定器，也不是另一个存储。它通过这些状态转移双焦候选项：

```text
root_owned -> graph_constructing -> graph_owned -> disposed
```

校验或建构失败恢复 `root_owned`。关系图宽度或节点再利用从未 Provider 工厂的调用，因此被否决的候选项仍然为根目录负责，由建造根目录处理。发布之后，只有关系图 Provider 处置者可以进行释放处理。一个失败的处置者保留了相同的负责方状态，因此现有的关系图停用重试可以再次尝试。

选定的侧题工厂仅与 Provider 构造内部的实时 Product Session 绑定。绑定回调是狭义的带类型的端口；它不是 Provider 指纹，关系图快照，诊断信息或运行时投影的一部分。指纹只包含规范聚焦配置快照，Capability/provider 版本，并经过编辑作用域标识。

使用方在每架 `ask`，`cancel` 和职责归属查询上重新验证其 `CapabilityFacetSet` 租约。它永远不会返回原始的协调器或选中的 Provider。Session 关闭在关系图停用前取消并加入一个活动请求；Provider 处置重复说，操作在释放配置绑定之前是一手的。

三个会话记录方面有意共享一个面实现和一个处置器，因为 `AgentTranscriptProfileRuntime.bind_lifecycle()` 将它们绑为一个单元。Model 输入和压缩调用方使用稳定的窄端口：在挂载，同步压缩读出根由目录负责的候选项之前；在单关系图发布窗口之后，Model 输入和压缩重新验证每次使用的带类型的会话记录使用方租约。持久化会话记录标题，Runtime 配置快照，存储标识，UoW 和 Model 输入记录模式不变，不作为关系图事实坚持。

此移交所用的两个会话记录 Runtime 绑定字段为添加剂。一个仍然返回较早的 Store/key/profile/binding/处置器形状的通用 Product 得到一个稳定的 `harness.transcript.legacy` 选择快照，并且它以前选择的自定义或默认压缩能力。这使得旧的 AgentProduct 路径可以构造，而不会假装 Product 事实的旧版来自标准配置解析器。

Session 关闭首先加入活动压缩和侧问工作。Provider 然后是尝试辅助索引发布，然后释放会话记录绑定。运行时失败处置者只保留失败的条目和图为主的候选人，因此 Graph 退役可以重试而不重复成功清理。

Session Provider 声明一个集合资源要求包含资源运行时，技能激活，提示词部分，工具包和命令包。Provider 构造将最小的决定权依赖包在一个私有的方法仅面；它不会暴露原始的依赖绑定或安装外部的端口。关系图发布之后，`AgentProductSession` 捕捉到一个代次瞄准 Session 资源使用方，并在同一个无等待发布窗口中将现有的稳定资源端口切换到它。挂载之前的初始化调用继续使用单机根由目录负责的资源候选项。挂载之后，每个资源调用都跟随 `Session Consumer -> Session facet -> Resources dependency`，与 Session 代次一起成为过期。

因此，生产依赖闭合是
`harness.model_input -> harness.session -> harness.resources`。资源不再是对等的根目录。资源内容仍然是调用数据：内容专用刷新变更，范围为来源发布引用，没有重新绑定关系图或更改挂载代次。

同一 Provider 声明一个可选的集合 Workspace 要求。当 Product 为文件系统操作供应一个被获准的 Workspace Provider 时，它预测两个独立的决定权 Session 方面，并授权进程启动。私有方面保留原始的依赖视图；public 使用方和稳定的端口每开始操作或进程，重新验证 Session 租约。当不存在 Workspace Provider 时，规划器省略了可选的依赖和两个侧式的失败时拒绝操作，而没有创建 Workspace 节点。Session Provider 从不拥有或处置借来的 Workspace 机制；由 Session 负责的关系图仍然负责将 Workspace 节点退役。

因此，根目录生产量只有 `harness.model_input`。已实现的 Coding 闭合为 `model_input -> session -> {resources, workspace}`；一个通用 Product 具有相同的根目录，只有要求的资源依赖。Workspace 决定权将事实流程至依赖签名进入 Session 和 Model 输入挂载标识，而原始策略，审批，Sandbox 和进程宿主对象仍然留在 Session 套装之外。

## 依赖与导入规则

- 定义导入仅中性能力契约。
- Provider 可以导入聚焦的旧版绑定和侧题运行时契约，但不为 Coding，关系图 Runtime/Binder/Planner/Projector，Product 服务或服务定位器。
- 使用方只持有要求作用域 `CapabilityFacetSet`；它不包含导入、Provider 或关系图管理器。
- `AgentProductSession` 仍然是唯一的生产 Graph/Binder/Projector 负责方和唯一的 Provider construction/Consumer - 抓捕地点。
- 版本 4 直接消耗需要的 `harness.resources` 和可选的 `harness.workspace`，本身是 `harness.model_input` 的直依赖。丢失的可选 Workspace 输入永远不会成为无法使用的占位符节点。
