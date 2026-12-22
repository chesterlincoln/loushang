# ARD-002 · 存储端口与不可变投影

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-002-ports-immutable-projection-and-sqlite-v2.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-002-ports-and-immutable-projections.md)（机器辅助翻译）

## 设计决策

Ontology 分为领域契约、纯领域服务和适配器。

以下依赖规则必须遵守。

1. 领域包不得导入存储适配器。
2. 查询模块不得导入具体适配器。
3. 内存适配器和 SQLite 适配器不得相互导入或相互委托。
4. Ontology 不得导入 Harness、HarnessWork、Method、Product 或任何领域包。
5. `ontology.core` 不存在，也不作为兼容命名空间。

## Fact 提交边界

`facts.ports` 定义 `FactReadStore`、`FactStore`、`StoredFact`、`FactCommit`、原子性的 `FactSelection` 和稳定的冲突错误。`facts.commit` 负责以纯函数方式规划提交、校验日志与沿袭关系，并按双时态选择事实。

`prepare_fact_commit(...)` 接收显式传入的事实日志快照和已提交批次的标识，在不改变状态的情况下返回 `PreparedFactCommit`。各适配器使用各自的存储机制原子地应用该计划。

- `MemoryFactStore` 只更新自己的集合。
- `SQLiteFactStore` 在同一个 `BEGIN IMMEDIATE` 事务中完成规划和写入。

SQLite 不维护 `MemoryFactStore` 的镜像，不继承对象存储，也不调用其他适配器的私有方法。

## 投影边界

物化结果是 `ProjectionSnapshot`，不是封存的变更对象。快照只包含以下冻结值。

- `ProjectedObject`。
- `ProjectedProperty` 存储规范化 JSON 值，返回与内部存储分离的 JSON 树。
- `ProjectedLink` 存储已分离的链接属性。
- `ProjectionState` 包含不可变的构建坐标。数据源截点与来源信息遵循 [ARD-004](ARD-004-schema-identity-semantic-references-and-source-input-cuts.md)。

物化使用与外部状态分离的输入，包括原子选取的 `FactSelection` 和所有必需的映射源快照。校验范围涵盖对象类型、继承的属性声明、值类型、属性的必填和唯一性要求、链接端点类型、链接基数、必需链接及跨源冲突。物化过程不得写入 Fact 或投影存储。

`ProjectionReadStore` 是查询端口。`read_snapshot()` 捕获单份不可变图，避免多步查询混用两次并发替换的结果。`ProjectionStore` 只增加一个写操作 `replace(snapshot)`，用于安装基础设施状态，不承担业务增删改查。该操作以原子方式替换完整的在线服务图，不对外提供创建对象、设置属性、建立链接、解除链接或删除对象的命令。

物化快照时即确定有效时间和记录时间两个坐标。查询不再提供 `AsOf` 步骤，以免调用方误以为已封存的快照仍包含其他有效时间的视图。若有效时间或记录时间不同，必须使用另一份快照。

## 失败与新鲜度约束

物化和新鲜度见 [ARD-003](ARD-003-declared-state-authority-and-multi-source-materialization.md)，SQLite 物理布局见 [ARD-005](ARD-005-source-aware-sqlite-v3.md)。
