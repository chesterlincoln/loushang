# PLC9B · 插件软件包的安全边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9b-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9b-contract.md)（机器辅助翻译）

## 基本原则

1. 未信任的字节为数据，从不为路径名，命令，模块或构建计划。
2. 每个可写根目录都有一个负责方。软件包事务负责方型拥有 acquisition/quarantine 根目录型机车，并将已经验证过的候选项能力型机车通过不可变存储负责方型机车；双方都不重新打开调用方路径。
3. 认证，来源信息，内容完整性，档案安全性，依赖闭合和运行时准入是具有鲜明证据特征的显著声明。
4. 在使任何修订版本可选择之前验证完整的递归交付物关系图。有效的叶子不能使不完整的闭合有效。
5. 发布是不可变和摘要的地址。选择变更仅来自持久化回执，相对于准确的发布集；目录出现的不是提交。
6. 每个预算在消耗输入的同时都会被检查。取出后大小检查不能包含存档炸弹。
7. 恢复证明或重复一个幂等的状态转换。它从不猜测一个中断的操作成功，也永远不会回到一个不安全的对等点。
8. CLI，RPC，Session，启动各有一个 ingress/classification 决定权和事务负责方关卡，直接物化器路由。传输形状和调用方供应的“非 Plugin”布尔值不等于决定权。

## 职责归属与依赖边界

所接受的依赖方向是：

```text
CLI / RPC / Session / startup / direct compatibility adapter
  -> one Package lifecycle ingress + classification authority
     -> Plugin-bound or indeterminate: PLC9B Package lifecycle owner
        -> per-artifact Source Authority byte/provenance port
        -> owner-created quarantine + verified-candidate capability
        -> narrow retention-pin port
        -> neutral artifact staging + designated Plugin-root publication
        -> atomic committed-set manifest + durable Package commit receipt
     -> non-Plugin: separately accepted non-Plugin authority only

management command -> Package commit-admission port -> exact designated root ref
                   -> PluginRevisionStore returns short-lived verified handle
PluginPackageLifecycleLedger <- narrow retention evidence port
```

单曲 PLC9B 软件包生命周期负责方属于 `loushang.harness.resources.packages`，其中软件包收购和存储装配已经存在。它不属于 `foundation`，传输，Product 适配器，`plugin_management`，来源后端或公众 `loushang.plugin` 作者 SDK。

职责归属只在稳定证据边界时故意分裂：

| 职责边界 | 单曲决定权 | 明确的非决定权 |
| --- | --- | --- |
| 软件包生命周期 ingress/classification 决定权 | 将一个有类型的请求归类为 `plugin_bound`、`non_plugin` 或 `indeterminate`；绑定决策到负责方修订版本和一个输入指纹 | 运输不能分类、提交布尔、检查归档或选择回退 |
| 来源权限端口 | 认证一个根目录或依赖来源并返回版本来源信息，可用时预期为内容标识以及一个边框字节流 | 无法选择文件系统路径，提取、解析依赖，发布、绑定、启用或删除 |
| PLC9B 软件包生命周期负责方 | 自行隔离，每个预算，inspect/extract 执行，验证每个轮子和递归节点，协调 pins/staging/commit，日志阶段，发布最终回执 | 无法执行软件包代码，变更想要的启用，发明来源来源信息或删除 live 修订版本 |
| 通用制品存储进化 | 仅为惰性依赖树消耗已校验的绑定值候选项能力并发布 `VerifiedArtifactRefV1` 值 | 无法存储或指定 Plugin 根目录，提交关系图，认证来源，验证闭合，决定期望状态或返回一个可选择的实时的句柄 |
| `PluginRevisionStore` 进化 | 使用指定的根目录候选项并发布 one `PluginRevisionRefV1` 绑定在 Installation/Plugin 标识上 | 当前 digest/source 专用 `reopen` 和 final- 命名空间 `publish` 不满足软件包提交准入；存储不拥有依赖、承诺的套件、来源认证、闭合或理想的状态 |
| 闭合 v2 证据负责方 | 将每个递归节点绑在它的来源上，获取，轮子验证和发布证据加上准确的解析环境 | v1 回放记录不升级或重新解释为递归证据 |
| 软件包提交准入端口 | 证明指定的 `PluginRevisionRefV1` 是 request/operation、Product/scope、Installation/Plugin 和闭合摘要的 `CommittedPackageSetRefV1` 的根目录 | 无法承认依赖的根目录，无法接受另一个 set/operation/scope/Plugin 的混合 refs，接受原始摘要，无法接受期望状态的变更，也不能返回 uncommitted/staged 对象 |
| 端口相对于 `PluginPackageLifecycleLedger` 的狭义保留 | 准确根目录和依赖套的 obtain/transfer/release 事务和依赖固定句柄 | 软件包负责方不使用导入具体台账；台账不获取、提取、发布、选择或删除交付物 |
| 管理应用 | 校验提交准入，重新打开一个精确的稳定的 ref，并用单独授权的 install/update 命令来消耗它 | 不接受可变的来源路径，生的 digest/source 配对，实时的句柄在持久化记录中或仅推断发布的成功 |

来源特有适配器可能执行网络或局部来源只读到来源决定权端口后面。软件包负责方提供写入槽和预算；适配器流字节进入接收端，返回来源信息。他们从来没有收到隔离路径名。汇不信任由适配器提供的文件名，介质类型，大小，摘要和依赖声明，直到它验证为止。

## 单一分类决定权

未来的软件包生命周期内侵接受原命令，来源定位器，Product/scope，认证调用方上下文，并请求软件包或 Plugin 标识。它不接受调用方中的分类结果。其版本的 `PluginBoundPackageClassificationV1` 证据包含：

- 准确的决策：`plugin_bound`，`non_plugin` 或 `indeterminate`；
- 不含凭据、URL 查询或碎片的规范请求指纹和规范来源标识；
- 事实及其负责方修订版本基础：明确 Plugin 命令意图，现有 Plugin binding/history，配置来源类型，接受独立非 Plugin 决定权和策略修订版本；与
- 决策修订版本，expiry/recheck 规则和分类器 schema/epoch。

明确的 Plugin 意图或现有的 Plugin binding/history 是 `plugin_bound`。只有单独接受的非 Plugin 决定权的证据才能产生 `non_plugin`。一个文件名，URL 后缀，调用方旗，缺少绑定，当前清单或来源后端无法这样做。其他的都是 `indeterminate`。在策略明确允许时，不确定的请求可进入 PLC9B 负责方进行限值惰性检查；否则返回 `package_target_classification_indeterminate`。它从不进入遗留的安装器，惰性检查从不将字节交给安装器之后。

每个路由使用相同的分类矢量。软件包负责方在获取前和承诺设置发布前重新检查分类指纹。更改或过期的负责方事实生产 `package_target_classification_changed`；它们不能被传输补齐。

## 已版本证据 Model

以下名称冻结记录职责，而非 Python API 名称。PLC9B.0 中故意没有 Runtime 类型。

| 证据 | 所需不可变事实 |
| --- | --- |
| Plugin 绑定分类 v1 | 请求指纹，三向决策，基础事实与负责方修订版本，策略修订版本，重新检查规则，分类器时代，并编辑规范来源标识 |
| 认证来源消息封装 v1 | operation/node 标识，规范凭据无关来源标识，原产地类型，认证决策和决定权标识，请求的定位器摘要，如果声明的话，期望交付物摘要，重定向策略，策略修订版本，捕获时间和模式版本 |
| 有界获取回执 v1 | 节点标识，消息封装指纹，实际字节 digest/count，request/redirect/time 预算，终止处置，负责方汇标识和来源适配器结果；无来源路径名称或敏感信息 |
| 隔离回执 v1 | 负责方根目录标识，私有操作目录标识，每 byte/entry/path/parser/memory/time/closure/solver 预算和消费，平台正常化配置，尝试时代，创建阶段 |
| 已校验的轮子交付物 v1 | 规范分布 name/version 轮文件名及兼容标签，交付物 digest/size，规范元数据摘要，完成 RECORD 验证以及提取树摘要 |
| 已校验闭合计划 v2 | 指定根目录标识和角色，每个递归节点的规范项目标识，来源消息封装指纹，获取回执指纹，轮证据指纹，artifact/tree 摘要，正常化要求，选定边缘，标记，环境指纹，规范命令，计数以及预发布关系图摘要；还没有稳定的裁判员 |
| 依赖闭合节点 v2 | 从经过核实的对应计划节点加一个有类型的稳定发布及其存储标识中转后建造的一个不可变节点 |
| 依赖闭合锁 v2 | 指定根目录节点，每个递归不可变节点，定向边缘，标记评价，准确的解析环境指纹，规范顺序，node/set 计数以及最后的 graph/set 摘要 |
| 有类型的稳定参考器 v1 | `VerifiedArtifactRefV1` 是中性依赖专用交付物 ref，`PluginRevisionRefV1` 是指定的 Installation/Plugin 根目录's 唯一的物理稳定 ref，`CommittedPackageSetRefV1` 完全将一个根目录加依赖 ref 绑在 request/operation，Product/scope，标识，闭合摘要和提交修订版本上 |
| 保留页回执 v1 | operation/attempt，准确的根目录和依赖候选项，pin kind/owner revision/lease，acquisition/release/transfer 状态和恢复标识 |
| 留存移交回执 v1 | 移交 identity/receipt 指纹，承诺软件包 operation/receipt，准确 transaction/dependency 套固定句柄，期望命令标识和预期修订版本，尝试时代，state/revision，持久化在承诺时希望回执以及回放标识 |
| 不可变发布回执 v1 | operation/request 标识，Product/scope 和 Installation/Plugin 标识，分类与隔离指纹，指定根目录 role/ref，完整闭合 graph/set 摘要，准确有类型的稳定 refs (从未活动句柄)，承诺设置 refs，保留-pin 证据，store/root 标识，阶段序列和提交修订版本 |
| 软件包生命周期状态/失败 v1 | 主题 kind/id，operation/request 指纹，阶段，尝试时代，终态处理结果，证据引用，稳定失败 code/stage/retryability/retry domain/operator 动作，校正的限定细节和状态修订版本 |

`PluginDependencyClosureLock` v1 仍然为回放只保留其现有含义：final 软件包 - tree 摘要 + 安装的 `name==version` 事实。v1 记录从未满足 PLC9B 递归性验证，没有读取器可解码 v1 字节为闭合 v2. 不支持的未来证据版本失败时拒绝操作。

PLC9B v1 标识使用小写十六进制 SHA-256 相对于严格的 UTF-8 JSON：排序对象键，没有重复键，没有浮点，没有微不足道的白空以及精确的非敏感信息字符串。`RECORD` 轮接受 `sha256`，`sha384` 或 `sha512`；weaker/unknown 算法失败时拒绝操作和空 hash/size 只能用于 RECORD 文件及其明确允许的签名文件。解析环境覆盖每个可以变更标记或轮子兼容性选择的输入。规范的发行名称在相同的指定正常化后进行对比，而两个正常化到一个名称的交付物是终端冲突，从来就不是循环耐受或最后的写入方赢的选择。

闭合证据有两个构造边缘。`closure_verified` 在发布之前冻结了完整的 `VerifiedClosurePlanV2`，并证明所有来源，交付物，解析和关系图事实没有假装稳定的反差存在。负责方在每架候选项被上演后，从计划+有类型的 refs 中构造每架不可变闭合节点和 `DependencyClosureLockV2` 一次。文摘的证据从不进行补丁。软件包负责方然后写唯一的 `CommittedPackageSetRefV1`；中和 Plugin 根目录存储只保留决定权，以超过各自的有类型的 refs。

没有任何第二个物理根目录发布：根目录闭合节点中完全包含一个 `PluginRevisionRefV1` 及其 `PluginRevisionStore` 标识，而每个依赖节点中则完全包含一个 `VerifiedArtifactRefV1` 和中性存储标识。软件包负责方坐标为事务截面，仅清除其隔离；每个存储拥有 ref integrity/reopen，而 PLC9D 后来通过这些存储负责方拥有针授权的物理删除。

## 负责方事务与恢复

持久化阶段机型单调：

```text
accepted
  -> classified
  -> acquiring
  -> acquired
  -> inspecting
  -> extracted
  -> resolving_closure
  -> closure_verified
  -> transaction_pinned
  -> staging
  -> set_published
  -> committed
```

`rejected`，`cancelled`和 `committed` 是终端操作处置。`retryable_failure` 只终止一个编号为尝试。同一 operation/request 指纹中的重试获得一个更大的尝试时代，并恢复上次证明的证据；已更改的输入是 `package_operation_identity_conflict`。请求指纹绑定命令，Product/scope，规范凭据无关来源标识，请求标识，classification/policy 修订版本，配额配置和解析环境。一旦收购赢得了它的比较和洗牌，所有后来的尝试都必须复制同样的实际交付物摘要和证据链。

- 在未信任字节输入负责方槽之前的 `accepted` 记录固定请求指纹；`classified` 记录是单曲决定权决策。
- `acquiring` 至 `closure_verified` 只在负责方创建，私有，标识固定隔离中运行。每个归档条目在创建任何对象之前都会实现正常化和授权。
- `transaction_pinned` 在任何东西进入存储命名空间之前，在根目录和每个依赖上获得一个版本的事务披针。
- `staging` 只给不可变存储一个已校验的绑定候选项能力，而不是路径名。阶段性参考文献为负责方私有版本，管理层或当前的 digest/source API 不能重新开放。
- `set_published` 是整个关系图上的一个原子承诺集清单。该边缘之前的坠机只离开舞台，无法选择的内容。恢复重新验证了阶段标识，要么推进同一套，要么转让给证据后置的清理。目录单独存在从来不是准入。
- `committed` 可持久地绑定套装清单和事务针。只读软件包提交准入端口是唯一从指定的根目录反射到短寿命 `VerifiedRevisionHandle` 的路由。准入检查请求和操作指纹，Product/scope，Installation/Plugin 标识，指定根目录 role/ref，准确的承付套装标识和 closure/set 摘要。一个依赖，一个来自另一个集的参考或者一个错误的操作，作用域或者 Plugin 失败，而没有重新打开任何存储对象。
- 后期希望的 install/update 使用一个持久化 `RetentionHandoffReceiptV1` 状态机：`opened -> dependency_pinned -> desired_committed -> settled`(或 `aborted` 在希望的提交之前)。它首先在移交标识下获得准确的依赖的固定句柄设定，然后提交期望状态带有预期的修订版本 CAS，然后提出持久化想要的回执到保留端口。只有保留负责方以原子方式记录 `settled` 之后，它才能被释放的事务披针。没有交叉负责方原子声明：在理想提交离开事务披针外加任何获得的依赖披针之前发生坠机；理想的提交离开两套完整的固定句柄后坠毁；回放从任意边向精确的集合汇合，从不产生零点的缺口。一个被拒绝的理想 CAS aborts/releases 只有依赖的固定句柄，并保留事务的固定句柄。过期回执和并发回放无法释放或扩大。拒绝，取消或永远不选择的发布使事务指针能够被相同的恢复状态机可见。PLC9D 拥有物理交付物删除；PLC9B 拥有定界隔离清理，不能默不作声地放弃保留证据。

慢来源 I/O，解析，散列和提取从不持有日志锁。在创建隔离区之前，每个尝试会将 bytes/count 保留到全球配额上，并获得独具特色的，由负责方创建的，孤立的目录加上一个定界的 lease/fencing 时代。过期尝试只能在该精确的目录内部写到它的 lease/deadline，不能写较新的尝试的目录或任何 staged/publication 命名空间；其有界残留物仍在充电中，直至根清理成功。每个阶段附加是预期的阶段比较和游过 `(operation, request fingerprint, attempt epoch, prior journal revision)`。一个过期工作进程不能附加，更新一个租约，舞台，发布一个集或者在较新的恢复尝试获胜后提交。任何业主在召唤另一个业主时，无论是表演 I/O 还是等待租约时，都不得持有其锁。发布和后来的选择是两个截然不同的锁无关的 saga：

1. 软件包负责方执行并释放其操作阶段 CAS；调用保留端口以获取事务号针并等待负责方到释放；规范 `(store identity, typed ref)` 顺序中的调用存储，每个存储只持有并释放自己的锁；performs/releases 已承诺的套装 CAS；然后是 performs/releases，然后是操作 `committed` CAS，然后返回回执。它从来不是调用想要的应用。
2. 后期管理层的命令先通过提交准入，调用保留负责方以获得准确的依赖披针，记录 `dependency_pinned`，调用获得预期的负责方，在保留调用返回后，修订版本 CAS 又通过调用保留负责方再次通过记录 `desired_committed` 和 `settled` 和释放获得事务披针。拒绝调用，即相同的保留负责方到记录 `aborted`，释放只拒绝依赖针。

没有跨负责方锁的巢穴，每个临界区段都有界限。并发同输入尝试趋同；不同的输入拒绝；现有摘要只有在精确的候选项、set- 成员关系和存储标识重新验证后才可重新使用。

## 状态、诊断信息、与操作方动作

`PackageLifecycleFailureV1` 是一个已关闭，版本化的应用程序记录。它包含 `code`，`stage`，`retryable`，`retry_domain`，`operator_action`，`subject_kind`，`subject_id`，`operation_id`，`evidence_ref` 等编码，并有限定的编辑细节。主体类型为操作、移交回执或清理墓碑的版本和路由有类型的命令；移交主题 id 是其移交标识加回执指纹。`retry_domain` 正好是 `none`，`operation`，`handoff` 或 `cleanup` 中的一个；清理的可重试性从不重新打开或者重试终端操作。`operator_action` 正好是 `none`，`retry`，`repair`，`upgrade_runtime`，`offline_restore` 或 `review_policy` 中的一个。最初的代码集是：

| 密码类别 | 重试/动作规则 |
| --- | --- |
| `package_target_classification_indeterminate`、 `package_target_classification_changed` | 终端用于此请求；评审策略或者在负责方事实变更之后提交新的请求 |
| `package_source_unauthorized`、 `package_source_provenance_changed` | 终端; 评审策略/来源权限 |
| `package_acquisition_limit_exceeded`、 `package_operation_timed_out` | 只有在没有获得的摘要胜出时才能重新进行；同一请求的终端 |
| `package_acquisition_digest_mismatch`、 `package_artifact_identity_changed` | 终端安全失败 |
| `package_archive_malformed`、 `package_archive_path_rejected`、 `package_archive_name_collision`、 `package_archive_entry_type_rejected` | 终端交付物拒绝 |
| `package_resource_limit_exceeded`、 `package_wheel_metadata_invalid`、 `package_wheel_record_invalid`、 `package_artifact_type_rejected` | 终端交付物拒绝; 一个新的交付物需要一个新的操作 |
| `package_closure_artifact_invalid`、 `package_closure_conflict`、 `package_closure_evidence_unsupported` | 终端用于 graph/evidence 版本 |
| `package_publication_root_untrusted`、 `package_publication_collision`、 `package_commit_admission_denied` | 终端安全失败; 修复从不覆盖或允许未承诺的参考文献 |
| `package_operation_interrupted` | 可用更大的栅栏尝试时代重试 |
| `package_attempt_stale` | 终端本地拒绝过期尝试；retry/recovery 继续在已得奖的操作标识下 |
| `package_quarantine_cleanup_retryable` | 终端操作加上可重试的负责方根目录清理子状态；重试领域 `cleanup`、操作方动作 `repair` |
| `package_operation_identity_conflict` | 终端; 调用方必须使用新的操作标识 |
| `package_operation_cancelled` | 终端和操作方 -- -- 提出请求；重试是一个新的操作 |
| `package_retention_handoff_interrupted` | 可重新试验的同一移交回执的回放；精确的固定句柄仍然可见 |
| `package_desired_revision_conflict` | 终端移交中止; 期望状态和事务针保持不变 |
| `package_retention_handoff_stale` | 终端调用方拒绝，无日志或披针变更 |
| `package_runtime_epoch_unsupported` | 终端进程内; 升级运行时或离线恢复 |
| `package_route_unavailable` | 终端而 PLC9B 则已禁用；从未引用端点安装器 |

重试策略已独立检查机器。`conditional` 只有在失败证据证明所命名的条件时才成为真实；运输不会重新解释它。一个有类型的重试需要匹配对象 kind/id，并且永远不会掉到另一个领域。

<!-- plc9b-retry-policy:start -->
```text
selector | retryability | retry_domain | retry_action
package_acquisition_limit_exceeded | conditional:no_acquired_digest | operation | retry
package_operation_timed_out | conditional:no_acquired_digest | operation | retry
package_operation_interrupted | true | operation | retry
package_retention_handoff_interrupted | true | handoff | retry
package_quarantine_cleanup_retryable | true | cleanup | repair
package_attempt_stale | false | none | none
package_retention_handoff_stale | false | none | none
default | false | none | none
```
<!-- plc9b-retry-policy:end -->

每个传输在不修改代码或可重试性的情况下都会进行相同的记录项目。CLI 发出代码，操作标识和证据引用并导出 `1`；退出 `2` 仍为 parser/usage 失败，`130` 仍为用户中断。RPC 返回记录作为其结构的命令错误。Session 提出一个有类型的软件包生命周期应用程序错误携带记录。启动发出相同的诊断，并终止 Plugin-绑定或不定输入的配置；它不能静默地继续使用缺失的 Plugin。查询返回 `PackageLifecycleStatusV1`；重试，取消，修理为有类型的负责方操作，而非传输局部变更。

诊断信息，日志，指纹和摘要从不包含凭据，授权头，URL 用户-info/query/fragment，私有的注册表令牌或原始的未绑定的元数据。规范来源标识在散热前剥开那些田地。细节使用允许列表和长度限制；不透明证据参考文献用于特殊检查。

## 安全获取、检查与解包

在运行时实现被接受之前，负责方必须在每一个支持的平台上证明所有以下内容：

- request/redirect/artifact 计数，transport/decompressed 字节，条目计数，目录和闭合深度，闭合 node/edge 计数，component/total 路径长度，每 entry/aggregate 扩展，剖析器和元数据内存，CPU 和墙钟时间，依赖溶解步骤，标记操作和稀疏的文件分配都是硬性限制，同时消耗输入；
- 绝对、根目录相对、父级逆变、空的、点的、驱动、UNC、备用数据流、保留装置、跟踪 dot/space 和平台矛盾的名称在文件系统创建之前被拒绝；
- 在分离器、Unicode、大小写或平台正常化后出现重复名称和名称碰撞，在全球均被拒绝；
- 仅接受普通文件和目录；已识别的符号链接、junctions/reparse 点、设备、套接字和 FIFOs 被拒绝。没有 ZIP 额外字段有链接创建决定权，因此作为普通字节成员到达的轮 1.x 来源硬链接在实际化树上仍然不相关；
- 每个 create/open 是根相对于目录的、不跟随的，必要时是排他性的，并与钉住的负责方根目录核对；祖先或条目替换失败时拒绝操作；
- 头部不整齐、local/central 元数据不一致、重叠、截断、不支持 compression/encryption、重复记录和后面的载荷失败时拒绝操作；与
- 拒绝关闭句柄，记录证据，并且没有留下可选择的修订版本，绑定，期望的状态变更或攻击者控制的文件外部隔离。

Python 交付物是经校验的仅限轮式。负责方验证文件名，兼容标签，`WHEEL`，`METADATA`以及规范 -tree 发布之前的完整 `RECORD` 关系。缺失，错配，重复或未列出的文件被拒绝。元数据被解析为惰性字节；不引用模块导入，入口，设置脚本，构建后端，软件包管理器钩子或相邻的可执行文件。来源发行被 PLC9B 无条件拒绝。包含在服务的构造中的未来需要单独的契约，并且可能只返回一个摘要地址的轮子到这个相同的边界。

Rejected/cancelled 隔离为负责方——局部临时状态，而非交付物 GC。版本的配额配置限定了未完成的隔离计数，集合字节以及每存储的最大年龄。终态处理结果尝试即时扎根的清理；重试领域 `cleanup` 中的清理失败记录 `package_quarantine_cleanup_retryable` 保持一个有边框的 tombstone/status 投影，并在超过存储配额前挡住新的准入。修复重试只精确负责方根目录清理，从未恢复终端软件包操作。证据日志保留了绑定的 fingerprints/status，而非不可信字节；TTL 从不授权删除已实施或被钉住的不可变修订版本。操作的终端 `rejected`/`cancelled` 处置方式从未重新打开；一个单独的 `cleanup_retryable` 子状态记录清理进度和修复。

## 入口授权

同样的入侵限制适用于所有入口，包括

- Coding 和共享的 CLI queries/commands；
- RPC 软件包能力和绑定；
- Session 公共端口、外观接口转发和生命周期适应；
- `SessionPackageController` 和 `PackageOperationsRuntime` 装配；
- 启动 `PackageSourceResolver` 自动物化；与
- 直接 `PackageMaterializer` sync/check 和可变 remove/forget 扩展接口。

计算反射，动态构造的方法名称和间接可调用对象转发不得绕过入侵。每个入口将未分类的有类型的请求提交副作用前的一个入侵决定权。只有独立证明的 `non_plugin` 输入才能达到单独接受的行为。`plugin_bound` 或 `indeterminate` 进入 PLC9B 负责方或返回稳定的分类拒绝。它不能通过当前 `uv`/`pip`，Git 的检查出发布，直接的可变删除或启动自动物化路径。传输模块只能使用未来的 port/records 应用程序导入；具体物化器，后端，存储，分类器，台账以及隔离负责方仍然被禁止。

## 代次、升级与降级隔离

第一个 B 时代是离线的，失败时拒绝操作切换而不是记录，一个已经运行的预隔离标记写入方可以忽略。协调器只持有现有的普通协调锁，证明所有遗留的租约和进程注册 quiescent，快照是完整的 B 前状态，通过旧的可写入根目录名称创建了新鲜的标识被封存的 B-epoch 命名空间无法到达，写出最小的运行时隔离标记，并以原子方式切换 Product 根目录指针。只有到那时，才能开始第一个 B 事务。旧版命名空间变为只读 replay/restore 输入。如果无法证明 quescence，独家职责归属，快照耐久性或原子指针替换，则切换在不改变两个根目录的情况下中止。监事也拒绝启动前隔离标记二进制文件对抗新根目录。

这确定了在 B 事务或舞台对象之前软件包生命周期时代和最小隔离标记感知运行时与准确的新根目录标识的对比。

每个隔离标记感知进程检查来源前的时代记录和准确软件包存储根目录标识，锁文件，绑定，修订版本或隔离准入。较新的纪元、活动的不同纪元租约或未知的证据输出 `package_runtime_epoch_unsupported`；混合时代的写入方从未被允许。

一个隔离标记二进制文件前置不能用它不明白的记录安全。在任何 B occh 状态存在后直接降级是不支持的。唯一的前隔离标记恢复是离线恢复完整的前 B 软件包存储，来源配置，lock/binding 历史，期望的状态备份以及隔离标记记录，包括确切的旧版根目录指针，然后是独家的旧运行时启动。还原不写 B- och 软件包，移交，清理或 oc 日志；可选操作方审计同时位于恢复和 B 存储命名空间之外。原生固定装置证明恢复的快照字节换字节，B namespace/fence 无法从恢复的根目录和旧运行时中到达，并成功独占的运行时启动。否则操作方升级到最低隔离标记感知运行时并向前滚动。更古老的栅栏时代的碰撞恢复也拒绝在接触路径之前进行。

现存的锁文件，绑定，闭合 v1 记录以及发布的修订版本仍为 replay/retention 证据，但为 `legacy_unverified`。现有的 binding/history 是一种单向的输入，可以将一个请求分类为 `plugin_bound`；它不能证明 `non_plugin`，也不能满足 B 递归闭合，提交准入或依赖 pinning。现存的 desired/Instance/binding 状态从未静默删除，反弹，启用，禁用或声称为 B-验证。

采用需要经过认证的重新获取，在新的操作下需要完整的 B 事务。成功采用发布证据，但并不暗示变更期望，实例，绑定或授权状态。Crash/retry 使用相同的操作指纹和回执。如果无法重新获取，则所有遗留的状态仍为字节权威并可见；尝试在不隐含 rebind/enable 的情况下拒绝。未来的操作方信任导入契约明确需要单独的评审；PLC9B.0 不发明一种。升级 - > 降级拒绝 - > 滚动前，原生初始切换有实时前的隔离标记写入方拒绝，认证采用，无法重新获取，采用 crash/retry，旧状态和独家离线恢复固定装置是必须的清单案件。
