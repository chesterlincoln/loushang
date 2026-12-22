# ARD-005 · 支持多来源记录的 SQLite v3 存储

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md)（机器辅助翻译）

## 背景

ARD-003 引入的映射来源物化和 ARD-004 使每个选定的来源输入按内容寻址。记忆投影适配器可以保存这些契约，但 SQLite v2 布局只存储了以 Fact 为后端的起源，没有来源输入向量。因此，它拒绝每感知来源快照。

这种拒绝防止了无声的世系丧失，但它使已执行的多来源运行时没有持久化重启和备份路径。

## 设计决策

### 1. 将 v2 替换为一个 v3 格式

现在唯一支持的 SQLite 物理格式是：

```text
storage_format         = loushang.ontology.sqlite
storage_format_version = 3
storage_layout         = source-aware-projection
```

没有 v2 读取器，写入方，迁移命令或双格式的兼容性路径。这些存储没有部署遗留的状态；旧的开发文件被明确重制。

### 2. 持久化精确的物化数据截面

`projection_source_inputs` 存储每选定绑定个行：

```text
binding_id
mapping_version
source_revision
payload_digest
coverage
```

这些行重建精确的 `SourceInputCut` 向量。可观察的来源头仍为运行时新鲜度观测结果头，不作为投影状态坚持。

### 3. 逐项持久化来源，禁止推断

投影对象、属性和链接行存储：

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
