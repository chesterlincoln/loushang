# 会话延续中的稳定引用

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/continuity-stable-reference-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/continuity-stable-reference-boundary.md)（机器辅助翻译）

## Current 绑定生命周期职责归属 (A174)

公共的 `CodingContinuityComposition` 和私有的故障构建数据记录保留了他们的 Coding 数据字段，构造器和名义上的标识。他们的完整方法现在继承了现有的连续性作用域的私有 `_ContinuityCompositionLifetime` 和 `_ContinuityBindingReservationLifetime`。普通的基数在原始的非定档数据记录中不添加第二本状态或实例字典。具体 Hub，发布，配置 binder/binding，代次和待发清理的对象是现存的核心负责方。

`harness.continuity._binding_lifetime.shutdown_bound_continuity` 拥有全约束槽位关闭，保留保留重试，原拥有的任务加入和标识检查删除。Coding 的入口绑定了原来的槽位名称，实际的 Coding composition/reservation 类和错误策略。未知的或外国的绑定留在该名义准入之外。现有的可选自有的清理回调仍然处于其最初的端点；它不声称是纯的或新迁移的 IO。

三旗和失败契约仍分开：Hub/Publication 和绑定器成功先于 `_core_shutdown`；拥有的清理成功先于它的完成旗和最后的关闭成功。清理保留区每次捕捉 `BaseException`，记录的原代码，延续后负责方，仅清除成功引用。调用方取消只有在拥有的操作实际成功(且保留代码为空)且槽位仍然持有该确切对象的情况下，才会删除一个绑定。任务设定拒绝行为在此迁移中不更改。这些实现放置保留了 CLA7d 的引用决定权和关闭顺序；没有添加关系图绑定，载荷格式或存储能力。

## 决策摘要

1. **One 有类型的观测结果引用.** `StableContinuityReference` 是进程决定权以外任何对象观察连续性的唯一支持方式。它是一个狭义的，有类型的，异步端口在枢纽现有的动词(`query`，`preview`，`prepare`，`delete`)外加一个冻结的发行时间元数据快照，它在每个动词调用上重新验证决定权的活性。它一无所有，不能处置任何东西。
2. **进程决定权保持专有职责归属.** 具体 `ContinuityHub`，配置绑定，绑定器仍为 Product 运行时装配(今 `CodingContinuityComposition`)所有。没有 Session，关系图节点，CLI 流程或接口存储 `ContinuityHub`。
3. **关闭明确命令。** 引用无效，未完成的激活租约中止和进行中联，在配置绑定处置前在进程决定权内发生。连续性关闭开始前完成 Session 处置；即使某个 Session 退出时没有释放引用，连续性服务也必须能够成功关闭。
4. **图形 `stable_reference` 仍然保存失败的闭合。** 此片中没有图表节点的引用连续性。将连续性推进到 Session 关系图依赖需要一个被接受的 Session 使用方具体和一个单独的决策；Provider 将接收进程以标识仅绑定输入形式发行的引用，并且永远不会建造或拥有一个枢纽。

## 稳定连续性引用

`StableContinuityReference` 是由 Harness 负责的(`src/loushang/harness/continuity/`，与中枢并列)和与 Product 无关。它与 `PreparedActivationLease` 不同，决定权在实时时仍为激活动句柄，拥有自己的现有消费语义。

发放和语义：

- 仅由进程决定权通过一个入口(`ContinuityHub.reference()`)发布；其他任何地方的架构都是违反架构关卡规定的；
- 每一个动词在授权前都会重新验证活性；决定权开始关闭后，调用与有类型的 `StaleContinuityReferenceError` 失败，永远不能到达提供商；
- **承认协议：** 每个动词都同步进行活性检查和进行中注册，检查和注册之间没有 `await`，所以在接近开始前被接纳的动词总是用接近开始后到达的动词加在一起，而接近开始后到达的用词则从未到达提供商；
- `release()` 是同步，幂等的簿记，因此一个 Session 或接口可以宣布它提前完成；释放的引用与有类型的错误相同的调用失败；
- 引用对枢纽、绑定、绑定器或提供方没有处置能力；释放绝不是决定权关闭的先决条件；
- 引用没有携带凭据，回调或 Product 内容；它是一个标识仅含观测结果端口。

### 观测结果描述符

迁移现有的接口需要枢机的装配元数据(领域滤波器选项和排序选项)。引用曝光一款同步财产 `observation` 归还冻结发行时间快照：

```text
ContinuityObservationDescriptor (frozen dataclass)
  experience: ExperienceDescriptor        # identity of the composed experience
  providers: tuple[ContinuityProviderDescriptor, ...]  # identity and admission metadata, no instances
```

描述符是标识专用元数据在发行时捕获；它没有活性语义，没有提供商对象，在关闭后仍然可以读取，因此接口可以使一个稳定的最终帧。从不暴露凭据，回调或提供商实例。

## 关闭顺序契约

契约有3个有序的步骤和一个失败规则：

1. **Session 作用域先退休。** 当 Session 范围持有人存在时，在 Session 关闭期间，在 Session 关系图处置完成之前释放其 `StableContinuityReference`。释放是合作记账；决定权的正确性不能依赖它。
2. **决定权关闭。** `CodingContinuityComposition.shutdown()` 首先等待 `ContinuityHub.close()`。关闭，在一个取消原子和幂等的操作中：
   - 标记决定权关闭，立即将每个未完成的引用标记(新动词与 `StaleContinuityReferenceError` 失败)；
   - 使用现有的幂等的中止语义中止每个已发行但未消费的 `PreparedActivationLease`，因此在绑定处置后没有激活消费运行；与
   - 加入进行中引用守护操作精确一次。
3. **绑定处置。** 只有在接近完成后，关闭才通过绑定器处置配置绑定。绑定在引用护卫的操作进行中或激活租约仍可消耗时从未处置过。

**关闭时的记录重组。** 当前的 `CodingContinuityComposition.shutdown()` 在等待处置前设置 `_shutdown = True`(mark-when-execution)。这个切片重组它：装配记录关闭只有在 `ContinuityHub.close()` 和绑定处理都成功后才能完成。一个失败或取消的关闭会让装配没有被记录，所以下面所呼出的重试实际上是可以到达的。

失败规则：连续性关闭运行即使在 Session 处理失败时(现有的 `try/finally` 命令是这个契约的一部分)。因此，关闭时会强制使引用失效，并中止持有方在退出前未释放的激活租约；未释放的引用为过期，不漏水。失败的关闭保留未处理的绑定和接口为可重试的诊断，而不是在实时的操作下处置。

## 不涉及的范围

- 本切片中连续性没有关系图节点、Provider 或使用方；
- 关系图 `stable_reference` 要求绑定没有解锁；
- 不得热置换刷新或连续性包(槽位仍密封)；
- `PreparedActivationLease` 没有重新设计：决定权是实时的，激活语义是不变的；关闭仅将现有的幂等的中止语义应用到未完成的租约；
- 没有第二个 ContinuityHub，中枢注册表或服务定位器访问；与
- 没有新 Product 策略存在连续性提供方。
