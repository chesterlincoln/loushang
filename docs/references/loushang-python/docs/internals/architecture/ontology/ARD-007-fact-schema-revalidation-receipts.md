# ARD-007 · 事实在新模式下的重新校验凭据

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-007-fact-schema-revalidation-receipts.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-007-fact-schema-revalidation-receipts.md)（机器辅助翻译）

## 背景

Fact v2 将每个不可变记录绑在一个完整的 `SchemaIdentity` 上。这可以防止意外的交叉模式使用，但也意味着旧的 Fact 选择不能默默地呈现给较新的模式，即使稳定的语义 IDs 能使选定的数据兼容。

更改旧的 Fact 载荷将违反仅附加的决定权。允许物化器忽略模式版本会丢弃 ARD-004 建立的标识边界。将每个模式差异 `breaking` 标签作为数据处理迁移失败也是太粗糙了：API-name 重命名正在突破生成的客户端，但对于已经使用稳定语义 IDs 的事实来说是安全的。

## 设计决策

### 1. 重新校验精确选定的独立 Fact 集合

`revalidate_fact_selection(selection, source_schema, target_schema)` 是纯操作。它首先证明了所选的事实瞄准完整的来源模式标识，来源选择仍然正确实现。然后它只生成一个内存中标识重排的视图，并通过正常的目标物化器验证视图。

最初的 Fact 记录，FactStore，模式以及安装的投影从未被修改过。

Schema 软件包沿袭关系必须匹配。命名空间变更被屏蔽了。同一完整标识下的不同模式内容无效，必须在新版本下释放。

### 2. 记录内容寻址的回执

不可变 `FactSchemaRevalidationReceipt` 包含：

```text
source and target SchemaIdentity
source and target schema content digests
exact FactSelection digest and coordinates
ordered selected Fact IDs
schema-diff change codes
accepted | blocked status
deterministic diagnostics
```

选择摘要包含序列号，规范 Fact v2 文档，水印，有效时间以及录制时间。回执摘要型为 SHA-256 型，高于规范回执 JSON。

一个被接受的回执没有诊断信息。被封锁的回执至少有一个诊断，不能授权物化。

### 3. 要求目标物化提供回执

没有回执，现有的精确模式检查保持不变。以接受的回执，物化验证目标标识和内容，选择标识，选择内容，Fact IDs 水印以及接受来源模式事实前的两个时间坐标。

已安装的 `MaterializationCut` 记录 `fact_revalidation_digest`；SQLite v3 坚持下去。`FactOrigin` 继续到引用的原不可变 Fact ID，而不是合成重写记录。

### 4. 并行保留新旧版本完成升级，避免原地变更

此契约支持安全的第一个工作流程：

```text
old FactStore + old installed projection remain readable
                 |
                 +--> exact FactSelection
                         |
                    revalidation receipt
                         |
                    build target projection in a target store
                         |
                    Product/deployment verifies before switching
```

如果重新验证或目标投影失败，则没有旧的状态改变。部署关卡开关位于 Ontology 之外，仍为后期的决策。
