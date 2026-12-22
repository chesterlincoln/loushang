# ARD-006 · 由产品托管的来源适配器

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-006-product-hosted-source-adapter-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-006-product-hosted-source-adapter-contract.md)（机器辅助翻译）

## 背景

Ontology 接受 `SourceBinding`，`MappedSourceInput` 和可观察到的来源头，但这些数值本身并不定义一个适配器交付物供应商申报什么或外部实现如何证明符合性。嵌入连接器注册表或执行 Ontology 内部的供应商代码会逆转子系统边界并过早引入凭据，调度和传输策略。

## 设计决策

### 1. 添加可序列化的清单，不引入注册表

`SourceAdapterManifest` v1 声明：

```text
adapter_id + adapter_version
ApplicationSchemaIdentity(application_id, schema_version)
target SchemaIdentity
one or more SourceBinding values
```

每个绑定已经提供了它的绑定标识，映射版本，稳定的决定权目标，模式标识目标，并宣布覆盖范围。清单绑定必须是独一无二的，必须全部瞄准清单模式。

清单包含没有端点，凭据，部署实例，游标，敏感信息或可执行文件加载指令。

### 2. 将执行保留在 Product 宿主中

`SourceAdapter` 是 Product 或部署装配根执行托管的结构协议：

```text
manifest
read_snapshot(binding_id) -> MappedSourceInput
observe_head(binding_id)  -> SourceInputRevision
```

Ontology 不发现，导入，调度，重试或执行适配器。宿主引用其实现，向 Ontology 提供已分离的公共价值。

### 3. 验证已分离的产出

`validate_source_adapter_outputs(...)` 是可重复使用的供应商符合性边界。对于一个清单交付，它要求：

- 精确地映射一个输入映射，每个申报的绑定有一个观测头；
- 无重复或未知的绑定 IDs；
- 输入和头映射版本等于清单绑定；
- 输入的覆盖率相当于绑定的申报覆盖率。

来源头可能比选定的输入修订版本更新。这种差异是新鲜度的合法信息，而不是符合性失败。

物化仍负责语义学-ID，决定权，值，端点以及全快照覆盖校验。适配器符合性层不重复本体编译器或物化器。

## 依赖方向

```text
Product / vendor adapter ---> ontology.source public contracts
Ontology materializer ------> detached bindings and mapped inputs
Ontology core --------------X Product, vendor package, connector runtime
```
