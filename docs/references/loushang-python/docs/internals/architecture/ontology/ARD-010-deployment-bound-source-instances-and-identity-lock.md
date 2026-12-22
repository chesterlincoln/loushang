# ARD-010 · 部署绑定的来源实例与身份锁定

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-010-deployment-bound-source-instances-and-identity-lock.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-010-deployment-bound-source-instances-and-identity-lock.md)（机器辅助翻译）

## 背景

ARD-008 v1 先锁定一份编译后的 Schema 及其适配器清单，再选择绑定 ID。ARD-009 新增了单独保留且不可变的标识映射表。将 ERP 与维护系统作为两个数据源的参考场景暴露了以下部署歧义。

- 适配器清单只能标识兼容的软件，无法标识具体的 ERP、维护系统、仓库、省级或市级实例。
- 只凭绑定 ID 看不出读取的是哪个数据源实例。
- 配置不能证明选定的是标识映射表的哪一份确切字节内容。
- 只在 Product 代码中检查 `crosswalk.deployment_id`，无法构成部署兼容性契约。

目前没有已部署的 Ontology 配置需要兼容。继续保留 v1 会留下两种都不完整的方式来描述同一个全新部署中的选择。

## 设计决策

### 1. 将配置 v1 直接替换为 v2

唯一公认的格式是：

```text
loushang.ontology.deployment-profile/v2
```

没有 v1 读取器，别名，迁移或双重构造器。

配置 v2 包含：

```text
deployment_id
schema_lock
ordered adapter_locks
ordered source_instances
optional identity_crosswalk_lock
fact_store_ref
projection_store_ref
```

原顶级 `enabled_binding_ids` 被移除。其信息现在为来源实例选择所拥有，而不是复制。

### 2. 将具体来源实例与适配器绑定关联

每个不可变 `SourceInstanceSelection` 包含：

```text
source_instance_id
adapter_id
ordered binding_ids
```

来源实例 ID 在一个配置内是独一无二的。每个选择名称中，一个锁定的适配器，至少一个适配器宣布的绑定。在第一个整体快照设计中，绑定可以由一个来源实例精确选择；将相同的绑定与若干实例相选，需要不同的绑定实例输入坐标并推迟。

所有选中的绑定 IDs 的结合是启用的绑定集。每个锁定的适配器必须至少贡献一个选中的绑定。来源端点、凭据、数据库路径和客户端对象仍为 Product 配置；来源实例 ID 只是它们稳定的部署坐标。

### 3. 锁定不可变的 Crosswalk 标识及内容

`IdentityCrosswalkArtifactLock` 独立记录：

```text
identity_namespace
revision
content_digest
```

`lock_identity_crosswalk(...)` 来源于规范 Crosswalk JSON。配置校验接收 Product 宿主所选择的已分离的 `IdentityCrosswalkSnapshot` 并检查：

- 锁的存在或缺席同意；
- Crosswalk 部署 ID 等于配置部署 ID；
- 命名空间，修订版本和内容摘要各对齐；
- 每个 Crosswalk 条目指的是一个选中的来源 instance/binding 对。

锁是可选的，所以一个没有 Product 来源的部署或者一个适配器，其来源已经提供被接受的规范 IDs，不需要发明一个空的标识系统。当锁存在时，必须为校验提供精确的快照字节。

### 4. 校验保持独立，不执行代码

`validate_deployment_profile(...)` 仍然得到值，而不是加载器。它验证准确的 Schema，适配器，来源实例和 Crosswalk 选择并返回规范启用的 `SourceBinding` 值。它没有：

- 将来源实例 IDs 解为端点或凭据；
- 即时适配器代码；
- 打开来源或 Ontology 存储；
- 变更，查询或评审标识状态；
- 激活或切换一个部署。

Product 用经过校验的来源实例和不可变解析器构造了适配器具体，然后读作已分离的映射的快照。

### 5. 明确可复现性边界，不承诺全局事务

配置摘要证明了所选的 Schema，适配器清单，来源实例，绑定，Crosswalk 和不透明存储引用。`MaterializationCut` 证明了准确的 Fact 选择并解析了映射的来源载荷。Product 必须保留配置，Crosswalk，由此投影切合为部署证据。

投影不重复导入部署或标识，`MaterializationCut` 不重复配置或 Crosswalk 字段。外部来源数据库没有原子事务。一致性来自不可变交付物选择，适配器局部快照读数，精确地映射到载荷摘要以及清晰的来源修订版本坐标。

## 依赖方向

```text
identity -----------------------------> Foundation JSON
deployment.model ---------------------> schema.identity + Foundation JSON
deployment.validation ----------------> deployment.model + schema + source
                                       + identity

schema / source / facts / projection / query / storage -X-> deployment
schema / source / facts / projection / query / storage -X-> identity
deployment -X-> Product endpoints, credentials, Adapter implementations
```

标识仍然是下级的不可变契约。部署可验证一个标识交付物；标识并不依赖于部署。

## 影响与取舍

- 同一适配器软件包可选入不同的来源实例局，而不将其清单视为端点；
- 现为配置的记录，绑定属于来源实例；
- Crosswalk 内容漂移独立于它的人类修订版本探测；
- 未选择的实例或绑定的标识条目不能漏入部署选择；
- v1 JSON 明显失败，而不是用不完整的语义来解释；
- 配置校验仍然不能证明来源可用性或者替换适配器输出符合性。

## 与其他决策的关系

- 配置号钉上 Crosswalk 标识。Product 拥有可变配对和可变配对的评审状态. 职责归属和评审状态。
- ARD-004 和 ARD-005 仍为权威，用于映射来源切割图，操作源头，新鲜度和 SQLite 投影持久化。
- ARD-006 为 Product 托管适配器执行和已分离的输出符合性保留权威。
