# PLC3 · 插件执行的信任边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-execution-trust-plc3-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-execution-trust-plc3-contract.md)（机器辅助翻译）

## 职责归属与无副作用边界

`loushang.harness.approval.plugin_execution.PluginExecutionDecisionJournal` 是 PLC3-1/2 新增并由 PLC3-3 使用的唯一持久化权威来源。每份日志只属于一个 `installation` 或 `workspace` 作用域，在 Session 关闭后仍保留。此处不复用既有的 Session 授权存储。插件管理、选择、编写、Product 适配器和 UI 均不得另行维护同等效力的决策状态。

`PluginSelectionResolver` 单独拥有 PLC3-2 内存中总开机许可。它将一个声称可执行源组线性化，对照聚合近似，但拥有没有审批决定，执行使用状态或收受。许可证类型和签发的方法是内部的，不是软件包导出。

该模块仅供内部使用，`loushang.harness.approval` 不再导出它。Approval 模块只记录权限、使用状态和不带执行能力的回执，不执行以下操作。

- 签发或校验由聚合管理的启动许可。
- 加载、导入或调用 Definition 或 Builder。
- 读取或重新打开软件包路径或 `VerifiedRevisionHandle`。
- 创建、进入、清理或替换导入域。
- 绑定、注册、发布或释放贡献项。
- 变更 Session、能力图、资源代次或模型输入。
- 增加 MCP 服务端、工具或集成路径。

协调器只在其内部架构接收 PLC3-3 评估器时才接受可执行文件组。一个没有 `PluginDeclarationHost` 的构造继续拒绝每个可执行文件组作为 `execution_not_consumed`。之后的 PLC5.1 交付使私家 `coding.lsp.default` Product 输入编辑器成为第一次生产调用方：它明确构造了 `PluginDefinitionEvaluator` 和 `PluginImportRealm`，并将评估器注入宿主。这不会造成默认可执行文件入侵或公共 SDK。核准的持久化决策仍有必要，但还不够执行权限。

## 范围与审批主体

每期查询和消耗操作都收到已冻结的 `PluginExecutionApprovalSubject` v2. 该主题仍由惰性预检从准确的软件包摘要，依赖锁，入口，来源信任，Product/scope，配置，决定权闭合，保留闭合和 `PluginInstanceRevisionRef` 中衍生出来。日志从不剖析一个清单或构造该主题。

日志的精确 `scopeId` 必须匹配对象。在决策查找或使用创建前不匹配失败。`scopeKind` 是明示的，因为一个相同的字符串标识符决不能静默将安装决定权转换成工作区决定权，反之亦然。

## 聚合启动许可

`_claim_group` 在进行中制作出一个来源组后，同一解析器可能发行一个不透明 `PluginExecutionStartPermit`。许可证只指明 `preflightUseId`、`sourceGroupId` 和 `hostBootId` 的确切数字；其 claim/permit 令牌仍为私用。它不携带决策，软件包路径，定义，贡献或运行时对象。

解析器条件锁的许可证发放和汇总关闭时竞争：

- 许可胜负：该组留在层面上，等待其解决；
- 接近或准确的截止时间胜负：许可发放失败，如 `preflight_closing`；
- 与 `plugin_execution_start_permit_consumed` 相同的声明的第二次签发失败；
- 文档组失败为 `plugin_execution_start_not_applicable`。

审批，Product，加载器或负责方回调运行均不使用，而总和锁则持有。被拒绝的许可证不能解决声明；工作进程必须安顿下来如此接近就能完成。这是一个内部竞态原始，而不是权限到导入的定义。

## 经验证的定义评估器与导入域

PLC3-3 增加了一个内部 `PluginDefinitionEvaluator` 和一个调用方负责，进程宽 `PluginImportRealm`。也不是软件包导出型层面。通用宿主不隐含地构造；命名的私有 Coding LSP Product 输入编辑器现在明确构建它们并注入评估器。带有该显式注入的协调器执行精确的序列：

```text
claim group
-> issue aggregate start permit
-> verify revision handle and dependency lock
-> preflight clean compatible realm
-> atomically consume durable decision
-> reserve exact realm/use
-> persist STARTING
-> read entrypoint bytes through VerifiedRevisionHandle.open_file()
-> compile/invoke Definition with its source-group-bound Builder
-> persist EVALUATED or FAILED_AFTER_START
-> commit or quarantine realm
-> project exact receipt and in_process_evaluated evidence
-> join every Batch and finalize once
```

在已核实的句柄读取和加载器调用之间没有等待、可变的软件包路径重新打开或 Product 回调读取。评估器不变更 `sys.path`，在 `sys.modules` 中不注册其瞬态模块，不通过可变路径加载本地辅助函数。Direct 来源导入可能使用标准库，狭义的 Harness 作者 API 以及不可变依赖锁命名的精确安装的分布式文件。相对的导入在此首个评估器臂中被拒绝。导入通过另一个模块的 Globals 或中转导入达到，使用普通的 Python 语义，不作为可执行的闭合主张。锁是兼容性契约，不是安全沙箱：进程内定义是明确宿主——等同可信，仍需要完整的审批主题；强隔离需要一个孤立的工作进程。

一个域绑定一个 `hostBootId`，序列化一个活动导入，并积累兼容的精确分布版本。不同的锁定的版本在导入之前失败。任何加载器异常或开始后的不确定性永久标记这个领域 `polluted`；没有尝试缓存清理或进程内重试。如果域保留或持久化 `STARTING` 状态转换在加载器条目之前输掉，则评估器最佳效果持续 `CANCELLED_BEFORE_START`。恢复仍然是决定权，用于任何模糊的未启动的记录。

## 持久化记录

### `PluginApprovalAuthorizationV1`

受歧视的授权记录包含：

```text
actorId
authorizationKind
authorizationVersion
source
[authorityId]
```

`authorizationVersion` 是 `1`。`authorizationKind` 为 `direct`，`retained_grant` 或 `policy_rule`。只有后两支启用载有所需的 `authorityId`。Actor/source 是结构来源信息，而不是 Product UI 措辞。敏感信息物质和生策略物品被禁止。

### `PluginApprovalDecisionRecordV1`

持久化审批负责方记录包含的正是：

```text
authorization
consumedExecutionUseId
consumptionState
decisionId
decisionRevision
disposition
expiresAtUnixMs
instanceRevisionRef
issuedAtUnixMs
pluginId
policyRevision
recordVersion
revocationEpoch
scopeId
scopeKind
sourceTrustPolicyRevision
subjectDigest
subjectKind
subjectSchemaVersion
```

`recordVersion` 为 `1`，`subjectKind` 必须精确等于 `plugin_declaration_execution`，`subjectSchemaVersion` 为 `2`。该标签表明这条记录属于 Approval 负责的 Plugin 决策中的可执行声明分支。PAP5 只能在同一日志负责方和事件联合类型上扩展，添加单独管理版本的激活分支，不得另建 Plugin 决策存储。每次都要新生成决定 ID 和执行使用 ID，均为以小写十六进制表示的 192 位值。时间采用自 Unix 纪元起算的非负毫秒数，到期时间必须严格晚于签发时间。状态如下。

```text
approved: AVAILABLE -> CONSUMED | REVOKED
denied:   DENIED
```

只有 `CONSUMED` 携带 `consumedExecutionUseId`。否定、消耗、撤销或过期的记录无法投射正决定权。

只读选择投影仍然是现有的 `PluginExecutionDecisionRecord` v2. 它只包含决策 ID，规范主题摘要，策略修订版本，`approved|denied`，决策记录版本 2 和主题模式版本 2。视图不是作为第二个决策而持续存在的。

### `ExecutionUseReservation` v1

PLC3-1 已执行，PLC3-2 保留了记录：

```text
decisionId
executionUseId
executionUseVersion
hostBootId
importRealmId
instanceRevisionRef
policyRevision
preflightUseId
revocationEpoch
sourceGroupId
sourceTrustPolicyRevision
state
subjectDigest
```

`executionUseVersion` 是 `1`。原子决策消费只产生 `CONSUMED_NOT_STARTED`。PLC3-2 通过精确的状态机推进相同的替换记录：

```text
CONSUMED_NOT_STARTED -> CANCELLED_BEFORE_START | STARTING
STARTING             -> EVALUATED | FAILED_AFTER_START
```

其它的状态转换失败时拒绝操作。每个状态转换精确匹配预期的日志修订版本，执行使用 ID，当前状态，`hostBootId` 和 `importRealmId`。它不能在变更任何其他保留区域。

### `PluginExecutionConsumptionReceiptV1`

只有与本次启动和当前导入域精确匹配的 `EVALUATED` 使用记录才能生成回执。回执由记录推导得出，不持久化，且只含以下字段。

```text
decisionId
executionUseId
hostBootId
importRealmId
instanceRevisionRef
policyRevision
preflightUseId
receiptVersion
revocationEpoch
sourceGroupId
sourceTrustPolicyRevision
state
subjectDigest
```

`receiptVersion` 是 `1`，`state` 是 `EVALUATED` 的准确位置。未启动、取消、启动或失败的使用没有回执。回执搭载无加载的模块，定义，贡献或负责方绑定，本身不是正软件包或总决定权。

### 原子日志事件

每个 JSONL 记录都有精确的 `eventKind`，`eventVersion`，`expectedJournalRevision`，`journalRevision` 和 `payload` 字段。`eventVersion` 是 `1`，`journalRevision == expectedJournalRevision + 1`，修订版本是毗连的。PLC3-1 事件仍为：

- `decision_issued`，包含完整的初始决策；
- `decision_revoked`，包含预期决策修订版本，完全替换决策，并修改 actor/source/time 来源信息；
- `execution_consumed`，包含预期决策修订版本，完整的 `CONSUMED` 替换决策及其完整的 `CONSUMED_NOT_STARTED` 保留在一个记录中。

PLC3-2 补充：

- `execution_use_transitioned`，包含确切的预期状态，完全替换预定和状态转换时间；
- `execution_uses_recovered`，包含当前宿主的靴子，恢复时间和一个排序的非空阵列的完整的 `CANCELLED_BEFORE_START` 替换。

因此，消费和保留是一回放状态转换，而不是两个附录操作。由共享的持久化日志基质修复部分最终行；完全无效的事件，修订版本间隙，孤立项状态转换，重复标识或不可回放的替换失败日志关闭。

跨启动恢复通过一个事件取消来自其他启动周期的全部 `CONSUMED_NOT_STARTED` 使用记录。重复恢复时若已无候选项，则不追加事件。本次启动中尚未开始的使用记录保持不变。恢复绝不改写 `STARTING` 或 `FAILED_AFTER_START` 记录，并将这些记录中精确的 `(hostBootId, importRealmId)` 组合标记为已污染的导入域。因此恢复只报告隔离依据，不清理模块缓存。

## 线性化与核对

发行，撤销和消费的持久化日志锁，reload/replay 获得完整的日志，精确匹配 `expectedJournalRevision`，验证和附加1事件。因此，Consume -s -revoke 有一个胜利者。输家观察修订版本冲突，必须重新阅读；它不能推断成功。

状态转换和恢复使用相同的锁和 CAS 头。状态转换取代一个事件中的一种用途。恢复替换一个事件中所有符合条件的外部启动非启动用途，一次使用绝不是一个附件。日志锁下的回执投影 reloads/replays，但不附加。发放总许可证只使用单独的解析器锁；PLC3-2 故意不引入交叉负责方锁或回调周期。

在原子消耗事件之前，日志检查：

- 准确决策 ID 和规范主题摘要；
- 持久化日志和作用域标识；
- `AVAILABLE`/核准和未过期的状态；
- 现有审批策略和来源信任策略修订版本；
- 准确的当前吊销时代；
- 精确的标的值为 Plugin 实例修订版本；
- 通过 Approval 负责方提供的校验器，检查保留的授权或策略规则是否仍然有效。

保留授权的校验由 Approval 负责方在事务内本地执行。校验器不得调用 Plugin 生命周期、聚合、导入域或 Product 代码。抛出异常或返回值并非布尔值 true 时，一律按授权已失效处理并拒绝操作。

查询是幂等的，从日志重建。它只为匹配未过期的 `AVAILABLE` 或 `DENIED` 记录返回严格的 v2 选择视图。使用、撤销、过期、错误作用域和未知的决策项目 `missing`；消耗的命令仍然报告确切的终端原因。

## PLC3 准确的错误码

| 条件 | 代码 |
| --- | --- |
| 过期 CAS 头 | `plugin_execution_journal_revision_conflict` |
| 缺席决策 | `plugin_execution_decision_missing` |
| 错误的作用域 / 主题 | `plugin_execution_decision_scope_mismatch` / `plugin_execution_decision_subject_mismatch` |
| 拒绝 / 消费 / 撤销 / 过期 | `plugin_execution_decision_denied` / `plugin_execution_decision_consumed` / `plugin_execution_decision_revoked` / `plugin_execution_decision_expired` |
| 过期策略 / 信任 / 划时代/ 保留决定权 | `plugin_execution_decision_policy_stale` / `plugin_execution_decision_trust_stale` / `plugin_execution_decision_revocation_stale` / `plugin_execution_authorization_stale` |
| 重复生成的 decision/use 标识或活动主题 | `plugin_execution_decision_identity_conflict` / `plugin_execution_use_identity_conflict` / `plugin_execution_subject_decision_active` |
| 不使用 / 过期使用状态 / 禁止使用状态转换 | `plugin_execution_use_missing` / `plugin_execution_use_state_conflict` / `plugin_execution_use_transition_invalid` |
| 错误的启动或导入域/ 无法使用回执 | `plugin_execution_import_realm_mismatch` / `plugin_execution_receipt_unavailable` |
| 状态转换或恢复时间在持久化时钟以外 | `invalid_plugin_execution_use_transition` / `invalid_plugin_execution_recovery` |
| 不支持或无效的持久化记录 | `unsupported_plugin_execution_journal_record_version` / `invalid_plugin_execution_journal_record` |
| 不可回放的完整日志 | `plugin_execution_journal_corrupt` |
| 总计近胜 / 重复 / 文档组 | `preflight_closing` / `plugin_execution_start_permit_consumed` / `plugin_execution_start_not_applicable` |
| 污染/ 繁忙/ 靴子错误 | `plugin_import_realm_polluted` / `plugin_import_realm_busy` / `plugin_import_realm_host_mismatch` |
| 锁定依赖冲突/ 不可用 | `plugin_import_dependency_conflict` / `plugin_import_dependency_unavailable` |
| 启动后定义失败 | `plugin_definition_evaluation_failed` |
