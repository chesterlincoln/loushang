# PLC2 · 插件生命周期与持久状态

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc2-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc2-contract.md)（机器辅助翻译）

## 目的和切片边界

PLC2 关闭管理 - `coding.base` 成为生产 Plugin 之前的状态决定权。它分为四个独立的回滚安全片：

1. **PLC2-1 期望的状态台账** 冻结软件包修订版本，安装，期望的选择和状态转换记录；提供持久化回放、幂等性和清单修订版本比较和扫描；并持久地印发现有的 PLC1B `PluginInstanceRevisionRef` 标识。
2. **PLC2-2 管理命令核心** 位置安装，启用，禁用和移除后面一个内部的有类型的 `PluginManagementService` 和日志操作 progress/results。
3. **PLC2-3 分阶段更新** 加上软件包中转、迁移隔离标记、原子期望的选择切换和准确的 `restart_required` 结果。
4. **PLC2-4 停用和清理移交** 加上实例执行状态、负责方停用汇总、日志 ---- 拥有的软件包租约移交、恢复和修理。

PLC2-1 是故意的惰性。提交想要的选择不得运行预检，评价定义，导入 Plugin 代码，构建能力图，注册工具或命令，发布资源，变更为 Runtime 配置或 retire/delete 负责方状态。`installed_enabled` 只指想要的选择；绝不意味着运行时状态有效。

## 独立标识

PLC2-1 保留了四个标识：

| 标识 | 持久化键 | 含义 |
| --- | --- | --- |
| 软件包修订版本 | Plugin ID，可选 Plugin 版本，软件包内容摘要，依赖锁摘要，来源标识 | 不可变经核实的软件包证据；非实例或缓存状态类型 |
| 安装 | Product ID、安装作用域、作用域 ID、Plugin ID | 管理人员理想安排；非运行时负责方作用域或装配成员关系类型 |
| Plugin 实例修订版本 | 准确的 PLC1B `{instanceId, pluginId, revision}` | 一个选定的 Plugin descriptor/configuration 修订版本的来源信息管理发行 |
| 库存修订版本 | 每个承诺的状态转换正整数 | 全球期望状态台账 CAS 时钟；不是一个负责方代次 |

PLC2-1 接受的安装作用域是 `process`，`tenant` 和 `workspace`。Runtime 作用域仍然是现有的 `process`，`tenant`，`workspace`，`session`，`turn` 和 `channel` 词汇，没有崩溃为安装作用域。

`instanceId` 是不透明。使用方不能从中解析一个 Plugin 型，Product，安装作用域或决定权。台账在第一个启用安装时代和修订版本 `1` 时发布新的不透明 ID；禁用，然后可重新启用，保留 ID 并增加修订版本；删除后新安装开始一个新的安装时代，因此在修订版本 `1` 开始一个新的 ID 时代。调用方不得提供承诺的实例标识。

## 版本值记录

每个记录是严格 JSON：准确的键，原生 JSON 整数只，非空 UTF-8 字符串，小写 64 - 字符 SHA-256 值。未知的版本和未知的字段失败时拒绝操作。

### `PluginPackageRevisionRefV1`

```json
{
  "dependencyLockDigest": "<sha256>",
  "packageContentDigest": "<sha256>",
  "packageSourceIdentity": "embedded:coding.base",
  "pluginId": "coding.base",
  "pluginVersion": "1.0.0",
  "schemaVersion": 1
}
```

`pluginVersion` 可能是 `null`，因为现有的已核实的软件包清单允许一个缺席的版本。路径和可变的来源对象被禁止。

### `PluginInstallationKeyV1`

```json
{
  "installationScope": "workspace",
  "pluginId": "coding.base",
  "productId": "coding",
  "schemaVersion": 1,
  "scopeId": "workspace-1"
}
```

### `PluginDesiredSelectionV1`

所期望的状态正好是 `absent`，`installed_disabled` 和 `installed_enabled`。

```json
{
  "desiredState": "installed_enabled",
  "instanceRevisionRef": {
    "instanceId": "<opaque>",
    "pluginId": "coding.base",
    "revision": 1
  },
  "packageRevision": { "...": "PluginPackageRevisionRefV1" },
  "schemaVersion": 1
}
```

`absent` 要求两个引用都是 `null`。`installed_disabled` 需要一个软件包修订版本和一个无效的实例修订版本。`installed_enabled` 需要两个引用。所有筑巢的 Plugin IDs 必须匹配安装键。

### `PluginInstallationStateV1`

```json
{
  "installationKey": { "...": "PluginInstallationKeyV1" },
  "latestInstanceRevisionRef": {
    "instanceId": "<opaque>",
    "pluginId": "coding.base",
    "revision": 1
  },
  "schemaVersion": 1,
  "selection": { "...": "PluginDesiredSelectionV1" }
}
```

最新发布的引用被保留到禁用区，并保留一个 `absent` 墓碑，这样停用和审计的工作就可以识别前身。从 `absent` 重新安装此线程，然后再启用。只有附件的状态转换历史保留了旧的软件包修订版本；此记录不授权删除软件包。

### `PluginDesiredStateMutationV1`

```json
{
  "actorId": "operator-1",
  "approvalReference": null,
  "desiredState": "installed_enabled",
  "expectedInventoryRevision": 3,
  "idempotencyKey": "request-4",
  "installationKey": { "...": "PluginInstallationKeyV1" },
  "operationId": "operation-4",
  "packageRevision": null,
  "policyRevision": "policy-7",
  "schemaVersion": 1
}
```

请求在保留目前安装的修订版本时可能会省略 `packageRevision`。从 `absent` 安装需要它。已经安装的不同的软件包在 PLC2-1 中被拒绝，只通过 PLC2-3 级更新进入。该变更从未包含一个实例修订版本引用。

### `PluginDesiredStateTransitionV1`

每个日志行包含精确的 `recordVersion`，指定 `inventoryRevision`，`transitionKind`，即完整的变更以及完整的 `previousState`/`committedState`。允许的种类为 `install`，`enable`，`disable`，`remove` 和 `unchanged`。回放重算状态转换，并拒绝一个行，其类型或承诺的状态不能从以前的状态和变更中结果。

一个看不见的安装有规范初始状态 `absent`，没有最新的实例引用。一个 `unchanged` 请求仍然被日记账，并推进存货修订版本，因此其 operation/idempotency 结果仍然是持久化。

## 线性化、幂等性与恢复

期望状态台账是唯一的 PLC2-1 写入方型机车。在一个独家日志锁下：

1. 仅修复一个中断附件留下的不完整的 JSONL 尾端；
2. 严格解码和重放每个完整的记录；
3. 返回操作或幂等性键的重试精确值的前状态转换；
4. 拒绝键中任何一种具有不同变更的再利用；
5. 在发布标识或更改状态前，将 `expectedInventoryRevision` 与回放头进行对比；
6. 计算下一个状态和任何台账负责的实例标识；与
7. 附加，刷新缓冲区和 fsyncs 完整的状态转换在返回它之前。

失败的附件提交无。一个畸形的完整记录，非毗连的修订版本，不匹配的前身，非法的状态转换，重复的标识或无法验证的发行修订版本失败时拒绝操作。启动没有跳过此证据。快照仅由回放衍生，由安装键排序。

## PLC2-1 准确的错误码

| 条件 | 代码 |
| --- | --- |
| 不支持的 record/value 版本 | `unsupported_plugin_lifecycle_record_version` |
| wrong/unknown 字段或无效值 | `invalid_plugin_lifecycle_record` |
| 修订版本与头不同的预期库存 | `plugin_inventory_revision_conflict` |
| 幂等性键重新用于另一种变更 | `plugin_management_idempotency_conflict` |
| 操作标识重新用于另一种变更 | `plugin_management_operation_conflict` |
| 软件包修订版本 Plugin ID 与安装不同 | `plugin_package_revision_mismatch` |
| 尝试更新时没有 PLC2-3 阶段的路径 | `plugin_update_requires_staging` |
| 非法想要的 -- 状态转换 | `invalid_plugin_lifecycle_transition` |
| 实例标识发行器返回一个 invalid/already - 已发行的 ID | `plugin_instance_identity_conflict` |
| 腐败的回放链条或发行的标识 | `plugin_lifecycle_journal_corrupt` |

错误包含没有软件包字节，私有 Plugin 数据，审批敏感信息或来源凭据。

## PLC2-2 类型化管理命令核心

PLC2-2 使一个内部 `PluginManagementService` 成为 `PluginDesiredStateLedger.commit()` 中唯一的来源代码调用方。Product，CLI，RPC，UI，设置和软件包适配器仍然留在此切片之外，不得写入任何日志。服务是编排决定权，仅高于期望的状态；它不成为软件包，审批，准入，负责方发布，停用，私有数据或软件包 GC 决定权。

### `PluginManagementCommandV1`

命令将已经冻结的 PLC2-1 变更包裹起来，而不是重复它的 operation/idempotency，CAS，Product/scope，actor/policy，审批和软件包修订版本字段：

```json
{
  "action": "install",
  "commandVersion": 1,
  "mutation": { "...": "PluginDesiredStateMutationV1" }
}
```

动作正好是 `install`，`enable`，`disable`和 `remove`：

| Action | 必需的变更形状 |
| --- | --- |
| `install` | `desiredState=installed_disabled` 与非核软件包修订版本键 |
| `enable` | `desiredState=installed_enabled` 和无效软件包修订版本 |
| `disable` | `desiredState=installed_disabled` 和无效软件包修订版本 |
| `remove` | `desiredState=absent` 和无效软件包修订版本 |

安装被故意禁用默认。安装和启用是两台 CAS- 有序的命令。软件包替换从未通过 `install` 走私；一个已安装的不同修订版本仍然需要 PLC2-3 阶段更新。`install` 对已经启用的安装终止与 `plugin_installation_already_enabled`；它从来没有沉默地变成 `disable`。

### 操作事件与结果

操作日志是所希望的状态台账中唯一的附件和独立。每个严格的 `PluginManagementOperationEventV1` 包含：

- 全球正 `journalRevision` 和每操作正 `operationRevision`；
- 完全准确的命令；
- 状态 `accepted`、`running` 或 `terminal`；
- 进度码 `command_accepted`，`desired_state_committing`，`desired_state_committed`或 `desired_state_failed`；
- 赔偿状态，即 PLC2-2 中的 `not_required`；与
- 无效的终端 `PluginManagementOperationResultV1`。

事件序列是准确的：

```text
accepted(command_accepted, operationRevision=1)
  -> running(desired_state_committing, operationRevision=2)
  -> terminal(desired_state_committed|desired_state_failed,
              operationRevision=3)
```

一个成功的结果嵌入了确切承诺的 `PluginDesiredStateTransitionV1`，没有错误码。一个失败的结果有一个稳定的错误码，没有状态转换。它不包含任意的异常文本，软件包字节，敏感信息或私有的 Plugin 数据。

`pending_approval` 和 `cancelling` 仍然保留 UPA 操作 - family 状态，而非 PLC2-2 行为的假名。只有实施真正的管理 approval/cancellation 负责方和恢复协议时，它们才变得可以维持。PLC2-2 命令已经是经授权的输入，其 `approvalReference` 在出现时是来源信息而不是决定权由这个服务签发。

### 双日志的线性化与恢复

在一个独占的操作日志锁下，服务：

1. 严格说 repairs/replays 是操作日志；
2. 返回一个 operation/idempotency 重试的终端快照；
3. 拒绝键与另一命令重复使用；
4. 拒绝为同一安装的不同不完整的命令；
5. 附加物和 Fsyncs `accepted`，然后是 `running`；
6. 向 PLC2-1 台账提交命令的确切变更；与
7. 追加一条 `terminal` 记录并执行 fsync，记录成功结果或预期的领域失败。

操作锁在预期的状态台账锁之前获得；没有路径以反序方式获取它们。持有操作锁可以防止两个服务实例写入重复进度事件。台账仍然是唯一理想的——状态 CAS/Instance 标识线性化点。

两座 JSONL 文件之间故意没有原子提交的声明。台账附件离开 `accepted` 或 `running` 之前的坠机；恢复重试准确的幂等的变更。台账附件之后但终态事件之前的一次坠毁观测到相同的台账状态转换并完成操作。预期的生命周期领域拒绝会变成持久化最终失败。日志腐败或意外 infrastructure/programming 异常保持非终端和失败时拒绝操作的 recovery/repair；它从未被清洗成一个成功或永久失败的命令。

`recover()` 进程 accepted/running 操作按原接受顺序排列。在恢复完成之前，同一安装的相互冲突的命令被否决；不相关的安装工作可以继续进行。Query/list 项目只为每个操作严格回放事件，从未推断负责方运行时有效性。每个回放还需要一个终端成功，才能将准确的预期状态转换与相同的操作标识匹配；最终失败不能与已承诺的状态转换相矛盾。此交叉日志事实检查不会创建新的写入决定权或 cross- 文件原子性声明。

## PLC2-2 准确的错误码

| 条件 | 代码 |
| --- | --- |
| 不支持的 command/event/result 版本 | `unsupported_plugin_management_record_version` |
| wrong/unknown command/event/result 字段或数值 | `invalid_plugin_management_record` |
| 命令操作标识与另一个命令重用 | `plugin_management_operation_conflict` |
| 命令幂等性键与另一个命令重用 | `plugin_management_idempotency_conflict` |
| 另一个非终端命令拥有安装 | `plugin_management_installation_busy` |
| 安装会禁用一个已经启用的安装 | `plugin_installation_already_enabled` |
| 操作日志无法解码或回放 | `plugin_management_journal_corrupt` |

期望台账领域失败在终端操作结果内部保留他们的 PLC2-1 代码。基础设施异常被提升，不合成一个最终结果。

## PLC2-3 分阶段更新契约

PLC2-3 在同一个内部管理决定权中增加了一个更新事务。它仍然是惰性：中转不 materialize/import 软件包代码，检查一个实时的 Session，迁移私有数据，发布一个负责方代次或声明，一个有效的运行时已经重新启动。软件包修订版本引用是不可变经核实的——软件包证据供应给这个层，而不是权限来执行它。

### 版本与命令边界

冰冻的 PLC2-2 `PluginManagementCommandV1` 依然准确，从未学习过额外的动作。更新使用 `PluginManagementUpdateCommandV2`；版本被一个 `PluginManagementService` 接受，共用一个操作日志，操作 ID 命名空间，幂等性键命名空间和同安装繁忙的关卡。v2 命令号携带的正是：

- 操作标识、幂等性键和预期库存修订版本；
- 安装键和准确的预期当前软件包修订版本；
- 一个不同的不可变级软件包修订版本；
- 执行主体、策略和可选审批来源信息；与
- 固定动作 `update` 和 `commandVersion=2` 歧视者。

命令不选择实例修订版本，当前期望状态，迁移结果，重启结果或状态转换类型。服务来源于 CAS-protected 当前状态的这些事实。更新 `absent`，软件包 Plugin ID 错配，一个等效的目标修订版本或者一个与舞台命令的预期前身失败时拒绝操作不同的当前软件包修订版本。

### 持久化更新顺序和迁移隔离标记

v2 操作有这个精确的仅附加序列：

```text
accepted(command_accepted, operationRevision=1)
  -> running(update_staged, operationRevision=2)
  -> running(migration_fence_satisfied, operationRevision=3)
  -> running(desired_state_committing, operationRevision=4)
  -> terminal(desired_state_committed | update_restart_required |
              desired_state_failed, operationRevision=5)
```

`update_staged` 坚持完成目标，而使期望的选择不变。PLC2 没有绑定的 `PluginDataFacet` 或私有数据代次，所以唯一合法的 `PluginMigrationFenceV1` 处置是 `not_applicable_unbound`。它只声明这个惰性管理切片没有数据指针或写手租约来迁移。它决不能转换为模式兼容性或完成迁移证据。添加绑定数据负责方需要一个新的隔离标记版本和 UPA 冻结的 Product/data 负责方关卡；它无法扩大现有处置范围。

隔离标记之后，服务构造一个台账只 `PluginDesiredStateUpdateMutationV1`。理想的状态日志存储更新切换为记录版本 2 和状态转换类型 `update`；记录版本 1 没有拓宽。新的记录嵌入了确切的命令衍生变更，隔离标记，前状态并投入状态。

在操作日志锁下，然后是期望的状态台账锁，切换比较了全球清单修订版本和准确的预期当前的软件包修订版本。一个附件以原子方式取代了想要的选择中的软件包修订版本。残废的选择保持残废状态，并保留其最新的实例沿袭关系。启用选择保留并用一个修订版本推进相同的不透明实例 ID。一个失败的前提条件或附件使旧的选择不变。

没有交叉文件原子性声明。恢复从最后准确的操作修订版本恢复。重新试验记录修订版本 4 再利用相同的更新变更；想要的台账返回在切换之后但在终端操作事件之前发生崩溃时已经承诺的状态转换。

### 精确重新启动结果

更新的终端处置是 `succeeded`，`restart_required` 和 `failed`。`restart_required` 是一个成功的理想选择切换，还有运行时边界的欠款；宿主或 Session 重新启动的不是失败，也不是证据。

PLC2-3 没有 declaration/owner 准入证据用来证明安全生活声明式，隔离服务或单负责方刷新异常。因此，它适用了一个保守的确定性规则：

- 更新 `installed_disabled` 返回 `succeeded` 而不重新启动记录；
- 更新 `installed_enabled` 返回 `restart_required`，其理由代码为 `enabled_package_revision_changed`，并列出一个非空的规范更改的软件包修订版本字段。

变化场词汇依此顺序为 `pluginVersion`，`packageContentDigest`，`dependencyLockDigest` 和 `packageSourceIdentity`。未来的与负责方绑定的协议可能只从持久化 admission/import - realm 证据中缩小这一保守的结果；适配器或调用方断言不能这样做。在此之前，没有实时的负责方可以不尊重返回的重启边界而消耗新启用的修订版本。

### PLC2-3 准确的错误码

| 条件 | 代码 |
| --- | --- |
| 更新缺失的安装目标 | `plugin_update_not_installed` |
| 当前软件包修订版本与已上演的前身不同 | `plugin_update_expected_package_mismatch` |
| 命令目标等于它的预期前身 | `plugin_update_target_not_new` |
| 不支持的 v2 command/event/result/fence/update 记录版本 | 已存在的不支持的 management/lifecycle 记录代码 |
| 无效的 v2 形状、序列或交叉日志证据 | 已有的 invalid/corrupt management/lifecycle 代码 |

库存 CAS，软件包 Plugin ID，operation/idempotency 冲突与实例标识错误保留了 PLC2-1/PLC2-2 代码。

## PLC2-4 停用与清理移交

PLC2-4 分为4个回滚安全递增，因为停用协调，实例执行状态，准确的负责方结果和软件包清理属于不同的权限：

1. **PLC2-4A 停用意图移交** 持久地识别出在理想的状态切换之后被启用的实例修订版本和软件包修订版本的精确替换。
2. **PLC2-4B 负责方停用聚合** 记录不透明 owner/generation 句柄和经编辑的负责方发布的结果，不调用处置者。
3. **PLC2-4C 实例 lease/state 关卡**在 Product Plugin 宿主的收购和成员关系决定权下执行 `ACTIVE`，`DRAINING`，`REVOKING` 和 `RETIRED`。
4. **PLC2-4D 清理租约移交** 执行软件包生命周期负责方的写头清理日志，启动恢复屏障，retry/repair 证据和日志负责的软件包修订版本租约。

这一命令并不意味着管理层希望的状态拥有有效的状态。特别是 `installed_enabled` 选择和停用的意向并不能证明实例曾经是 `ACTIVE`，它进入 `DRAINING`，负责方代次停止或者软件包字节是 GC-eligible。
