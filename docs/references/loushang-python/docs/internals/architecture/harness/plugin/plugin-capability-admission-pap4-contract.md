# PAP4 · 插件能力准入

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-capability-admission-pap4-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-capability-admission-pap4-contract.md)（机器辅助翻译）

## 职责归属与无副作用边界

`CapabilityProviderOwnerAuthority` 是一个不可变决定权，用于一个带负责方限定能力和一个 `CapabilityProviderOwnerPolicy`。它不是一个全球性的可变负责方注册表。只有决定权构造 `CapabilityProviderEligibilityGrant`，`CapabilityProviderAdmissionRecord` 和当前的 `CapabilityProviderOwnerSnapshot`；他们的公共构造器失败了。

`ProductCapabilityProviderResolver` 拥有的只有 Product 选择，而不是那些已经获得获准的记录。它不能建造或导入负责方决定权或策略，也不能制造、更新、扩大或撤销负责方记录。现存的 `RuntimeCapabilityGraphPlanner` 仍然是唯一的关系图校验器，只接收解析器已经独一无二的 Provider 元数据图案。

模块导入工厂都没有解析一个符号，打开一个软件包字节，构造一个实时的 Provider，绑定一个关系图，创建一个注册作用域，发布一个代次，变更 Runtime 配置或者添加一个 MCP 接口。

## 最后确定的候选项准备

内部的上层 `plugin_authoring.provider_admission.prepare_capability_provider_candidate()` 大桥只接受精确敲定的 `PluginSelection` 中包含的一个 `PluginContributionCandidate`。它重新使用单一的严格 `CapabilityProviderDeclarationPayload.from_dict()` 解码器并重新检查：

- 选定的 Plugin/contribution 标识和已公布的保留消息封装；
- Provider 能力、Plugin - 衍生的来源和声明选择规则；
- 要求的权限和贡献项执行模型；
- Product 有效的配置对惰性绑定输入；
- 软件包 content/dependency 锁摘要、declaration/evidence 指纹；
- Product、作用域、策略、来源信任与 Plugin 实例修订版本事实；与
- 选定的 Product 决定权上限。

能力层从不导入 `plugin_authoring`；该桥将验证过的结果投射到其纯记录中，保留了循环依赖方向。相邻的候选项指纹 canonically 涵盖了完整的能力定义，Provider 元数据和要求，绑定 spec，声明和证据指纹，package/dependency 标识，Product/scope/policy，来源信任，实例修订版本和决定权的上限。较古老的语义指纹仅保留诊断，而非准入标识。

`CapabilityProviderBindingSpec` 只包含不可变软件包本地 factory/disposer 定位器，投射到下能力数据类型，精确软件包和依赖摘要，Plugin 和贡献标识，并冻结非敏感信息 JSON 绑定输入。它不包含可调用对象或上层作者对象。

## 负责方资格和最后准入

明确的策略修正了一个 Capability/owner，策略修订版本，撤销时代，允许 Provider IDs，允许来源信任类和决定权上限。资格拒绝不同的负责方，Provider 或信任类，未信任的来源，不兼容的契约，定义以外的方面或 Definition/Product/owner 上限以外的权限。

资格记录绑定了准确的候选项指纹，允许的方位和权限，来源信任策略修订版本，负责方策略修订版本，吊销时代和半开 issue/expiry 间隔。它不是最终的准入或 Product 选择。

最终准入精确比对相同候选项和资格。它不能扩展方位或权限，超过资格间隔，跨越负责方策略 revision/revocation 时代或开始 at/after 资格到期。它的记录绑定了完整的候选项，合格指纹，有效的 facets/authorities 和自己的半开 issue/expiry 间隔。

## Product 闭合选择

`ProductCapabilityProviderSelectionPlanV1` 包含 Product ID，强制根目录，Product 策略修订版本和对能力标识，Provider ID 和准确候选项指纹的明确选择。从每根目录开始，解析器：

1. 要求作出明确选择；
2. 需要完全匹配负责方准入和当前定义；
3. 精确比对 Product ID，负责方策略修订版本和吊销时代；
4. 拒绝一个非当前或过期的准入；
5. 跟踪每个需要的 Provider 要求；
6. 仅在 Product 提供选择时和记录提供满意或未满意的决策时才遵循可选要求；与
7. 拒绝在产生的转录闭合以外的任何选择。

未选择的替代品是惰性投入，不会成为闭合成员。现有关系图规划器诊断周期作为元数据保留；此解析器不成为第二个关系图校验器。

`ResolvedCapabilityProviderSet` 为解析器——构型，不可变并严格可序列。它包含一个排序的 Definition/Provider/binding/admission / 选择条目每关闭的能力，排序的可选决策，Product 来源信息和一个确定性闭合指纹。它的 `providers` 财产是唯一交给现存的关系图规划器的元数据 Tuple。

## PAP4R/PAP5 已执行边界

`OwnerContributionAuthority` 承认准确的 `resource_item`，`tool_pack` 和 `command_pack` 候选项没有成为全球的负责方注册表。`ProductCompositionCompiler` 保存每个被接纳的使用方要求及其来源信息，编译强制和明确满足的可选根目录，不执行关系图规划或实时发布。编译要求一个非可选的 Product/scope/policy/time 上下文加当前精确的负责方和来源信任快照；跨负责方的公交 Tool/Command 标识冲突，不仅仅是在一个负责方之内。

`CapabilityComponentHost` 精确比对解析的准入，当前 Product，负责方和信任读取器，发布 content/dependency 锁和一发激活决策。持久化决策支持消耗相对于撤销的线性化和严格的不可变回放；宿主初始化回收了不完整的用途。它使用与定义评价和返回 `PreparedCapabilityComponent` 相同的经核实的 Python 加载器；它从未拥有规划器，绑定器，投影器，Session 或注册作用域。懒惰的工厂先在现有的绑定器内部的运行达到持久化 `STARTED`，在关系图发布之后才达到 `COMMITTED`。失败的处置者或无效的-Bundle 清理保留重试的准确 value/disposer，而不是报告虚假的成功。

`SessionCapabilityCompositionInputs` 仍保留在现有阶段的资源候选项之外。`AgentProductSession` 将内置合并，并选定 Plugin 提供方为一个计划和一个现有的绑定器调用，捕捉每个满意的外部使用方视图，阶段精确 Tool/Command 负责方代次，然后才曝光 Session。显示重检查当前 scope/policy/owner/trust/time 决定权并保存任何代次其回滚失败。已建成的- in/prebound 提供方可能满足 Plugin Provider 依赖，但从未输入组件宿主激活。在 Provider 处置前卸载负责方代次反向。更改或禁用密封的装配返回 `restart_required`；它不热扫射活动 Session。在另一个观测结果时间重新评价同一个语义装配仍然是 `no_change`。

下一个采用人可以添加明确的 `coding.lsp` 负责方策略和 Provider 实现。它必须重新使用这些记录和宿主，而不是将 Product 策略，负责方准入，加载，关系图绑定或工具发布折叠成 LSP-specific 运行时。
