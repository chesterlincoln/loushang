# 会话延续中的稳定引用

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/continuity-stable-reference-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/continuity-stable-reference-boundary.md)（机器辅助翻译）

## Current 绑定生命周期职责归属 (A174)

公共的 `CodingContinuityComposition` 与构造失败时使用的私有数据记录保留原有 Coding 字段、构造器和名义类型。它们的完整方法实现现分别继承自 Continuity 作用域内已有的私有基类 `_ContinuityCompositionLifetime` 和 `_ContinuityBindingReservationLifetime`。这些普通基类不为原来未使用 slots 的数据记录添加第二套状态或实例字典。Hub、Publication、Profile 绑定器及绑定、代次和待清理对象仍由现有 Core 组件管理。

`harness.continuity._binding_lifetime.shutdown_bound_continuity` 负责关闭整个绑定槽位、重试未释放的预留项、等待原有 Task 结束，并在核实对象身份后删除绑定。Coding 入口绑定原槽位名、实际的 Coding 装配类与预留类，以及错误处理策略。不接受未知类型或其他组件的绑定。原有的可选资源清理回调仍在最后执行，此处不假定它是纯函数，也不将其视为本次迁移的 I/O。

三组标志及失败契约各自独立。Hub、Publication 和绑定器均成功后才能设置 `_core_shutdown`。所属资源清理成功后才能设置完成标志并最终关闭。清理预留项时逐一捕获 `BaseException`，记录原始错误码，继续处理后续负责方，只清除已成功释放的引用。调用方取消时，只有实际操作已成功、预留错误码为空且槽位仍持有原对象，才能删除绑定。创建任务被拒绝时的行为保持不变。上述实现沿用 CLA7d 的引用管理权限和关闭顺序，不增加图绑定、载荷格式或存储能力。

## 决策摘要

1. **One 带类型的观测结果引用.** `StableContinuityReference` 是进程决定权以外任何对象观察连续性的唯一支持方式。它是一个狭义的，带类型的，异步端口在枢纽现有的动词(`query`，`preview`，`prepare`，`delete`)外加一个冻结的发行时间元数据快照，它在每个动词调用上重新验证决定权的活性。它一无所有，不能处置任何东西。
2. **进程决定权保持专有职责归属.** 具体 `ContinuityHub`，配置绑定，绑定器仍为 Product 运行时装配(今 `CodingContinuityComposition`)所有。没有 Session，关系图节点，CLI 流程或接口存储 `ContinuityHub`。
3. **关闭明确命令。** 引用无效，未完成的激活租约中止和进行中联，在配置绑定处置前在进程决定权内发生。连续性关闭开始前完成 Session 处置；即使某个 Session 退出时没有释放引用，连续性服务也必须能够成功关闭。
4. **图形 `stable_reference` 仍然保存失败的闭合。** 此片中没有图表节点的引用连续性。将连续性推进到 Session 关系图依赖需要一个被接受的 Session 使用方具体和一个单独的决策；Provider 将接收进程以标识仅绑定输入形式发行的引用，并且永远不会建造或拥有一个枢纽。

## 稳定连续性引用

`StableContinuityReference` 是由 Harness 负责的(`src/loushang/harness/continuity/`，与中枢并列)和与 Product 无关。它与 `PreparedActivationLease` 不同，决定权在实时时仍为激活动句柄，拥有自己的现有消费语义。

发放和语义：

- 仅由进程决定权通过一个入口(`ContinuityHub.reference()`)发布；其他任何地方的架构都是违反架构关卡规定的；
- 每一个动词在授权前都会重新验证活性；决定权开始关闭后，调用与带类型的 `StaleContinuityReferenceError` 失败，永远不能到达提供商；
- **承认协议：** 每个动词都同步进行活性检查和进行中注册，检查和注册之间没有 `await`，所以在接近开始前被接纳的动词总是用接近开始后到达的动词加在一起，而接近开始后到达的用词则从未到达提供商；
- `release()` 是同步，幂等的簿记，因此一个 Session 或接口可以宣布它提前完成；释放的引用与带类型的错误相同的调用失败；
- 引用对枢纽、绑定、绑定器或提供方没有处置能力；释放绝不是决定权关闭的先决条件；
- 引用没有携带凭据，回调或 Product 内容；它是一个标识仅含观测结果端口。

### 观测结果描述符

迁移现有接口需要使用中心组件的组合元数据，包括领域筛选选项和排序选项。引用只公开一个同步属性 `observation`，返回签发时冻结的快照。

```text
ContinuityObservationDescriptor (frozen dataclass)
  experience: ExperienceDescriptor        # identity of the composed experience
  providers: tuple[ContinuityProviderDescriptor, ...]  # identity and admission metadata, no instances
```

描述符是标识专用元数据在发行时捕获；它没有活性语义，没有提供商对象，在关闭后仍然可以读取，因此接口可以使一个稳定的最终帧。从不暴露凭据，回调或提供商实例。

## 关闭顺序契约

契约有3个有序的步骤和一个失败规则：

1. **Session 作用域先退役。** 当 Session 范围持有人存在时，在 Session 关闭期间，在 Session 关系图处置完成之前释放其 `StableContinuityReference`。释放是合作记账；决定权的正确性不能依赖它。
2. **决定权关闭。** `CodingContinuityComposition.shutdown()` 首先等待 `ContinuityHub.close()`。关闭，在一个取消原子和幂等的操作中：
   - 将授权方标记为正在关闭，立即使所有尚未释放的引用失效（新操作返回 `StaleContinuityReferenceError`）；
   - 按现有的幂等中止语义，逐一中止已签发但尚未消费的 `PreparedActivationLease`，确保绑定释放后不会再消费激活凭证；
   - 对每个正在执行且受引用保护的操作，只等待其结束一次。
3. **绑定处置。** 只有在接近完成后，关闭才通过绑定器处置配置绑定。绑定在引用护卫的操作进行中或激活租约仍可消耗时从未处置过。

**关闭时的记录重组。** 当前的 `CodingContinuityComposition.shutdown()` 在等待处置前设置 `_shutdown = True`(mark-when-execution)。这个切片重组它：装配记录关闭只有在 `ContinuityHub.close()` 和绑定处理都成功后才能完成。一个失败或取消的关闭会让装配没有被记录，所以下面所呼出的重试实际上是可以到达的。

失败规则：连续性关闭运行即使在 Session 处理失败时(现有的 `try/finally` 命令是这个契约的一部分)。因此，关闭时会强制使引用失效，并中止持有方在退出前未释放的激活租约；未释放的引用为过期，不漏水。失败的关闭保留未处理的绑定和接口为可重试的诊断，而不是在实时的操作下处置。

## 不涉及的范围

- 本切片中连续性没有关系图节点、Provider 或使用方；
- 关系图 `stable_reference` 要求绑定没有解锁；
- 不得热置换刷新或连续性包(槽位仍密封)；
- `PreparedActivationLease` 没有重新设计：决定权是实时的，激活语义是不变的；关闭仅将现有的幂等的中止语义应用到未完成的租约；
- 没有第二个 ContinuityHub，中枢注册表或服务定位器访问；
- 没有新 Product 策略存在连续性提供方。
