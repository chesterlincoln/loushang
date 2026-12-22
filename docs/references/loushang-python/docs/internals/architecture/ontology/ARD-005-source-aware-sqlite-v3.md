# ARD-005 · 支持多来源记录的 SQLite v3 存储

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md)（机器辅助翻译）

## 背景

ARD-003 引入映射源物化，ARD-004 规定按内容寻址每份选定的源输入。内存投影适配器可以满足这些契约。SQLite v2 只记录来源为 Fact 的信息，无法保存源输入向量，因此会拒绝所有带数据源信息的快照。

这项限制避免了来源链在不知情的情况下丢失，但已实现的多源运行时也因此无法通过持久化数据重启或备份。

## 设计决策

### 1. 将 v2 替换为一个 v3 格式

当前只支持以下 SQLite 物理格式。

```text
storage_format         = loushang.ontology.sqlite
storage_format_version = 3
storage_layout         = source-aware-projection
```

不提供 v2 读取器、写入器、迁移命令或双格式兼容路径。这些存储尚未作为旧版状态投入部署，旧开发文件须显式重建。

### 2. 持久化精确的物化数据截面

`projection_source_inputs` 为每个选定的绑定保存一行。

```text
binding_id
mapping_version
source_revision
payload_digest
coverage
```

这些行重建精确的 `SourceInputCut` 向量。可观察的来源头仍为运行时新鲜度观测结果头，不作为投影状态坚持。

### 3. 逐项持久化来源，禁止推断

投影的对象、属性和链接记录分别保存以下内容。

```text
origin_kind = fact | source | schema_default
origin_json = strict kind-specific JSON
```

JSON 字段不是第二个通用来源信息模型。其接受的球场由 `origin_kind` 固定，并解码为 `FactOrigin`，`SourceOrigin` 或 `SchemaDefaultOrigin` 的准确之一。额外，缺失，畸形或类型不兼容的字段失败存储校验。

`fact_id` 仍然是 Fact-后置属性和链接的无效投影便利。它必须同意 `FactOrigin`；来源后置值不包含 `fact_id`。

### 4. 保护原子快照语义

整体快照替换删除并插入来源切片，对象，属性，链接和元数据在1`BEGIN IMMEDIATE` 事务中。快照重建将一个中的全部表读作事务。一个失败的替换使得先前安装的快照和 Fact 日志没有变化。

启动校验重建公众 `ProjectionSnapshot`。其现有的不变量随后证实：

- 每个 `SourceOrigin` 引用一个选定的来源切；
- 每个 `FactOrigin` 引用一个选定的 Fact ID；
- 每个 `SchemaDefaultOrigin` 匹配已安装的模式标识；
- 模式形状，端点，值类型以及所需的限制仍然有效。

## 影响与取舍

- 内存和 SQLite 现在执行相同的感知来源投影契约。
- 恢复和 SQLite 备份保存精确的切和所有起源种类。
- v2 文件未经修改即被否决。
- 物理模式仍然是一次性服务投影，而不是商业变更决定权或来源信息事件存储。
