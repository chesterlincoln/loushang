# ARD-006 · 由产品托管的来源适配器

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-006-product-hosted-source-adapter-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-006-product-hosted-source-adapter-contract.md)（机器辅助翻译）

## 背景

Ontology 可以接收 `SourceBinding`、`MappedSourceInput` 和可观测的数据源最新版本，但仅靠这些值无法规定供应商适配器制品应声明哪些内容，也无法让外部实现证明自己符合契约。在 Ontology 中嵌入连接器注册表或执行供应商代码会颠倒子系统的依赖方向，并过早引入凭据、调度和传输策略。

## 设计决策

### 1. 添加可序列化的清单，不引入注册表

`SourceAdapterManifest` 第 1 版声明以下内容。

```text
adapter_id + adapter_version
ApplicationSchemaIdentity(application_id, schema_version)
target SchemaIdentity
one or more SourceBinding values
```

每个绑定已经提供了它的绑定标识，映射版本，稳定的决定权目标，模式标识目标，并宣布覆盖范围。清单绑定必须是独一无二的，必须全部瞄准清单模式。

清单包含没有端点，凭据，部署实例，游标，敏感信息或可执行文件加载指令。

### 2. 将执行保留在 Product 宿主中

`SourceAdapter` 是供 Product 或部署装配根托管的适配器实现遵循的结构化协议。

```text
manifest
read_snapshot(binding_id) -> MappedSourceInput
observe_head(binding_id)  -> SourceInputRevision
```

Ontology 不发现，导入，调度，重试或执行适配器。宿主引用其实现，向 Ontology 提供已分离的公共价值。

### 3. 验证已分离的输出

`validate_source_adapter_outputs(...)` 提供可复用的供应商适配器符合性检查。每次按清单交付时，均须满足以下条件。

- 每个已声明的绑定必须恰好对应一份映射输入及一个观测到的最新版本。
- 不允许出现重复或未知的绑定 ID。
- 输入和最新版本信息所用的映射版本均须与清单绑定一致。
- 输入覆盖范围必须等于绑定声明的覆盖范围。

数据源当前的最新版本可以晚于选定输入的修订版本。该差异用于判断数据的新鲜度，不代表适配器违反契约。

语义 ID、状态管理权、值、链接端点以及整份快照覆盖范围仍由物化阶段校验。适配器符合性检查不重复实现本体编译器或物化器。

## 依赖方向

```text
Product / vendor adapter ---> ontology.source public contracts
Ontology materializer ------> detached bindings and mapped inputs
Ontology core --------------X Product, vendor package, connector runtime
```
