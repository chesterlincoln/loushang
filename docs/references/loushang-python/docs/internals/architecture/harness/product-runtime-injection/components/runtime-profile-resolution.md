# 运行时配置的解析与绑定

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-runtime-injection/components/runtime-profile-resolution.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/product-runtime-injection/components/runtime-profile-resolution.md)（机器辅助翻译）

## 内部模块职责归属

`loushang.harness.runtime.profile` 是稳定的公共外观接口。内部模块按以下职责分工，依赖保持单向。

- `_profile_types` 负责声明、诊断、解析后的值和当前快照的编解码。
- `_profile_admission` 负责 Product 授权、准入结果和准入策略。
- `_profile_resolution` 按确定的顺序排列来源和选择项，并以纯函数将计划解析为运行时配置。
- `_profile_binding` 定义工厂与资源释放器类型，并负责注册表、运行时对象创建、重新绑定、回滚、租约和资源释放。
- `_profile_standard` 拥有标准能力槽位。

准入，解析，绑定和标准槽位可能依赖于配置类型。绑定和解析互不依赖，类型不导入更高层次的策略或生命周期模块。快照仍然与配置类型并存，直到它发展出独立版本的进化路径。

## 数据模型

`ProductRuntimePlan` 包含一个 Product 标识符，宣布的 `RuntimeCapabilitySlot` 值以及 Product 基线的 `RuntimeCapabilitySelection` 值。每一槽位声明：

- 其稳定字符串键；
- `single`，`exclusive`，`ordered` 或 `append_only` 形状；
- 进程，租户，工作区，会话，轮次或通道作用域；
- `sealed` 或 `turn` 刷新边界；
- 允许的来源(`product`，`oem`，`extension`，`session`)。

每个选择都是纯数据：槽位，实现键，正实现版本，整数优先和严格 JSON 对象配置。它从不包含可调用对象，连接，凭据，提供商实例或 Product 对象。

`RuntimeCapabilitySlot` 不是自动的顶级能力图节点。`prompt.sections`，`tool.packs`，`interaction.side_question`，`context.compaction` 等槽位是目前有用的负责方私有绑定 Facets。它们的解析选择和快照仍然是工厂绑定的权威，而 `harness.resources` 或 `harness.session` 则预测总的顶级能力状态。未来的挂载总和并不迫使其所有内部方面都变成一个作用域或刷新代次：它可能具有明确的租约或稳定的引用到较宽寿命的方面，而焦配置代次仍然是刷新内部的权威。

第一个共享词汇被刻意限制在这些中立的槽位标识器上：

| 槽位 | 结构 | 变位语义 | 刷新 | 预定契约负责方 |
| --- | --- | --- | --- | --- |
| `conversation.store` | 单人 | 完全替换 | 密封 | `harness.storage` |
| `agent.transcript_profile` | 单人 | 完全替换 | 密封 | `harness.transcript` |
| `context.compaction` | 单人 | 完全替换 | 轮次 | `harness.context` |

词汇表不导入，也没有规定一个实现。Product 只能在其计划和策略允许的情况下绑定一个内存，文件，数据库或 OEM 存储工厂。数据库，Redis 和指数提供方在接受自己的存储契约(PDRI-006，PDRI-007)之前，仍然是非权威。

## 解析与权限

`RuntimeProfileResolver` 接收 Product 已经授权的 Product 计划+层。它使用固定的来源命令：

```text
product -> oem -> extension -> session
```

在来源中，按整数优先排序层，然后按 `layer_id` 排序；按优先级、实现键、版本和规范 JSON 配置排序选择。解析器从未使用发现顺序或工厂副作用。

- `single` 或 `exclusive` 槽位只保留宣布的 source/layer/selection 优先级下最后授权的选择。当它的变更语义是独占替换时，所选择的实现是唯一活动的提供商。
- 一个 `ordered` 槽位用相同的 `(implementation, version)` 标识取代一个较早的选择，同时保留一个确定性序列，用于区分标识。
- `append_only` 槽位按确定性顺序保留了每个经授权的选择，包括重复的标识。
- 未申报的槽位，禁止的来源，重复的 source/layer 标识或模糊的单张选择与 `RuntimeProfileDiagnostic` 值失败。
- 缺少需要的槽位和失败的绑定失败，而不是暗中退缩。

`RuntimeCapabilitySlot.variation_semantic` 单独宣布为 `aggregate_contribution`，`ordered_interception` 或 `exclusive_replacement`。非 Product 或多值接口必须提供，槽位构造器拒绝通用解析器和绑定器无法执行的 shape/semantic 组合。

解析器接受 `RuntimeProfileLayer` 数据；它不决定是否信任特定的扩展。Extension 清单，权限，依赖检查，OEM 信任和 Product 策略必须在层传递到解析器(PDRI-003，PDRI-009)之前完成。

解析器也不使用轮次 Product，OEM，软件包，Plugin 或 Extension 标识进入关系图节点。候选项验收，拒绝，确定性损失和选择属于结构化的解析追踪。只有最终的能力依赖进入计划 DAG，并且仅成功约束能力实例进入实时挂载关系图。

## 快照与恢复

`ResolvedRuntimeProfile.snapshot()` 生产 `RuntimeProfileSnapshot` 模式版本 1。JSON 形式为记录，Product，槽位 shape/scope/refresh 边界，变更语义，选用实现 key/version/configuration，来源层来源信息。变更场是一个添加剂的模式 v1 场：遗留的快照没有保留可读性，Product 恢复校验使其与目前宣布的槽位契约正常化。`RuntimeProfileSnapshot.from_json()` 验证载荷是严格 JSON，并拒绝布尔值或畸形的版本值。

快照是当前 Loushang 会话使用的证据；它不是工厂注册表，也不是暗含的兼容性导入商。原生载荷继续只接受当前的 Loushang 格式。Pi，Claude Code，Codex 或历史 Loushang 格式要求明确外部或原生迁移路径，而不是允许配置回退(PDRI-008)。

## 绑定生命周期

`RuntimeCapabilityRegistry` 注册了准确的 `(slot, implementation, version)` 工厂。`RuntimeProfileBinder` 在已声明的槽位顺序中创建了完整的配置，在后期工厂失败时按照反向顺序处理已经创建的值，并且只通过 `RuntimeProfileBinding` 来曝光值。

对于轮次安全重置，绑定器在处理前的值之前创建每个替换值。一个创建失败离开之前的绑定流。在成功互换后，`RuntimeBindingState` 会使先前的租约失效，因此一个过期回调不能意外地访问新的会话绑定。

`sealed` 槽位在会话期间不能重新绑定，包括初始存储和会话记录槽位。`exclusive` 槽位始终封存。`turn` 槽位只能通过显式的轮次边界操作重新绑定。如果替换对象创建后，原资源的释放器执行失败，绑定器会报告错误且不发布新配置。各能力的工厂必须自行保证其释放器幂等，因为这一通用层无法将已经部分释放的外部资源纳入原子事务（PDRI-005、PDRI-006、PDRI-010）。

宣布的作用域描述了职责归属和未来的集合边界。这第一种实现绑定了明确解决的配置，并故意不添加进程-Global 缓存或自动交叉租户再利用。

## 已接受挂载关系图定稿 Target

当前的绑定器完全创建了明确的配置，其 `rebind` 操作支持的只是已声明的轮次安全变更。决不能将其描述为未来的挂载关系图定稿器：发布之后的封槽位保护是正确的，而构建定稿则在 Session 关系图发布或封存之前进行。

所接受的目标在重点配置机械上增加了单独的负责方：

| 负责方 | Target 职责 |
| --- | --- |
| 关系图规划器 | 纯能力依赖闭合，地形学，phase/scope 校验和诊断信息 |
| 关系图绑定器 | 初始化闭合绑定，绑定签署核对，增量创建，回滚和反向处置 |
| 关系图运行时 | 运行的能力代次和租约 |
| 关系图投影器 | 编辑快照，解释，依赖，依附者以及影响路径 |

初始化只绑定仅用于数据发现的过渡性闭合。在 Extension 声明被承认和内部层面解决后，最终构造再利用每一个不变的绑定签名，只创建新的或更改的节点。它发布并封印最终的关系图以原子方式。一个不变的能力不能仅仅因为发现发生在初始化和 Session 构造之间而两次绑定。

Runtime 配置快照是必需的选择证据，但本身并不是完整的可重复使用的节点签名。关系图绑定器还必须包括兼容契约版本，选定工厂 identity/version，依赖要求，相关来源信息以及持久化模式，Session 路径，工作区标识等绑定上下文输入的负责方提供确定性指纹，并引用运行时代次。如果这些输入不能完全指纹，目标绑定器必须构建一个新的节点。

原子发布之前的失败或取消保留了之前的代次，并逆向处理新创建的增量。中止清理一旦开始，另一个取消请求就不能跳过拥有的清理。

选择诊断信息，关系图计划诊断信息和绑定生命周期事实是独立的投影。全球可变 DAG 管理器或关系图宽任意对象查找仍然被禁止。

## 范围之外

- 无插件发现，信任评价，权限给予或 OEM 加载器。
- 没有动态迁移或热交换持久化 stores/transcript 模式。
- 没有通用记忆，压缩提示词，交付物，模型，认证或呈现策略。
- 调用器的持久化没有，有实时客户端，凭据或提供商状态。
