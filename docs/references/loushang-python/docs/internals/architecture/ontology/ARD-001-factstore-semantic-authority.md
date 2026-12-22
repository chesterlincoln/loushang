# ARD-001 · FactStore 与语义记录

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-001-factstore-semantic-authority.md)

## 适用范围

`FactStore` 保存已接受的语义记录。业务状态的归属按 [ARD-003](ARD-003-declared-state-authority-and-multi-source-materialization.md) 的 `StateAuthority` 声明判定。

- 本体负责的状态和已发布的语义断言通过 `FactBatch` 追加写入。批次保留来源、有效时间、记录时间和更正链。
- 外部系统负责的状态可以通过已映射、带版本的输入参与物化，无需逐属性写成 Fact。未经语义映射的外部记录不得直接作为 Fact。
- 对象、属性、关系、索引和缓存均可重建。投影只读，构建或安装失败不改变已经提交的 Fact。
- 写入必须依据状态归属选择路径。禁止通过可变对象存储直接改写投影。具体规则见 [Action 写入边界](ARD-012-authority-aware-action-planning-and-product-hosted-write-back.md)。
