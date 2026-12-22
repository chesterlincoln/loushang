# ARD-004 · 模式标识、语义引用与来源输入快照

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-004-schema-identity-semantic-references-and-source-input-cuts.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-004-schema-identity-semantic-references-and-source-input-cuts.md)（机器辅助翻译）

## 背景

ARD-003 建立了软件包——局部稳定的语义 IDs，宣布为状态决定权，映射来源输入以及不可变物化切。第一个实现仍然留下三个标识缺口：

1. `SchemaIdentity` 属于投影软件包，尽管模式，事实，来源绑定，查询和存储都需要它。
2. Fact 断言通过可重命名的 API 名称来识别对象类型，属性以及链接类型。因此，Fact 批次和来源绑定可以被提交到同一个版本但不同的软件包上，除非调用方抓住错误。
3. 一个来源切记录 `binding_id + mapping_version + source_revision`，但没有精确的映射载荷或其覆盖。用不同的内容重新使用这些坐标将产生外观相等的切口，同时代表不同的投入。

未来的领域软件包生态系统将需要一个部署配置和一个多软件包锁。这些交付物还不存在。引入一个注册表，依赖解析器或合成安装的配置类型现在将创建一个没有可执行文件契约的名称。

## 设计决策

### 1. Schema 拥有 `SchemaIdentity`

`SchemaIdentity(package_id, namespace, version)` 移动到 `loushang.ontology.schema`。它是一个编译的模式中准确的标识，被事实，来源绑定，投影状态，查询和存储重用。

当前的运行时仍为单软件包。`SchemaIdentity` 不改名为部署或配置标识，也不为声明识别未来的多软件包安装。

### 2. Fact 断言使用稳定语义 IDs

Fact 契约变成模式 v2：

```text
FactRecord
  schema_identity
  subject_id
  ObjectAssertion(object_type_id)
  | PropertyAssertion(property_id, value)
  | LinkAssertion(link_type_id, target_id, properties)
  provenance and bitemporal coordinates
```

API 名称仍在服务并生成 - API 元数据。他们不是持久化 Fact 谓词。物化通过选定的编译的模式解决语义 IDs，并将当前 API 的名称发送到投影中。

每个 Fact 在一个 `FactBatch` 中必须携带相同的完整 `SchemaIdentity`。Fact 存储拒绝混合标识的日志或提交。SQLite 还要求批次标识等于其约束的模式。物化拒绝一个 Fact 选择，其标识与选定的模式不同。

此切片没有定义在线模式迁移。后期的迁移决策可以描述在较老的版本下接受的事实在较新安装的模式中如何对稳定的 IDs 进行重新验证。

### 3. 来源绑定与模式绑定

每个 `SourceBinding` 都带有完整的 `SchemaIdentity` 目标。物化器在解决任何决定权目标之前，拒绝为另一个软件包，命名空间或版本的绑定。

`MappedSourceInput` 仍与 `binding_id` 和 `mapping_version` 的绑定相连；它不重复目标标识。经验证的绑定是决定权和模式锚。

### 4. 区分当前可观测的最新版本与输入截面

观察到的来源头残骸：

```text
SourceInputRevision(binding_id, mapping_version, source_revision)
```

它回答来源是否已经进步，并且可以不读完载荷就可以得到。

已安装的物化切换为记录：

```text
SourceInputCut
  binding_id
  mapping_version
  source_revision
  payload_digest
  coverage
```

`payload_digest` 是 SHA-256 在确定性的严格上——JSON 投影在完整的映射快照上。它涵盖了规范对象 IDs，语义 IDs，来源记录和字段引用，值，有效性坐标，链接和链接属性。它没有摘要凭据，端点，传输信封或者生来源记录。

新鲜度将选定切口的修订版本坐标与观测到的头进行对比。载荷摘要是可复制坐标，而不是便宜头观测结果的要求。

### 5. 覆盖范围明确，最初范围狭窄

Mapped 来源的覆盖范围包括：

- `complete`：载荷是绑定在修订版本上申报的来源视图的完整快照；
- `partial`：载荷故意只涵盖该视图的一部分；
- `unknown`：适配器无法建立覆盖范围。

当前的全——快照物化器只接受 `complete`。`partial` 和 `unknown` 明显失败，因为遗漏和删除尚不能区分。此记录的契约不添加合并状态，CDC 或部分更新引擎。

## 依赖方向

```text
schema.identity <--- facts.model
        ^        <--- source.model
        |        <--- projection.model
        +--------<--- query contracts

projection.materializer ---> schema + facts + source
storage adapters ----------> schema + facts + projection
```

Schema 标识导入既不是事实，来源，投影，查询，也不是存储。

## 影响与取舍

收益

- 持久化事实在断言边界的 API-name 重命名中幸存下来；
- 错误的软件包和同的版本模式碰撞明显失败；
- 来源切表示精确映射的载荷，而不仅仅是声明的来源修订版本；
- 新鲜度在不下载或散开载荷的情况下仍可观测；
- 不完整的快照无法静默删除省略的来源状态。

代价

- Fact 和 FactBatch JSON 格式提前到 v2；
- 所有 Fact 生产者和来源绑定必须提供模式标识；
- 部分来源快照仍然不支持。
