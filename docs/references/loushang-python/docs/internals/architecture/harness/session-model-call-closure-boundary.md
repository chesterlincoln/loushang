# 会话与模型调用的收尾

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-model-call-closure-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-model-call-closure-boundary.md)（机器辅助翻译）

## 权限

以下职责分别由各自的权威组件承担。

- `SessionTransitionHost` 管理唯一的当前 Session 指针，并决定释放和发布这两类不可逆操作的先后顺序。
- Session 管理的 `RuntimeCapabilityGraphRuntime` 负责已提交的挂载代次和注册项清单。
- 现有的 Agent 会话记录工作单元管理持久化的对话事实。
- AI 负责 `PreparedModelRequest`、提供商尝试标识及传输前的最后一道检查。
- `ModelInputTranscriptCommitter` 将一次逻辑采样的输入和发往提供商的最终载荷投影到权威会话记录中。

没有添加可合并变更决定权。特别是 Model 输入快照引用配置、挂载和注册时钟；它不发布或修复这些钟表。

会话组装根负责已发布的模型调用图。它针对会话运行时 ID 创建一个 `RuntimeCapabilityGraphRuntime`、一个沿用现有实现的 Binder 和一个只读 Projector。同时，它管理绑定锁、已捕获的模型输入 Consumer，并负责最终释放调用图。`SessionModelCallRuntime` 仅作适配，不拥有调用图。它接收一个类型明确且幂等的 Consumer 获取端口和只读 Projector，不能自行规划、绑定、释放或取得图运行时。

Session 也可以通过 Harness `DeferredCapabilitySlot` 保留点播 LSP 子项。Coding 代次建造了它的私有关系图和绑定器，借用 Workspace 而不处置职责归属，并供应没有第二次模型输入使用方或父级计划变更。Session 关闭在父级清理之前关闭子项；失败的子项停用为后续的关闭尝试保留了原有的候选项和父级依赖。公布的模型调用关系图仍然是上述的决定权。

生命周期中的 `prepare_session` 和直接触发首次采样的路径都通过同一个端口获取使用方。成功准备后，系统安装一份固定所选接口分面的租约，重复准备时复用它。绑定失败时不发布任何挂载。释放候选 Session 时，只移除该 Session 安装的准备器，并关闭其私有图。

## Session 和候选项关系图鼻涕虫

目前 Session 发布点仍然是 `SessionTransitionHost.replace` 完成的任务。候选项能力图是其候选项 Session 中一个私有的，回滚有能力的子项，直到完成这一任务。

所需命令是：

```text
serialize Session operation
  -> construct candidate Session and candidate-private stores/registries
  -> plan and commit the candidate Capability graph privately
  -> run all veto-capable old-Session release callbacks
  -> clear the current-Session slot
  -> dispose the old Session and its graph
  -> publish the candidate Session pointer
  -> activate/rebind Product adapters
  -> run after-commit observers
```

Session 发布前的关系图提交不是第二公开的发布。候选项注册必须瞄准候选项私有注册表或保持阶段；它们不能使用变更当前 Session 的有效接口。

失败语义固定如下：

- 候选项构造或关系图绑定失败处理完整的候选项，并留下旧的 Session 当前值和可用；
- 在释放失败作出同样规定之前具有否决权的能力；
- 旧的- Session 处置失败使当前的槽位空置，并将未公布的候选项滚回，因为旧的 Session 可能已经部分处置，不得重新发布；
- 候选项指针发布后，激活，重置或提交失败后报告为发布降解后，永远不复活旧 Session；
- 候选项回滚和 Session 关闭在报告完成前加入他们拥有的关系图，注册，重试，压缩，侧问以及观察者清理。

Session 状态转换在不可逆处置开始后不需要一个对象的交叉存储事务或回滚。

只有当前 Session 才能创建 Model 输入提交器。提交器必须捕捉到 Session 的准确会话记录 leaf/revision 和准确提交的关系图和注册快照。候选项关系图在 Session 生效前不能授权模型传输。

## 每例采样提交器

一个静态提交器不能关闭一个 Agent 运行。工具结果，队列输入或重试之后，一个主轮次可能不止一次的采样，每个提交的 Model 输入推进会话记录修订版本。因此，Session 装配提供了每样工厂或等效的窄适配器：

1. Agent 上下文转换和工具投影之后的运行；
2. 捕获当前会话记录叶和修订版本；
3. 抓取当前配置指纹，并将 Mount/registration 引用作为单独的事实；
4. 指定一个明确的调用目的；
5. 为逻辑输入创建新的 `ModelInputTranscriptCommitter`；
6. 在调用普通 AI 入口之前，将提交器注入 AI 现有的 `CallOptions`。

AI 仍然准备最终提供商载荷，引用提交器，检查取消，并开始传输。Harness 从不重建提供商载荷，AI 从不重建导入 Harness。

每次到达采样边界时，会话组装根都必须显式提供当前 Profile 的指纹，不能从 `MountGraphSnapshot.profile_fingerprint` 推断。该 Mount 字段记录的是组装已提交的 Mount 时使用的 Profile 信息，而 Profile 可能已在之后的轮次边界刷新，因此该字段可以滞后。Mount 和 Registration 仍须引用相同的图 ID、运行时 ID 和 Mount 代次，否则模型输入的创建必须在写入会话记录和传输之前失败。诊断信息会报告 Profile 与 Mount 的偏差。写入方不得虚构新的 Mount 代次来掩盖偏差。

一个 AI 提供商重试保留其 `invocation_id` 和增量 `PreparedModelRequest.attempt`；同样的每个样本提交器记录每人准备尝试。AI 重试环线终止后，提交者记录一个单独的隐藏逻辑结果，与完全命令的尝试序列相关联；它从不会把终态写回准备好的快照中。Product 级重试或较后 Tool/queue 继续执行是一种新的逻辑采样调用，带有新的提交器和调用 ID。

## 采样前提交的不变量

每持久化 Harness 个管理调用个：

```text
logical facts committed
  -> logical context frozen
  -> provider payload prepared and frozen
  -> Model Input facts committed
  -> cancellation/deadline rechecked
  -> provider transport may begin
```

以下为无效和失败时拒绝操作：

- 对会话记录附件尚未完成的工具结果进行取样；
- 在另一个写入方改变其捕获的叶片或修订版本之后使用 Model 输入提交器；
- 从非当前 Session 中捕获 graph/registration 快照；
- 通过不能为运行 AI 准备的适配器发送请求屏障；或
- 在要求的持久化提交失败，取消之后继续传输或者在未知的提交结果中无法对齐。

等待的事件路径保留了工具结果通过重试的顺序。

## 压缩记录的来源关系

压缩溯源载荷按版本管理，旧记录得以保留。生成检查点或分支摘要时，每次摘要请求用到的模型输入快照 ID 都由新载荷引用。如果压缩时拆分了一个轮次，两个快照 ID 都要按原顺序保留。

写入方提交摘要前必须校验每个非空的 v2 引用。必须能根据当前会话记录唯一还原该快照，且快照用途须与压缩或分支摘要操作相符。记录不能仅凭一个字符串 ID 就声称其推导过程可验证。

现有的 v1 压缩和分支概括记录仍然可读和可收回。报告编号为 `derivation-unverifiable`；读取器不得发明请求沿袭关系，在装入时重写或拒绝原本有效的旧版 Session。

## 并发与失败策略

- 每会话记录 Model 输入提交使用现有的 revision/leaf 先决条件。并发写入方造成冲突，而该尝试则为0 传输。
- 侧题和摘要调用竞态主轮次会话记录变更失败时拒绝操作，可能从新的来源修订版本重试。
- 一个未知的存储结果只能通过现有的操作标识和权威重载行为来调节。此契约不添加第二个 WAL。
- Provider 重试可附加一个以上制备的快照，用于一个逻辑调用。Product 重试总是开始一个新的逻辑调用。
- 关闭取消了新的采样，等待拥有的 commit/transport 任务进行测试——包括手动压缩，分支摘要和侧问——然后才处理这些任务所需的 graph/registration 状态。清理仍为取消原子，在拥有的 Provider 的取消回调失败后继续。

## 兼容性

- 没有提交器的独立 AI 和 Agent 调用仍然支持，并保持不导入 Harness 模块；
- 直接调用 `ModelInputRuntimeReferences.from_snapshots` 时，如果省略新增的 Profile 参数，仍默认使用原有的 Mount 配置。由 Harness 管理的每次 Product 调用都须显式传入当前 Profile；
- 懒惰的公众模型调用符号仍可导入，但其建造者不再提供自有的关系图模式：Product 装配必须注入带类型的使用方获取和只读投影端口，因为保留旧的职责归属路径会重新创建对等的关系图决定权 CLA2 去除；
- 合成 Product 测试可明确选择退出持久化闭合，但持久化 Product 配置可能不会静默降级，因为提供了自定义流；Agent 在每次采样边界时检查实际传输，Session 在处置时只去除自己的准备钩子；
- 遗留摘要执行器在非持久化会话中仍为可调用对象，而持久化 Session 则在建造过程中拒绝一个没有准备扩展接口的执行器，而不是在摘要中途失败；
- 当前的会话记录和压缩传输版本仍可读；
- Product 提示词、重试分类、模型选择、压缩策略和呈现仍为 Product 所有；
- 凭据，生适配器，回调和环境值从未输入 Model 输入事实。

## 范围之外

- 没有第二个 Agent 循环、提供商重试运行时、会话记录存储或关系图投影器；
- 没有通用分布式事务或交叉存储回滚；
- 不得持久化提供商凭据或任意运行时对象。
- 没有强制 v1 压缩记录的迁移。

<a id="bound-product-profile-retirement-a176"></a>

## 已绑定 Product 配置停用 (A176)

`AgentProductSession._retire_session_profile_owners` 拥有完整的可选配置停用程序。Coding 的现有覆盖提供了六字形属性名称绑定及其诊断标签。程序在原点读取相同的负责方引用；它不捕捉早期的上下文或引入注册表，任务，阶段语法，镜像状态或默认核心规则。默认核心构造器和原配置近方法保持不变。

原有 Core 方法仍管理模型调用及图退役的 Task，并保证等待 Task 完成的过程不被取消操作打断。新流程在原来的后期步骤通过 `AgentProductSession._dispose_session_runtime_profile(self)` 调用该方法。在新位置直接使用词法作用域内的 `super()` 会跳过原包装方法，改在 `self` 上进行虚调用则会递归进入 Product 适配器。因此两者都不采用。此实现保留当前具体的方法解析顺序和 Core 类方法原有的替换接口。上述论证不涵盖任意新增的多重继承结构或私有反射位置。

现有的推迟槽位在任何父级停用之前关闭。子项失败的关闭保留了以后的依赖。在子项成功关闭后，一个狭义的 Coding 钩子清除其访问域，并返回现有的管理清理；核心在原点引用了回调，一个清理失败仍然在后期停止停用。Worker 注册 rollback/disposal 然后在原来的核心关闭之前。Worker/Core 错误保留标识和音符，其余的证据和 Sandbox 清理则沿用其原有的失败障碍。

基础发布停用不需要前失败和原租约，回执和停用谓词。能力证据甚至与以前的失败关闭，但 publication/qualification/management/private 状态释放需要干净的结果。只有在所有这些成功之后，第二个 Coding 钩子才能清除两个原领域 access/capture 字段。基地证据和 Sandbox 在后来的失败之后仍然尝试。"资治通鉴"在原点读作实时核心关系图和负责方代次字段。

实际的 RegistrationLease，OwnerPublication，已公布的装配清理，关系图和 Sandbox 负责方重新使用。一个只读的基证据角色只包含管理租约的存在和关闭。推迟的槽位键入仅在本地擦除 `close` 的候选项参数；没有读取、写出、激活或新录入候选项。Coding 保留其 BaseAssembly `close` 实现。
