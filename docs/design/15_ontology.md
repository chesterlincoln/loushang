# 15 Ontology 本体与语义事实

Ontology 用统一的语义描述来自不同系统的事实。查询时要知道谁能修改源数据、谁记录语义事实，以及结果反映的是哪个时间点的数据。投影是按指定的来源和范围生成的只读视图。

## 示例：仓库与测试系统

假设仓库保存提交，测试系统保存构建结果。查询“当前版本是否通过测试”时，两个系统都可能有更新。只按项目名称关联最近一次成功记录，容易把昨天的结果当成今天的结论。

| 环节 | 应保留的信息 | 作用 |
| --- | --- | --- |
| 定义 | 模式标识、版本、对象和关系 | 确定一条事实如何解释 |
| 采集 | 来源实例、对象标识、所取版本 | 区分不同系统及不同时间的数据 |
| 物化 | 构建投影实际使用的各来源输入范围 | 解释跨来源查询对应哪批数据 |
| 查询 | 不可变的投影与结果 | 同一份投影可反复核查 |
| 写回（目标设计） | 状态归属、目标来源、计划与执行回执 | 由有权修改源状态的一方执行并确认 |

如果提交已更新而测试结果仍属于旧提交，查询应保留这种差异。重新构建投影无法产生从未发生的测试。

## 状态修改与工作记录

本体负责语义判断和动作计划。当前基准仅支持本体管理的事实写入。派生属性不可直接写，依赖外部写入的动作必须明确失败。读取适配器的声明不授予写入权。

目标设计要求产品显式提供具备写能力的适配器，并对操作授权。收到执行回执后，只有重新读取来源并将对应修订纳入新投影，查询才能反映这次变更。动作本身的履行情况可由 Work 记录。仅有一份可执行的计划，无从证明源状态已经变化。

## 存储兼容

Python 基准的 SQLite 物理标识为 `loushang.ontology.sqlite`，版本为 3，布局为 `source-aware-projection`。打开时检查输入范围、对象来源及其对应关系。版本、布局或来源不符合要求时拒绝加载，不能默认按旧版本读取。Rust 的互读能力须单独验证。

**设计依据**　[Ontology](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/README.md) · [状态归属](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-003-declared-state-authority-and-multi-source-materialization.md) · [写回](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-012-authority-aware-action-planning-and-product-hosted-write-back.md) · [查询与投影](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-002-ports-and-immutable-projections.md) · [SQLite 布局](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md) · [模式复核](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-007-fact-schema-revalidation-receipts.md)

---

[← HarnessWork 与 Goal](14_harnesswork.md)　·　[目录](00_index.md)　·　[会话与回合执行 →](16_session.md)
