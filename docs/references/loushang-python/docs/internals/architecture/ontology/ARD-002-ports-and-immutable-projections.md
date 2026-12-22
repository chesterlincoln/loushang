# ARD-002 · 存储端口与不可变投影

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-002-ports-immutable-projection-and-sqlite-v2.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-002-ports-and-immutable-projections.md)（机器辅助翻译）

## 设计决策

Ontology 分为领域契约，纯领域服务和适配器。

依赖规则是规范的：

1. 领域软件包不为导入存储适配器。
2. 查询不是导入的具体适配器。
3. 内存和 SQLite 适配器互不导入或委托给对方。
4. Ontology 不是导入 Harness，HarnessWork，Method，Product 或一个领域软件包。
5. `ontology.core` 不存在。这不是一个兼容性命名空间。

## Fact 提交边界

`facts.ports` 拥有 `FactReadStore`，`FactStore`，`StoredFact`，`FactCommit`，原子 `FactSelection` 和稳定的冲突错误。`facts.commit` 拥有纯提交规划，日志校验，直系校验和叮当选择。

`prepare_fact_commit(...)` 收到一个明确的事实日志快照并被承诺批次标识。它在不更改状态的情况下返回 `PreparedFactCommit`。每个适配器在原子上采用其自己的储存机制：

- `MemoryFactStore` 只更新自己的收藏；
- `SQLiteFactStore` 计划并写在1`BEGIN IMMEDIATE` 事务内部。

SQLite 不反射一个 `MemoryFactStore`，子类一个对象存储或者调用在另一个适配器上反射一个私有的方法。

## 投影边界

物化返回一个 `ProjectionSnapshot`，而不是一个密封的变更对象。快照仅包含冻结值：

- `ProjectedObject`；
- `ProjectedProperty`，存储规范 JSON 值并返回已分离的 JSON 树；
- `ProjectedLink`，其中存储已分离的链接属性；
- `ProjectionState` 带有不可变构建坐标。来源切和起源跟随 [ARD-004](ARD-004-schema-identity-semantic-references-and-source-input-cuts.md)。

物化使用已分离的输入，包括一个原子 `FactSelection` 和任何需要映射的来源快照。它验证对象类型，继承的属性声明，值类型，需要且独特的属性，链接端点类型，链接重要，需要链接和交叉来源冲突。它无法写入事实或投影存储。

`ProjectionReadStore` 为查询端口。`read_snapshot()` 捕捉到一个不可变关系图，所以一个多步骤查询不能混合两个并发的替换。`ProjectionStore` 只添加了一个字母操作：`replace(snapshot)`。更换是基础设施状态安装，而不是业务 CRUD。它在解剖学上取代了完整的服务关系图；没有公共创建，设置属性，链接，解链接或删除命令。

当快照实现时，将选择线粒体坐标。查询不再有一个 `AsOf` 步骤，它可能意味着一个密封的快照包含其他有效时间的视图。不同的有效或记录时间需要另一个快照。

## 失败与新鲜度约束

物化和新鲜度参见 [ARD-003](ARD-003-declared-state-authority-and-multi-source-materialization.md)，物理 SQLite 布局参见 [ARD-005](ARD-005-source-aware-sqlite-v3.md)。
