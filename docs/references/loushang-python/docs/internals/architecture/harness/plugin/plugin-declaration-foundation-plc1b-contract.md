# PLC1B · 插件声明及校验

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-declaration-foundation-plc1b-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-declaration-foundation-plc1b-contract.md)（机器辅助翻译）

## 封闭式贡献类型系统

`loushang.harness.resources.plugins.contribution_types` 统一定义贡献类型的联合及其兼容规则，涵盖索引、声明中间表示、文档、执行模型和所请求的权限。类型系统第 1 版只有 `capability_provider`、`continuity_provider`、`resource_item`、`tool_pack` 和 `command_pack` 五种分支。新增分支或修改允许的执行模型时，必须使用经评审的新模式版本。解码器、构建器或负责方的桥接组件不得私自增加字符串分支。

传输字段 `owner` 是不带执行能力的规范标识符，用于指定由宿主负责的确切准入边界。它不代表负责方对象、注册表、服务定位器、回调或活动上下文，也不授予任何权限。严格按字段集合校验的编解码器拒绝任何同级定位字段，也拒绝将结构化值写入 `owner`。面向作者的公开规范可携带 `capability` 或 `owner_namespace` 等标识符。只有宿主在完成选择后才能解析这些引用，并将不含执行逻辑的候选数据交给匹配的负责方。贡献项绝不会获得负责方对象、图、注册表或服务定位器本身。

Index/IR v2 仅允许能力和连续性提供方使用 `in_process`，仅允许资源、工具及命令贡献项使用 `data_only`。Index/IR v3 仅在能力提供方分支新增 `local_worker`。在所有受支持的模式中，资源、工具和命令分支本身都不授予权限。

## 标识层和"无自"引用规则

声明来源标识有3个层：

| 标识 | 输入 | 可能在软件包字节中出现吗？| 权限 |
| --- | --- | --- | --- |
| `sourceDescriptorFingerprint` | 精确 `PluginDeclarationSource` 传输记录仅 | 是 | 组等同软件包内部来源描述符 |
| `sourceGroupFingerprint` | 发布 package/dependency 摘要，描述符指纹，接受 Product/scope/policy/instance/trust 上下文，确切的预定闭合，有效的配置映射和决定权上限 | 否 | 宿主一个接受的来源组的计算语义标识 |
| `sourceGroupId` | `preflightUseId` 以及 `sourceGroupFingerprint` | 否 | 尝试声明，证据和终端校验使用的特定组标识 |

描述符指纹绝不包含包内容摘要、已验证的修订版、Product 或作用域信息、配置覆盖层、组、证据或获准使用时的一次性随机数。因此，按内容寻址的包中可以安全地保存含该指纹的索引或声明。Host 只在发布后计算组标识。`PluginDeclarationDocument` 既不含组标识，也不含证据。这一规则避免了声明文档必须记录其所在包目录树哈希值的循环依赖。

此规则适用于包内的所有定位符，包括能力 Provider 的工厂和清理器引用。包内定位符只含相对于修订版根目录的规范 JSON 路径字符串，适用时还可附带符号和所贡献运行时的执行模型标签。它不包含内容摘要、已验证的修订版标识、来源权限、信任信息、Product 信息或获准使用的标识。发布之后，Host 才将相对定位符与 `PublishedPluginPackage` 和 `VerifiedRevisionHandle` 组合，并把包摘要附加到由 Host 管理的组、候选项、证据和已解析符号视图上。包内的任何内容都不得自行声明其所在包目录树的摘要。

`package_source_identity` 仍然是目前作为 `PluginSourceBinding.source_identity` 和 `PluginSourceTrust.source_identity` 储存的 installation/trust 事实。PLC1B 可能会在不重写持久化锁文件字段的情况下暴露一个不太模糊的带类型的属性。它绝不能产生具有相同含义的第二个持续存在的标识。

## 严格规范 JSON 配置

每个 PLC1B 传输记录和指纹输入使用现有的声明规范 JSON 配置：

```text
UTF-8
sort_keys=True
separators=(",", ":")
allow_nan=False
ensure_ascii=True
no Unicode normalization
```

严格解码时必须拒绝带 UTF-8 BOM 的输入、重复的对象键、未知或缺失的字段、整数字段中的布尔值、NaN 或无穷大、未配对的 Unicode 代理码位、不受支持的版本或联合类型标签。除非相应模式字段明确允许，否则也须拒绝 null。尤其不能用多个可空字段替代带标签联合类型的分支。Provider 载荷中的必填字段 `disposer` 是明确允许 `SymbolReference v2 | null` 的例外。`PluginDeclarationDocument` 的字节必须与规范重编码结果完全一致，空白、键顺序、转义或末尾换行不同的变体均不接受。`documentBytesDigest` 是对这些已验证的原始字节计算的 SHA-256 摘要。声明和候选项的语义指纹是两个独立的逻辑标识，均不能代替字节摘要。

PLC1B 引擎上限是这个版本的一部分：一个声明文档最多为 4,194,304 字节，包含最多为 1,024 声明，并且拥有最多为 64 的 JSON 巢穴深度，计算根对象为深度 1，每个输入的对象或阵列一次递增。严格的清单边界在提取 `contributions` 前采用重复键检测；带类型的 Index/Source 编解码器错误保留了精确的诊断，而不是崩溃成通用的清单错误。这些是硬安全性的上限，而不是 Product 配置。

`loushang.harness.resources.plugins._strict_json` 中一个私有低级 `StrictPluginJsonCodec` 拥有 UTF-8/BOM/constant / 重复的 key/depth 解码和规范重编码。`PluginManifestParser` 与规范字节平等被禁用后使用，然后将解码索引通过严格的索引编解码器。`PluginDeclarationDocumentCodec`，与 `resources.plugins` 下的低位声明记录合用同一原始，需要规范字节平等。较高的 `PluginDeclarationCoordinator` 导入既不是 `json`，也不是生的 JSON 解码器：它的一个文档组读取的正是一个合格接收的 `VerifiedRevisionHandle.open_file()` 调用，之后是调用 `PluginDeclarationDocumentCodec.decode_bytes()`。从来没有调用 `Path.open`，`read_text`，`read_bytes` 或者另一个字节辅助函数。

这个边界是由精确的 import/call 边缘冻结的，而不是由解码器名称的 heuristic 冻结。协调器将字节内侵隔离在一个私有 `_read_and_decode_document(handle: VerifiedRevisionHandle, locator)` 方法中。方法中正好包含一个 `handle.open_file(locator)`，一个从返回的流读取和一个直接 `PluginDeclarationDocumentCodec.decode_bytes(verified_bytes)` 调用；它不接受读取器或解码器回调，也不产生其他调用。`decode_bytes` 为无状态 class/static 模式编解码器入口。协调器存储 no 编解码器实例或编解码器值属性，所以没有构建器注入，实例重新绑定，属性或动态覆盖扩展接口。协调器直接且无别名导入，编解码器来自 `resources.plugins.declarations`，`VerifiedRevisionHandle` 来自 `resources.plugins.revisions`；输入的名称都不可能重新绑定。协调器模块不允许使用导入通配符，因为其导出的名称可以影子精确的边界绑定。
## 精确 PLC1B 传输记录

下面的所有对象字段都准确无误。所分类的清单必须已经按输入的顺序排列；解码器不会静默重排传输字节。

### `PluginDeclarationSource` v1

`document` 的手臂有：

| 键 | 类型/值 |
| --- | --- |
| `kind` | `"document"` |
| `locator` | 非空规范修订版本根目录相对包含 JSON 字符串；无摘要或来源决定权 |
| `mediaType` | `"application/vnd.loushang.plugin-declarations+json"` |
| `schemaId` | `"loushang.plugin-declaration-document"` |
| `schemaVersion` | 整数 `1` |
| `sourceVersion` | 整数 `1` |

`in_process` 的手臂有：

| 键 | 类型/值 |
| --- | --- |
| `entrypoint` | 规范包含 `relative/module.py:symbol` 入口 |
| `kind` | `"in_process"` |
| `sourceVersion` | 整数 `1` |

来源描述符不包含软件包修订版本或贡献运行时 factory/service 执行模型。

### 包内能力提供方载荷 v2

PLC1B 将未公布的 `CapabilityProviderDeclarationPayload` 推进到 v2. 它的 `factory` 和可选 `disposer` 使用带有这些字段的精确 `PluginSymbolReference` v2 对象：

| 键 | 类型/值 |
| --- | --- |
| `executionModel` | 所贡献运行时的标签必须精确为 `"in_process"` |
| `path` | 非空规范包含修订版本根相对于目录的 Python 路径字符串 |
| `symbol` | 非空规范符号字符串 |
| `symbolReferenceVersion` | 整数 `2` |

载荷 v2 有确切的：

| 键 | 类型/值 |
| --- | --- |
| `bindingInputs` | 严格 JSON 对象完全等于选定的索引项目的软件包默认 `configuration` |
| `disposer` | 所需键；精确的 SymbolReference v2 对象或 JSON `null` |
| `factory` | 精确 SymbolReference v2 对象 |
| `payloadVersion` | 整数 `2` |
| `provider` | 精确的 `CapabilityBundleProvider` 负责方模式对象 |

V2 删除了 v1 中冗余的 `configurationFingerprint`。带有领域封装的 `reservationFingerprint` 已绑定包的默认配置，发布后再由 `configurationMapFingerprint` 单独绑定 Product 的生效配置。缺少 `disposer`、`factory` 为 null、同级字段为 null 或出现未知同级字段时，均按下文指定的诊断规则报错。载荷和两个符号引用均不含 `packageDigest`。在生成已解析符号视图之前，Host 必须校验每个引用，确保其绑定到所选包的确切内容摘要和对应索引项的 `contributionExecutionModel`。这里只检查来源信息的结构。符号解析、可调用对象加载及导入仍由 Component Host 在后续执行。对未发布的 v1 载荷和符号引用格式一律拒绝，不再保留针对特定来源类型的解码器或兼容别名。

### `PluginContributionIndex` v2

消息封装有 `items` 和 `version` 的精确值，与 `version: 2` 的精确值。`items` 按贡献 `id` 排序，不包含重复 ID，每个项目有：

| 键 | 类型 |
| --- | --- |
| `configuration` | 含有无敏感信息材料的严格 JSON 对象 |
| `contributionExecutionModel` | 准确的 `"data_only"` 或 `"in_process"` 贡献项运行时标签；`capability_provider` 和准确的负责方 `continuity_provider` 需要 `"in_process"`，而 `resource_item`，`tool_pack` 和 `command_pack` 则需要 `"data_only"` |
| `declarationSource` | 精确 `PluginDeclarationSource` v1 对象 |
| `id` | 规范的贡献项 ID |
| `kind` | 已支持的贡献项实物标签 |
| `owner` | 规范准确负责方 ID |
| `requestedAuthorities` | 排序独有的字符串列表 |
| `required` | 布尔 |

`sourceDescriptorFingerprint` 来源于 `declarationSource`；这不是第二个存储的对等字段。项指纹成为项 v2 `reservationFingerprint`，既不含项软件包修订版本，也不含项证据。`indexFingerprint` 是宿主衍生的 inspection/conformance 标识，用于准确的消息封装；它不储存在索引内，不用作保留，也不被接受为校验级。

`contributionExecutionModel` 是软件包安全消息封装的独立决定权。它不能从 `declarationSource.kind` 中推断，也不能从负责方载荷中推断。能力提供方 factory/disposer 引用必须精确匹配；因此，来源文档可以安全地声明一个进程内 Provider 工厂，而无需做文件解码可执行文件。

### `PluginDeclaration` v2

每个声明都有：

| 键 | 类型/值 |
| --- | --- |
| `contributionId` | 规范的贡献项 ID |
| `irVersion` | 整数 `2` |
| `kind` | 确切的保留贡献项种类 |
| `owner` | 准确的预留负责方 ID |
| `payload` | 严格负责方模式 JSON 对象 |
| `pluginId` | 规范 Plugin ID |
| `reservationFingerprint` | 小写 SHA-256 来自下面的精确领域包装保留算法 |
| `sourceDescriptorFingerprint` | 小写 SHA-256 从准确的领域将来源算法拼接到下面 |
| `sourceKind` | `"document"` 或 `"in_process"`，匹配描述符 |

声明包含没有 package/revision，Product，作用域，策略组，审批，决策，回执，证据或被接受的使用域。宿主校验精确地将其三个 source/reservation 字段与选定的索引项目匹配。

### `resource_item` 载荷 v1

`resource_item` 是一种具有独立负责方控制子类型的贡献品；无资源子类型是一个 Plugin 类型，数字类型代码，能力位，可执行文件定义，工具，命令或关系图节点。其载荷有：

| 键 | 类型/值 |
| --- | --- |
| `locator` | 规范包含修订版本根相对于目录的路径 |
| `locatorKind` | 精确 `"file"` 或 `"directory"` |
| `mediaType` | 非空规范介质类型字符串 |
| `ownerNamespace` | 规范资源负责方命名空间; 精确比对声明 `owner` |
| `payloadVersion` | 整数 `1` |
| `resourceKind` | 准确的 `"skill"`，`"prompt"`，`"method"`，`"theme"`，`"asset"`或 `"source"` |
| `schemaId` | 规范负责方模式标识符 |
| `schemaVersion` | 正非布尔整数 |

`skill` 接受目录定位器或名称为 `SKILL.md` 的文件定位器；`prompt` 和 `method` 需要 Markdown 文件定位器；`theme` 需要一个 JSON 文件定位器。`asset` 和生 `source` 接受精确的定位类型，让它们的资源负责方解释所申报的 media/schema 标识。宿主解析精确比对 `locatorKind` 通过被接受的软件包的 `VerifiedRevisionHandle.entry_kind()` 不读或发布资源。

载荷搭载了没有软件包摘要，Product/scope 事实，可执行文件符号，实时描述符，注册表，巢贡献，决定权列表或复制配置指纹。其附件候选项已绑定了确切的软件包摘要和 SourceGroup 证据；指纹组可转动绑定闭合本地有效 `configurationMapFingerprint`。因此，`resource_item` 索引保留需要 `contributionExecutionModel: "data_only"` 和一个空的 `requestedAuthorities` 列表。它可由文件或飞行前的进程内来源宣布，但资源本身从未被 PLC1B-2 执行。

### 目录使用方载荷 v1

`tool_pack` 和 `command_pack` 是同级模块贡献类型，共享一个严格的目录使用方原始。外部声明型仍然是唯一的工具型对命令标签型；载荷不作为对等类型代码重复。`tool_pack` 载荷有确切的：

| 键 | 类型/值 |
| --- | --- |
| `catalogId` | 规范负责方控制工具目录标识符 |
| `catalogRevision` | 肯定非布尔绑定目录修订版本 |
| `ownerNamespace` | 规范工具负责方命名空间; 精确比对声明 `owner` |
| `payloadVersion` | 整数 `1` |
| `requirements` | 能力 ID-sorted 唯一准确的 `CapabilityRequirement` 记录列表 |
| `tools` | 非空排序的规范工具标识唯一列表 |

`command_pack` 载荷取代了这两个精确的字段，否则使用相同的记录：

| 键 | 类型/值 |
| --- | --- |
| `catalogId` | 规范负责方控制命令目录标识符 |
| `catalogRevision` | 肯定非布尔绑定目录修订版本 |
| `commands` | 非空排序的规范命令标识唯一列表 |
| `ownerNamespace` | 规范命令负责方命名空间; 精确比对声明 `owner` |
| `payloadVersion` | 整数 `1` |
| `requirements` | 能力 ID-sorted 唯一准确的 `CapabilityRequirement` 记录列表 |

每个要求都有准确的 `binding`，`capability`，`compatibleContract`，`facets` 和 `optional`。`capability` 和每个侧面都是规范识别符；`binding` 为 `"direct"` 或 `"stable_reference"`；`compatibleContract` 有精确的正非布尔整数 `minimum` 和 `maximum` 字段与 `maximum >= minimum`；`facets` 是一个非空排序的独有字符串列表；`optional` 是布尔的。这些要求方面是载荷中唯一的能力使用请求。在一个包内复制能力标识失败，而不是合并。惰性编解码器不执行中转关系图行走；PLC4 通过 Product 使用方根目录编译器将负责方正常化的要求传递给现有的关系图规划器。

一个内部 `plugin_authoring.capability_requirement` 编解码器拥有共享的契约距离和要求传输映射。能力提供方和目录使用方编解码器是其中的同级模块客户端；既不存在导入，也不存在第二个工具特有或命令特有要求 parser。

两种贡献类型都需要 `contributionExecutionModel: "data_only"` 和一个空的 `requestedAuthorities` 列表。目录 identity/revision，项目 IDs 和要求只是严格的数据。载荷包含没有激活选择，资源定位器，工具 schema/handler，命令回调，Provider，准入，注册表，服务袋，关系图，Session，可执行文件符号，软件包摘要或配置指纹。Product 选择拥有激活。PLC1B-3 是目录引用仅；未来的负责方批准的可执行文件或文件支持定义需要单独版本的负责方模式，并且不能通过这些字段走私。单独的 `resource_item` 可能持有来源字节，但不会签发工具或命令标识。

### `PluginDeclarationDocument` v1

消息封装有 `declarations` 和 `documentVersion` 的精确值，与 `documentVersion: 1` 的精确值。`declarations` 是非空的，包含精确的声明 v2 对象，并且由 `(pluginId, contributionId)` 严格排序。必须对来源号文件的完整索引闭合进行等值；Product 选择以后可能只发出其选定的候选项子集。

### `PluginExecutionApprovalSubject` v2

准确的主题字段为：

```text
ambientHostAuthority
allowedAuthorityCeiling
configurationMapFingerprint
dependencyLockDigest
entrypoint
instanceRevisionRef
packageContentDigest
packageSourceIdentity
pluginId
policyRevision
productId
requestedAuthorities
reservationClosureFingerprint
schemaVersion
scopeId
sourceDescriptorFingerprint
sourceTrustClass
sourceTrustPolicyRevision
```

严格的实地限制是：

| 键 | 类型/值 |
| --- | --- |
| `ambientHostAuthority` | 布尔来自公认的执行姿态；PLC1B `in_process` 主题为 `true` |
| `allowedAuthorityCeiling` | 排序了非空决定权字符串的独有列表 |
| `configurationMapFingerprint` | 小写 SHA-256 |
| `dependencyLockDigest` | 小写 SHA-256 |
| `entrypoint` | 准确规范包含入口从来源描述符 |
| `instanceRevisionRef` | 准确的 `{instanceId, pluginId, revision}`；非空字符串 IDs，匹配 `pluginId`，正非布尔整数修订版本 |
| `packageContentDigest` | 小写 SHA-256 |
| `packageSourceIdentity` | 非空 installation/trust 标识字符串 |
| `pluginId`、`productId`、`scopeId`、`policyRevision` | 非空规范 identity/revision 字符串 |
| `requestedAuthorities` | 排序了非空字符串的独特列表；`allowedAuthorityCeiling` 的子集 |
| `reservationClosureFingerprint` | 小写 SHA-256 |
| `schemaVersion` | 整数 `2` |
| `sourceDescriptorFingerprint` | 小写 SHA-256 |
| `sourceTrustClass`、`sourceTrustPolicyRevision` | 接受的信任快照的非空字符串 |

重复的每个主题字段均来自并必须精确匹配其一个 `PluginDeclarationSourceProposal`；调用方无法独立组装记录。本科目不含 `preflightUseId`：在接受的尝试存在之前，审批可以录制。

### `PluginExecutionDecisionRecord` v2 选择视图

严格的 PLC1B 选择视图有：

```text
decisionId
decisionRecordVersion
disposition
policyRevision
subjectDigest
subjectSchemaVersion
```

`decisionId` 和 `policyRevision` 是非空字符串，`subjectDigest` 是小写 SHA-256，`disposition` 是正 `"approved"` 或 `"denied"`，两个版本字段都是等于 `2` 的非布尔整数。策略修订版本，主题模式版本和摘要必须精确匹配被询问的主题。这是审批负责方预测的带类型的只读视图；这不是另一个审批存储或记录决定权。PAP2 提供了 `PluginApprovalDecisionRecord` 持久化的支持，必须在声明导入之前解决并消耗该通用记录。

### `PluginDeclarationEvidence` v1

`document_decoded` 的手臂有：

```text
declarationSetFingerprint
documentBytesDigest
documentSchemaVersion
evidenceVersion
kind
packageContentDigest
preflightUseId
reservationClosureFingerprint
sourceDescriptorFingerprint
sourceGroupFingerprint
sourceGroupId
```

`kind` 是 `"document_decoded"`；`evidenceVersion` 和 `documentSchemaVersion` 是等于 `1` 的非布尔整数；每个 `*Digest` 或 `*Fingerprint` 字段都是小写 SHA-256；`preflightUseId` 是 48 小写十六进制字符；和 `sourceGroupId` 为小写 SHA-256。宿主通过 `VerifiedRevisionHandle.open_file()` 读取规范字节并验证完整的闭合后构造了这个记录。其软件包、来源、闭合组，并使用与声明组精确匹配的字段；它们不是由解码器独立提供的。

未来的 `in_process_evaluated` 臂除了两个文件字段外，使用相同的常见字段，并额外包含一个准确的 `PluginExecutionConsumptionReceipt`。其 `kind` 为 `"in_process_evaluated"`。PLC1B 为失败时拒绝操作路由识别标签，但不能构造或接受这一臂；PLC3 在添加可执行文件入侵之前冻结并执行其剩余的持久化审计字段。

### 候选项指纹 v2

`PluginContributionCandidate` 带有准确的声明和证据值，而非无效的 `decisionId`。它的指纹超过了这个精确的逻辑记录：

```text
domain: "loushang.plugin-contribution-candidate/v2"
packageContentDigest
sourceGroupFingerprint
declarationFingerprint
evidenceFingerprint
```

这些输入可按固定规则从候选项中的包引用、原始声明和对应证据还原。声明或 `sourceGroupFingerprint` 已间接绑定 Plugin、Product、作用域和依赖标识，无需再复制到无法重建的同级字段。证据包含 `preflightUseId` 和 `sourceGroupId`，因此已中止或过期的获准尝试所产生的证据，不能在后续尝试中转为候选项。文档候选项的数据类和投影均不含主体、决定、执行使用记录或回执字段。PLC1B 不增加候选项的传输编解码器。

候选项构建是私有的到解析器最终敲定，并在散列前执行所有这些不变量：软件包 ref 内容摘要等于证据 `packageContentDigest`；证据是为同一声明的 SourceGroup/attempt/reservation 闭合和准确核实的批次创建的；声明指纹是批次经过验证的声明集的成员；和候选项 `sourceGroupFingerprint` 只能从证据中得出，而不是对等的调用方值。负责方准入收到此可信任的进程本地投影；任何公共架构工都不得将软件包 A，声明 A 和证据 B 结合。

## 精确指纹输入

下面的每个摘要都是一个 JSON 对象的严格规范字节中的小写 SHA-256，它的第一个上市成员只是描述：规范键排序仍然决定着字节。没有生的记录 hashing 异常。

| 名称 | 领域与精确逻辑载荷 |
| --- | --- |
| `sourceDescriptorFingerprint` | 领域 `loushang.plugin-declaration-source-descriptor/v1`; `source` = 准确来源传输记录 |
| `indexFingerprint` | 领域 `loushang.plugin-contribution-index/v2`; `index` = 准确的指数 v2 消息封装 |
| `reservationFingerprint` | 领域 `loushang.plugin-contribution-reservation/v2`; `reservation` = 准确的 v2 索引项目 |
| `reservationClosureFingerprint` | 领域 `loushang.plugin-reservation-closure/v1`; `reservations` = 贡献项- ID-sorted `{contributionId, reservationFingerprint}` 列表 |
| `configurationMapFingerprint` | 域为 `loushang.plugin-group-configuration/v1`，`configurations` 为当前 SourceProposal 或 SourceGroup 的完整预留闭包投影。编码时采用由 Product 管理的精确生效配置条目 `{configuration, contributionId, pluginId}`，按 `(pluginId, contributionId)` 排序 |
| `declarationFingerprint` | 领域 `loushang.plugin-declaration/v2`; `declaration` = 准确声明 v2 传输记录 |
| `subjectDigest` | 领域 `loushang.plugin-execution-approval-subject/v2`; `subject` = 准确对象 v2 传输记录 |
| `sourceGroupFingerprint` | 领域 `loushang.plugin-declaration-source-group/v1`; 精确字段 `allowedAuthorityCeiling`，`ambientHostAuthority`，`configurationMapFingerprint`，`dependencyLockDigest`，`instanceRevisionRef`，`packageContentDigest`，`packageSourceIdentity`，`pluginId`，`policyRevision`，`productId`，`requestedAuthorities`，`reservationClosureFingerprint`，`scopeId`，`sourceDescriptorFingerprint`，`sourceTrustClass`，`sourceTrustPolicyRevision` |
| `sourceGroupId` | 领域 `loushang.plugin-declaration-source-group-use/v1`; 精确字段 `preflightUseId`、`sourceGroupFingerprint` |
| `declarationSetFingerprint` | 域为 `loushang.plugin-declaration-set/v2`，`declarations` 为按 `(pluginId, contributionId)` 排序的 `{contributionId, declarationFingerprint, pluginId}` 列表 |
| `evidenceFingerprint` | 领域 `loushang.plugin-declaration-evidence/v1`; `evidence` = 准确证据传输记录 |
| `candidateFingerprint` | 领域 `loushang.plugin-contribution-candidate/v2`; 精确字段 `declarationFingerprint`，`evidenceFingerprint`，`packageContentDigest`，`sourceGroupFingerprint` |

重复的来源 group/Subject 字段使用主题表的精确类型和约束。此表中的所有 `*Digest`/`*Fingerprint` 值都是 64 小写十六进制字符；bul 从未被接受为整数；所有 identity/revision 字符串都是非空的；而每一个排序列表都是传输上独有的。`sourceGroupId`，证据和候选项消耗了重制的上游摘要，从未出现过非坎语化名。

每个实现固定存储在其固定的 SHA-256 十六进制旁边的完整规范 JSON 字节。候选项验证器重新计算了候选项自身 package/Declaration/Evidence 字段的所有四个逻辑输入。一个接收器从不接受由调用方提供的声明，主体，证据或候选项摘要，不通过这个表重制。

以下规范的哨兵区分了包装器算法和原始的记录散列。来源包装规范字节为：

```json
{"domain":"loushang.plugin-declaration-source-descriptor/v1","source":{"kind":"document","locator":"declarations/plugin.json","mediaType":"application/vnd.loushang.plugin-declarations+json","schemaId":"loushang.plugin-declaration-document","schemaVersion":1,"sourceVersion":1}}
```

他们的 SHA-256 是 `aec4eb58e83e5b4ee53392eee1881c358f75ca6c3d202c56c348a657edac6595`。使用该来源摘要和全零保留摘要，规范通用声明包装字节如下所示。它的不透明空载荷只是一个哈希值配置哨兵，而不是声明能力负责方准入：

```json
{"declaration":{"contributionId":"provider","irVersion":2,"kind":"capability_provider","owner":"coding.lsp","payload":{},"pluginId":"coding.lsp","reservationFingerprint":"0000000000000000000000000000000000000000000000000000000000000000","sourceDescriptorFingerprint":"aec4eb58e83e5b4ee53392eee1881c358f75ca6c3d202c56c348a657edac6595","sourceKind":"document"},"domain":"loushang.plugin-declaration/v2"}
```

他们的 SHA-256 是 `2fe5d856380b78228e5d3baeb5227598e19268f403c4765e12e99e2567381217`。主题寄点使用的可执行文件来源包装器有规范字节：

```json
{"domain":"loushang.plugin-declaration-source-descriptor/v1","source":{"entrypoint":"definition.py:define","kind":"in_process","sourceVersion":1}}
```

他们的 SHA-256 是 `c24ebbab018030bda115eee4257003ef8ac86423faa480fe158bce31fc0377b7`。完整的，跨战地验证对象的 Sentinel 规范字节为：

```json
{"domain":"loushang.plugin-execution-approval-subject/v2","subject":{"allowedAuthorityCeiling":["process.launch"],"ambientHostAuthority":true,"configurationMapFingerprint":"1111111111111111111111111111111111111111111111111111111111111111","dependencyLockDigest":"2222222222222222222222222222222222222222222222222222222222222222","entrypoint":"definition.py:define","instanceRevisionRef":{"instanceId":"coding.lsp@product","pluginId":"coding.lsp","revision":1},"packageContentDigest":"3333333333333333333333333333333333333333333333333333333333333333","packageSourceIdentity":"registry:example","pluginId":"coding.lsp","policyRevision":"policy-1","productId":"coding","requestedAuthorities":["process.launch"],"reservationClosureFingerprint":"4444444444444444444444444444444444444444444444444444444444444444","schemaVersion":2,"scopeId":"workspace","sourceDescriptorFingerprint":"c24ebbab018030bda115eee4257003ef8ac86423faa480fe158bce31fc0377b7","sourceTrustClass":"registry_signed","sourceTrustPolicyRevision":"trust-1"}}
```

他们的 SHA-256 是 `cfa8e2bbeb73cc55c4e67149c4d6bc0b452b7d93c9d76bfa2bb610a3ebd330fb`。候选项哨点规范字节为：

```json
{"declarationFingerprint":"2fe5d856380b78228e5d3baeb5227598e19268f403c4765e12e99e2567381217","domain":"loushang.plugin-contribution-candidate/v2","evidenceFingerprint":"5555555555555555555555555555555555555555555555555555555555555555","packageContentDigest":"3333333333333333333333333333333333333333333333333333333333333333","sourceGroupFingerprint":"6666666666666666666666666666666666666666666666666666666666666666"}
```

这些内容的 SHA-256 摘要为 `bab38106e94908a0e7385da2c5576aa3ce0898348a0521aec1c83d3d8732fb3c`。

## 语义指纹 v1

`PluginContributionSemanticFingerprint` 是 UPA 定义的单独的前-owner/pre 宿主符合性诊断。声明编译器是其唯一的构建器。调用方提供一台 `PluginDeclaration`；它们不能单独提供模式标识，模式版本，目录标识，目录修订版本或已经正常的载荷。编译器首先通过一个严格的类型特异性的载荷编解码器解码，精确的比对它的负责方事实，然后在散列前重新编码带类型的载荷。

版本 1 哈希值严格的规范 JSON 字节完全这个逻辑记录(在结构上而不是作为金色规范字节)：

```text
{
  "catalogRevisions": [],
  "domain": "loushang.plugin-contribution-semantic/v1",
  "kind": "resource_item",
  "owner": "resources.prompt",
  "payload": {},
  "payloadSchema": {"id": "loushang.resource.prompt", "version": 1}
}
```

空对象是说明性带类型的值位置，而不是允许性载荷。确切的投影是：

| 贡献项类别 | `payloadSchema` | `catalogRevisions` |
| --- | --- | --- |
| `resource_item` | 精确载荷 `schemaId` 和 `schemaVersion`，在精确匹配的资源负责方命名空间下 | `[]` |
| `tool_pack` | `<Declaration owner>.tool-pack`，版本等于载荷 `payloadVersion` | 确切载荷 `catalogId`/`catalogRevision` 得出的一个条目 |
| `command_pack` | `<Declaration owner>.command-pack`，版本等于载荷 `payloadVersion` | 确切载荷 `catalogId`/`catalogRevision` 得出的一个条目 |
| `capability_provider` | `<Declaration owner>.capability-provider`，版本等于载荷 `payloadVersion` | `[]` |
| `continuity_provider` | `harness.continuity.continuity-provider`，版本等于载荷 `payloadVersion` | `[]` |

目录记录的 `catalog` 和正整数 `revision` 是标识排序，并拒绝重复的标识。空目录使用总是字面上的空列表。因此，Schema 和目录事实不能通过对等参数从载荷漂移。该算法使用现有的严格的规范 JSON 编码器：排序了键，紧凑分离器，`allow_nan: false`，`ensure_ascii: true`，UTF-8 散列，没有 Unicode 正常化。

定位符为 `prompts/编码.md` 的固定 CJK 资源载荷，其规范字节如下：

```json
{"catalogRevisions":[],"domain":"loushang.plugin-contribution-semantic/v1","kind":"resource_item","owner":"resources.prompt","payload":{"locator":"prompts/\u7f16\u7801.md","locatorKind":"file","mediaType":"text/markdown","ownerNamespace":"resources.prompt","payloadVersion":1,"resourceKind":"prompt","schemaId":"loushang.resource.prompt","schemaVersion":1},"payloadSchema":{"id":"loushang.resource.prompt","version":1}}
```

他们的 SHA-256 是 `4f2924b72efe84918324a0b37a3c70921b6584a8c390d343bd702d9791e4e1b1`。否则则包含预先编组的 `café` 和将 `cafe\u0301` 哈希值分别合并到 `ca6d0cda904d6289148c26acb48996a90dcfea9012b98ab4002bd3c7b5072928` 和 `df8f5399b527fa31a2a99fac3e7fb61e04ec057ed92a1fb2e7114f767c8d1023` 的完全相同的定位器。未发音的代词在产生任何语义摘要之前，会失败严格的声明数据边界。

此诊断不包括声明的 `pluginId`/`contributionId` 消息封装字段，软件包修订版本，声明来源，保留，执行证据，Product/scope 和准入事实。带类型的载荷内部的精确语义字段仍然是载荷的一部分；编译器不剥离或重新解释它们。诊断提供标识，兼容性，选择，审批，负责方准入，目录解析，绑定或执行权限等授权项，不取代上述表中的任何指纹。完整的声明和候选项指纹仍为 source/reservation / 证据带宽。

## 预检上下文、尝试、与职责归属

PLC1B 引入了纯数据的 `PluginPreflightContextV1`，精确的 `contextVersion: 1`，非空字符串 `productId`，`scopeId`和 `policyRevision`，加上 `instanceRevisionRefs`：一个 Plugin ID-sorted 非空的 Tuple，精确的 `PluginInstanceRevisionRef` 值。Product 装配输入为每个选定的 Plugin ID 配备了精确的1名裁判员，没有额外的裁判员；重复 Plugin IDs，实例 IDs 或 refs 失败时拒绝操作。确切的分类键是 `(pluginId, instanceId, revision)`。PLC1B 验证了完整的一对一覆盖，没有发明或坚持这些值。PLC2 做出相同的标识持久化，并拥有它的生命周期而不改变其意义或指纹。

`PluginSelectionPlanV2` 是传给 `preflight()` 的唯一权威 Product 输入。它是仅在进程内使用的冻结数据类，字段恰为 `planVersion: 2`、`context`、`selectedPluginIds`、`selectedContributions`、`sourceTrustSnapshots`、`effectiveConfigurationSet` 和 `allowedAuthorityCeiling`。Plugin ID 和权限上限分别用元组表示，元素均为非空字符串，须排序且不得重复。贡献项采用精确引用，严格按 `(pluginId, contributionId)` 排序。计划只持有一个 Context，不能把 `productId`、`scopeId` 和策略作为并列参数传入。`PluginSourceTrustSnapshotV1` 仅含 `trustSnapshotVersion: 1`、`pluginId`、`packageSourceIdentity`、`sourceTrustClass`、`sourceTrustPolicyRevision` 和布尔字段 `trusted`。快照必须与已发布的绑定精确一致，并完整覆盖所选集合。只有 `trusted: true` 才能进入 `pending_approval` 或 `accepted` 状态。不受信任的来源在查询决定前就应标为 `rejected`。请求的权限是完整来源闭包中所有权限的有序并集，且必须是 Product 有序权限上限的子集。两份列表均须纳入组和 Subject 的指纹。引用、信任快照或生效配置条目有缺失、多余或重复时，拒绝该计划。已发布的包与绑定也必须按 Plugin ID 唯一对应，并恰好覆盖整个计划。SourceProposal 必须唯一，严格按 `(pluginId, sourceDescriptorFingerprint)` 排序。同一包与来源的组合键不得拆分或重复。

Product 配置负责方执行所有默认值，OEM/Product 的超载，删除，灵敏分类以及预检之前的敏感信息解析策略。PLC1B 只接收到已解冻的 `PluginEffectiveConfigurationSetV1`，与 `configurationSetVersion: 1` 和 `entries` 完全一致。每个条目都有 `configuration`，`contributionId` 和 `pluginId`；条目由 `(pluginId, contributionId)` 严格排序，并准确覆盖计划中每一个拟议来源保留的闭合的结合。对于每个 SourceProposal/SourceGroup，PLC1B 项目，来源的完全保留闭合中的条目准确，并从本地排序的投影中计算 `configurationMapFingerprint`。没有计划全局配置指纹，一个组可能不会哈希值或者保留另一个组的条目。因此，只更改 B 配置组并不改变变更组 A 的配置指纹，组指纹，主体或审批查找键，除非 A 和 B 是相同的来源闭合。PLC1B 验证和哈希值这些投影；它没有覆盖、删除、合并或敏感分类算法，不接受对等 `overlays` 参数。敏感信息值从未输入此映射。在任何筑巢深度，一个包含 `$secretRef` 的对象必须只包含该键，其值是精确标记的引用 `{"$secretRef":{"authorityClass":...,"providerId":...,"referenceId":..., "rotationEpoch":...,"secretReferenceVersion":1}}`，其中前三个值是非空字符串，而 `rotationEpoch` 是非负非布尔整数。PLC1B 拒绝标记错误的引用，但不能推断普通的 JSON 字符串是否敏感。Product 配置负责方在构建 Set 之前必须拒绝模式敏感的路径的原始值；PLC1B 集成固定图证明，负责方移交，而 PLC1B 固定图证明只有标签结构，而解析的敏感信息没有到达它的输入，摘要或诊断。

预检拥有单一的逻辑符号 `preflight(packages, bindings, plan, decision_lookup)`。`PluginExecutionDecisionLookupPort` 是审批负责方只读查找乘以准确的主体 v2/`subjectDigest`；调用方不能提供决策的 Tuple 或映射。它的严格结果是 `missing` 或 `current(DecisionRecordV2)`。审批负责方项目是该主题的最新有效、未过期、未撤销、未消耗的记录项目；负责方腐败产生多流记录是 `rejected`，有效拒绝是 `denied`，已经消费的审批是 `missing` 而不是可重复使用。在 PAP2 之前，生产 `PendingOnlyPluginExecutionDecisionLookup` 只返回 missing/pending，因此没有可执行文件来源可以产生一个被接受的令牌。私有测试双胞胎可能返回一个严格的决策 v2 视图只用来证明 pending/denied 路由和 PLC1B 混合来源中止隔离标记；它没有存储、消费、导入、回执或证据路径，无法生产装配。

其余的 PLC1B 类型是进程局部的不可变值，而不是新的传输模式。其确切的字段职责归属是：

| 记录 | 拥有的田地 |
| --- | --- |
| `PluginPreflightProposal` | 完整、权威的原始计划及按 `(pluginId, sourceDescriptorFingerprint)` 排序的 SourceProposal，不含使用 ID、终态句柄、组、预留项或门控项 |
| `PluginDeclarationSourceProposal` | 已发布的包引用、精确的来源描述符及其指纹、按贡献项 ID 排序的完整索引闭包、由 Product 管理的生效配置条目及其指纹、精确的信任快照、请求和允许的权限，以及严格符合约束的 `sourceDisposition = data_only | execution_subject(subject)`。它不持有任何已通过的 Gate |
| `PluginPreflightOutcome` | `accepted(AcceptedPluginPreflight)`; `pending_approval(subjects, diagnostics)`；`denied(diagnostics)`; 或 `rejected(diagnostics)`，没有无效的对等字段 |
| `AcceptedPluginPreflight` | `preflightUseId`，`hostBootId`( 也在本地输入为 `hostEpoch` )，单调截止时间，准确背景，身份排序的 SourceGroups 以及不透明的内部终端手柄 |
| `PluginDeclarationSourceGroup` | 使用 ID，组 ID/fingerprint，软件包 ref，来源 descriptor/fingerprint，Context/instance ref，完整 closure/fingerprint，有效 configuration/fingerprint，trust/authority 事实和一个关卡 |
| `PluginDeclarationGate` | `data_only` 没有 subject/decision 或 `execution_preflight` 只有一个主题 v2 和决策 v2 视图 |
| `PluginDeclarationReservation` | package/contribution/reservation 标识及其仅其组 ID/fingerprint 引用；不复制准入检查、主体、决策或证据 |
| `PluginDeclarationBatch` | 使用标识、组标识或指纹、按标识排序的完整声明，以及由宿主创建且与之匹配的唯一证据值 |
| `PluginContributionCandidate` | 软件包 ref，精确声明，精确证据和候选项指纹；无对等执行决策字段 |

这些字段集由冻结的数据类和严格的联合类型实现，不会另行序列化成第二套交换格式。只有 Host 能构造 Batch、Evidence 和 Candidate。

每个调用到 `preflight()` 重建提案。只要每个提议的来源要求都得到满足，它就可以在第一个调用上返回 `accepted`；一个全文件选择是生产 PLC1B 箱。结果优先事项为 `rejected > denied > pending_approval > accepted`；诊断信息汇总了胜臂内所有可确定分级的发现。缺少当前正值可执行文件决策返回 `pending_approval`。审批记录后面是另一个完整的调用，从不变更或提案的恢复。

只有 `accepted` 创建：

- 加密随机 `preflightUseId` 编码为 48 小写十六进制字符，与当前靴子中活跃和保留的墓碑 IDs 相撞；
- 一个由 32 个小写十六进制字符组成的 `hostBootId`（进程内的 `hostEpoch` 与之同值，不构成第二个身份标识），以及以单调时钟为基准的截止时间 `expiresAt`；
- 一个内部终端句柄；
- 在接受值可见之前注册的一个进程负责方到期 task/reaper；
- 准确的尝试绑定的 SourceGroups；
- 仅含 `sourceGroupId` 和 `sourceGroupFingerprint` 引用的单用途保留。

获准的 SourceGroup 独占其 `data_only` 或 `execution_preflight` 门控项。稳定的组指纹不包含本次尝试的一次性随机数，但组 ID、证据、Batch 和 Candidate 都绑定到本次尝试。完成操作要求每份证据的 `preflightUseId` 和 `sourceGroupId` 都与当前 ACTIVE_OPEN 令牌匹配，并以原子方式将这些证据的使用记录标记为终态。若不匹配，操作失败并返回 `plugin_declaration_evidence_attempt_mismatch`。

## 合计声明和终端协议

私有解析器状态和协调器使用一个线性协议：

```text
aggregate: ACTIVE_OPEN -> CLOSING_ABORT -> ABORTED
                       -> CLOSING_EXPIRE -> EXPIRED
                       -> FINALIZED
group:     PENDING -> CLAIMED -> COMPLETED | FAILED

claim(group, now):
  one lock/CAS checks ACTIVE_OPEN
  if now >= expiresAt, CAS to CLOSING_EXPIRE and join/help close
  otherwise
    marks PENDING -> CLAIMED and increments in_flight atomically
    returns one opaque PluginGroupClaimLease to the execution unit

settle(claim_lease, actual_worker_completion):
  only the execution unit's shielded completion/finally may settle
  one lock/CAS marks CLAIMED -> COMPLETED | FAILED exactly once
  decrements in_flight atomically

finalize(now):
  stage candidates privately
  CAS ACTIVE_OPEN -> FINALIZED only when now < expiresAt,
      every group COMPLETED, and in_flight == 0
  publish/return staged candidates only after the winning CAS

abort or expire:
  CAS ACTIVE_OPEN -> CLOSING_ABORT | CLOSING_EXPIRE
  reject every new group claim and execution-start permit
  request cancellation of every CLAIMED group; closer never settles for worker
  wait for each claim lease's actual completion acknowledgement
  only when in_flight == 0, complete closing state to its terminal
```

PLC1B 串行处理文档组，但沿用同一个任务认领接口。PLC3 可以并发处理可执行组，无需另设状态管理方。关闭开始后，迟到的结果只能用于诊断，不得发布。相应执行单元仍须确认已实际退出，并完成自己认领任务的收尾。发出取消请求不等于执行结束。不响应取消的工作进程会推迟进入终态，隔离的工作进程只有在确认进程已终止后才能应答。发起关闭的一方不得代为减计数。`now >= expiresAt` 即视为过期，恰好在截止时刻发起的最终确认不能成功。关闭和最终确认不会经由通用的共享 `ACTIVE` 状态竞争，两种转换都只能从 `ACTIVE_OPEN` 发起。最终确认的比较并交换操作失败时，须销毁本方私有的暂存候选项，并返回已进入终态的诊断。比较并交换成功之前，任何候选项都不得对外可见。

每个终态操作都必须在比较并交换之前读取单调时钟。达到或超过截止时间时，必须请求 `CLOSING_EXPIRE`，避免迟到的手动中止掩盖过期事实。截止时间之前，第一次成功将状态切换为正在关闭的比较并交换操作，决定关闭原因是中止还是过期。调用方取消请求不会打断关闭。后续请求进入终态的调用方须等待或协助完成同一次关闭，直到所有已认领的任务都完成收尾并写入终态墓碑记录。协调器也会在屏蔽取消的 `finally` 中请求中止或过期。如果在受理之后、移交协调器之前发生取消，或内部句柄丢失，则以进程负责方的回收机制为准。持有聚合锁期间不得执行 Approval 回调。

协调器是终端操作中唯一的调用方；解析器的私有终端端口拥有 CAS，并通过当前的宿主靴子保留终端墓碑。`CLOSING_*` 期间，声明返回 `preflight_closing`，而 finalize/abort/expire 加入关闭，然后返回准确的最终结果。重复或赛车调用定型返回 `preflight_already_finalized`，`preflight_already_aborted`或 `preflight_expired`。半导体时间为进程内截止时间的权威；壁点到期仅为诊断。以前的宿主靴子中的任何令牌返回 `preflight_expired`；PLC1B 不添加一个持久化总计存储。PLC2 可能持续 management/audit 投影，但不能成为对等终端负责方。

进程负责方强制执行 `maxActiveAttempts = 1024`、每次宿主启动期间的 `maxTerminalTombstones = 8192` 和 `maxAttemptLifetimeSeconds = 300`。回收时仅清除不再被引用的终态墓碑记录，绝不清除活动中或正在关闭的尝试。检查 ID 冲突时必须同时检查活动状态和保留的墓碑记录。回收后，依靠 192 位随机 ID 极低的碰撞概率保障唯一性，无需无限保存历史 ID。容量耗尽时，必须在发放接受令牌前拒绝请求。

## PLC1B 可执行文件边界

PLC1B 在接受任何声明输入之前扫描已接受的组合。如果有任何组为 `execution_preflight`，则协调器声明无组，接受不构建器输出或外部可执行文件声明，导入无码，一次以 `execution_not_consumed` 关闭集合为 `ABORTED`，调用最终确定0次。只有 PLC3 增加了评估器端口和可执行文件 Batch/evidence 的宿主构造。

协调器型和评估器型位于较高的 `loushang.harness.plugin_authoring` 装配层。下方的 `resources.plugins` declarations/selection 代码从不层的导入。

同一高的层正好暴露了一种生产装配条目，`PluginDeclarationHost.resolve()`。一个宿主实例构造并保留一个 Resolver/Coordinator 对。它通过 `pending_approval`，`denied` 和 `rejected`，作为其现有的不可变结果启用，但直接将 `accepted` 转移给协调器，并仅曝光 `PluginSelection` 成功。它从不写审批决定，也不返回接受的令牌到 Product 代码。因此在 PLC3 之前，一个可执行文件接受的臂仍然跟随协调器的带类型的 `execution_not_consumed` 聚合中止隔离标记。

后续的 Product 协调驱动程序 `PluginDeclarationHost.resolve_for_product()` 构造同一个 Host 并调用一次 `resolve()`。若返回待决主体，则向显式提供的 Product 签发方查询，之后最多再调用一次。签发方是必需参数。驱动程序不得自行推定已获批准、签署或消费决定、返回接受令牌，也不得直接调用预检或终态端口。现有的 `resolve()` 仍是上文所述唯一的声明组合入口。日志负责持久化，决定权仍归 Product 签发方。对于拒绝授权、拒绝受理或仍待决定的结果，继续遵守 Product 的错误和诊断契约。

PLC1B 移除或私有化当前顶级的 `build_execution_approval_subject`，`PluginPreflight`，直接 `finalize()` 和 `rollback()` 入口。调用方仅通过 `PluginPreflightOutcome` 接收拟议主题；只有协调器持有内部终端句柄。架构扫描禁止非协调器主题构造或终端调用。

## 精确版本诊断信息

PLC1B 编解码器使用这些不同的代码：

```text
unsupported_plugin_contribution_index_version
unsupported_capability_provider_declaration_payload_version
unsupported_continuity_provider_declaration_payload_version
unsupported_resource_item_declaration_payload_version
unsupported_tool_pack_declaration_payload_version
unsupported_command_pack_declaration_payload_version
unsupported_plugin_symbol_reference_version
unsupported_plugin_declaration_source_version
unsupported_plugin_declaration_ir_version
unsupported_plugin_declaration_document_version
unsupported_plugin_execution_approval_subject_version
unsupported_plugin_execution_decision_record_version
unsupported_plugin_declaration_evidence_version
```

## 准确的非版本诊断信息

有限的非版本代码是：

```text
plugin_declaration_invalid_utf8
plugin_declaration_utf8_bom
plugin_declaration_invalid_json
plugin_declaration_invalid_json_constant
plugin_declaration_duplicate_json_key
plugin_declaration_json_depth_exceeded
plugin_declaration_document_too_large
plugin_declaration_document_too_many_declarations
plugin_declaration_exact_field_mismatch
plugin_declaration_field_type_mismatch
plugin_declaration_field_value_mismatch
unsupported_plugin_declaration_source_kind
unsupported_plugin_contribution_kind
unsupported_plugin_contribution_execution_model
unsupported_resource_item_kind
unsupported_resource_item_locator_kind
unsupported_plugin_declaration_evidence_kind
plugin_contribution_index_unsorted
duplicate_plugin_contribution_identity
plugin_declaration_document_unsorted
duplicate_plugin_declaration_identity
plugin_declaration_cross_field_mismatch
plugin_declaration_closure_mismatch
plugin_declaration_noncanonical_bytes
plugin_declaration_evidence_attempt_mismatch
invalid_plugin_effective_configuration
```

映射的条件对编码是规范的，对 PLC1B 是详尽无遗的：

| 校验条件 | 精确诊断 |
| --- | --- |
| 字节不是 UTF-8 | `plugin_declaration_invalid_utf8` |
| UTF-8 BOM 已存在 | `plugin_declaration_utf8_bom` |
| JSON 语法或后面的输入无效 | `plugin_declaration_invalid_json` |
| NaN 或无穷常数存在 | `plugin_declaration_invalid_json_constant` |
| 一个对象含有重复的键 | `plugin_declaration_duplicate_json_key` |
| 筑巢超过冻结的限度 | `plugin_declaration_json_depth_exceeded` |
| 文档字节长度超过冻结限制 | `plugin_declaration_document_too_large` |
| 声明计数超过冻结的限额 | `plugin_declaration_document_too_many_declarations` |
| 支持的版本对象缺少或额外键 | `plugin_declaration_exact_field_mismatch` |
| 字段有错误的 JSON 类型，禁用无效或整数字段的布尔 | `plugin_declaration_field_type_mismatch` |
| 单个验证的字段违反其值领域，包括一个 empty/invalid 标识符，摘要 width/case，整数范围，规范包含 locator/symbol 路径或者一个字段级排序的独特列表，如 `requestedAuthorities` | `plugin_declaration_field_value_mismatch` |
| 来源的联合类型标签未知 | `unsupported_plugin_declaration_source_kind` |
| 未知的贡献项类型 | `unsupported_plugin_contribution_kind` |
| 贡献执行模型标签不明或与其贡献类型不符 | `unsupported_plugin_contribution_execution_model` |
| 资源子类型标签未知 | `unsupported_resource_item_kind` |
| 资源定位器类型标签未知 | `unsupported_resource_item_locator_kind` |
| 证据结合标签在此切片中未知或未启用 | `unsupported_plugin_declaration_evidence_kind` |
| 索引中的 `items` 未按贡献项 ID 排序 | `plugin_contribution_index_unsorted` |
| 指数包含重复贡献标识 | `duplicate_plugin_contribution_identity` |
| 文档 `declarations` 没有排序 `(pluginId, contributionId)` | `plugin_declaration_document_unsorted` |
| 文件含有重复的声明标识 | `duplicate_plugin_declaration_identity` |
| 单个有效的同行字段有异议，包括来源字段，Provider 负责方元数据对声明 owner/source 或 factory/disposer 模型对索引模型 | `plugin_declaration_cross_field_mismatch` |
| declaration/reservation/source 套不等于其完整的预期闭合 | `plugin_declaration_closure_mismatch` |
| 其它有效的文档字节不同于规范重编码 | `plugin_declaration_noncanonical_bytes` |
| 证据 attempt/group/use 标识不匹配当前接受的尝试 | `plugin_declaration_evidence_attempt_mismatch` |
| 有效的配置覆盖，条目标识或精确的 `$secretRef` 形式无效 | `invalid_plugin_effective_configuration` |

缺少版本判别字段或版本不受支持时，使用上表针对该记录指定的 `unsupported_*_version` 错误码。判别字段的 JSON 类型错误时使用 `plugin_declaration_field_type_mismatch`。针对种类、执行模型、顺序、重复项、闭包、证据中的尝试及生效配置的专用规则，优先于通用取值和跨字段规则。这样表中每种无效情况只会对应一个错误码。

解码检查顺序固定。先处理 UTF-8、BOM、JSON 和重复键错误。若存在版本判别字段，先严格检查其整数类型和版本支持情况，再检查联合类型标签，随后依次检查精确字段集、字段类型和字段值。接着执行专用的排序及重复项检查，再验证跨字段约束和闭包，最后比对规范编码的字节。对于已知但未发布的旧版索引、声明、主体、决定、能力 Provider 载荷、资源条目载荷、工具包或命令包载荷以及符号引用格式，缺少版本判别字段时，返回该记录专用的 `unsupported_*_version` 错误码，不按字段集不匹配处理。如果已提供受支持的版本却缺少同级字段，则属于字段集不匹配。因此，包含 `decisionRecordVersion: 2` 和 `subjectSchemaVersion: 1` 的决定返回 `unsupported_plugin_execution_approval_subject_version`，未标明版本的决定返回 `unsupported_plugin_execution_decision_record_version`，`evidenceVersion` 受支持但 `documentSchemaVersion` 错误的证据返回 `unsupported_plugin_declaration_document_version`。

嵌套检查的顺序也已固定。先检查索引外层结构和版本，再检查条目字段和类型、贡献项种类和模型，随后检查嵌套来源的版本、种类和跨字段约束。条目解码成功后才检查顺序、重复项和闭包。先解码通用声明，再解码负责方的载荷。资源条目载荷依次检查版本、子类型、精确字段集、字段类型、定位符种类和子类型特有的路径约束，最后检查预留项与包之间的字段关系。工具包和命令包载荷依次检查版本、精确字段集和字段类型，规范化目录及条目，解码嵌套的类型化要求，最后检查预留项与负责方之间的字段关系。嵌套要求的契约范围和能力面须在检查包要求的顺序和重复项之前解码。能力 Provider 载荷依次检查版本、字段集和字段类型、Provider 元数据、必填的工厂字段，最后检查必填但可为 null 的清理器字段。缺少清理器字段时返回 `plugin_declaration_exact_field_mismatch`，`disposer: null` 合法，工厂字段为 null 时返回 `plugin_declaration_field_type_mismatch`。

未知的联合标签不属于版本错误，应使用上文为该记录限定的确切 `unsupported_*_kind` 诊断码。PLC1B 遇到已知的 `in_process_evaluated` 证据时，必须在接受任何可执行字段之前以 `unsupported_plugin_declaration_evidence_kind` 失败。字段集合不匹配、键重复、字节形式不规范、闭包不匹配和证据与尝试不匹配分别使用不同的诊断码。清单解析器保留这些带类型的编解码错误码，绝不能统一改为 `invalid_plugin_contribution_index`。`PluginManifestError.code` 保持原嵌套错误码不变，其路径只补充清单位置。
