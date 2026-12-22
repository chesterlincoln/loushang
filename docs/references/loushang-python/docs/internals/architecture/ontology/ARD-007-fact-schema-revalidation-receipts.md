# ARD-007 · 事实在新模式下的重新校验凭据

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-007-fact-schema-revalidation-receipts.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-007-fact-schema-revalidation-receipts.md)（机器辅助翻译）

## 背景

Fact v2 将每条不可变记录绑定到完整的 `SchemaIdentity`，以免误用其他模式的数据。因此，即使语义 ID 保持稳定、所选数据仍然兼容，也不能在未经检查的情况下把按旧模式选出的 Fact 交给新模式。

就地改写旧 Fact 载荷会违反只追加的存储契约。允许物化器忽略模式版本，则会丢失 ARD-004 确立的标识边界。反过来，将模式差异中的每个 `breaking` 标记都视为数据迁移失败也过于粗略。例如，API 名称变更会破坏生成的客户端，却不会影响已使用稳定语义 ID 的 Fact。

## 设计决策

### 1. 重新校验精确选定的独立 Fact 集合

`revalidate_fact_selection(selection, source_schema, target_schema)` 是纯操作。它先确认选定的 Fact 对应源模式的完整标识，并验证这批数据仍能按源模式正确物化。随后仅在内存中构造重新绑定标识的视图，再通过目标模式的常规物化器校验该视图。

原始 Fact 记录、FactStore、模式和已安装的投影均不得修改。

模式包的沿袭关系必须一致。禁止更改命名空间。同一完整标识若对应不同的模式内容，则该标识无效，变更后的内容必须使用新版本发布。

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
