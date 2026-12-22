# Ontology 本体架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/README.md)（机器辅助翻译）

## 已确认的设计方向和实现范围

[ARD-003](ARD-003-declared-state-authority-and-multi-source-materialization.md) 定义了记录多个系统的映射输入如何输入物化。状态决定权，语义记录职责归属和观测到的新鲜度是截然不同的。

已执行的 ARD-003 基础包括物化正确性(原子 Fact 选择，不可变构建坐标，明确 Fact 新鲜度和快照一致的 SQLite 读)，稳定的语义标识和宣布的状态职责归属(现在由模式 v4 和模式差异 v4 承接)，加上仅内存的来源装配和来源契约切片。他们增加了具体来源绑定，全图 object/property/link 快照，`MaterializationCut`，完整运行起源，明确决定权失败契约以及来源头新鲜度。

[ARD-004](ARD-004-schema-identity-semantic-references-and-source-input-cuts.md) 关闭了第一个运行时标识边界：模式拥有单机软件包 `SchemaIdentity`；事实和来源绑定明确针对它；Fact 断言使用稳定的语义 IDs；和选定的来源切数包括覆盖和精确的映射载荷摘要，而新鲜度则继续比较便宜的可观测头。整个快照物化只接受完整的来源覆盖。

[ARD-005](ARD-005-source-aware-sqlite-v3.md) 指定了 SQLite v3，一种回合精确来源切，`FactOrigin`，`SourceOrigin` 和 `SchemaDefaultOrigin` 的格式。ARD-006 定义了可序列的适配器清单，结构 Product 托管协议和公用输出符合性边界；Ontology 仍然没有运行供应商代码。ARD-007 允许通过按内容寻址回执对物化剪辑中记录的目标模式进行验证，以验证准确的旧模式 Fact 选择。变更集，逻辑绑定，衍生的计算来源，来源写路由，多软件包依赖配置，全 Fact 日志迁移和部署切换仍然被推迟。

ARD-009 定义了第一个可执行文件标识边界。来源记录被来源实例，绑定，记录型和来源键型标定范围；只有明确确认的解析才能成为规范 UUID。

ARD-010 定义了当前配置 v2 契约。来源实例通过锁定的适配器选择绑定，一个可选的 Crosswalk 锁验证部署，命名空间，修订版本，内容，并选择来源作用域。它仍然不装载端点，凭据，存储或适配器执行。

ARD-011 定义了纯软件包交付物和准确的依赖闭合检查。它不合并模式，解析版本，发布交付物或更改单-Schema 运行时和部署配置。

已实现 ARD-012 第二阶段中由本体负责的部分。已公布的 `ActionDefinition` 值属于汇编的 Schema v4 和软件包内容；纯规划器在排放确定性守护 Fact 批次之前验证一个精确的配置，投影保护机制和已分离的 Fact 选择。衍生的状态不可写，以来源为后端的动作明确失败，直到锁定的写法能力和 Product 托管适配器切片存在。授权仍留在 Ontology 门外。外部确认，横决定权动作，叠加，sagas 和通用副作用 DSLs 仍然被推迟。

## 运行时结构

```text
OntologyPackageArtifact --> compiled Schema ---------------------+
DeploymentProfile v2 --> validated Schema + source instances ---+
locked CrosswalkSnapshot --> Product-hosted adapter -------------+
Source system -------------> Product-hosted adapter              |
Product-hosted adapter ----> Manifest + MappedInput -------------+
                                                               |
Fact Producer -------------> FactStore --> FactSelection -------+
                                                               |
CompiledOntologySchema -----------------------------------------+
                                                               v
                                                    +-------------------+
                                                    | Pure Materializer |
                                                    +-------------------+
                                                               |
                                                               v
                                       ProjectionSnapshot + MaterializationCut
                                                               |
                                                atomic replace | read
                                                               v
                                                     ProjectionStore
                                                               |
                                                               v
                                                    QueryRequest/Result
```

物化或投影失败的替换不能取消一个接受的 Fact 批次。后期的 Fact 提交或来源修订版本从不变更已安装的快照的构建坐标。调用方通过 `evaluate_projection_freshness(...)` 将其切口与明确观测到的 Fact 和来源头进行对比。

已执行的本体拥有的 Action 路径与物化是分开的：

```text
ActionRequest + DeploymentProfile v2
ProjectionSnapshot + exact FactSelection
                |
                v
        +---------------------+
        | Pure Action Planner |
        +---------------------+
                |
                v
 OntologyFactEffect(FactBatch + expected watermark)
                |
       guarded commit
                v
            FactStore
                |
       later materialization
                v
        refreshed Projection
```

## 依赖方向

```text
schema.identity ----------------------> Foundation JSON
schema compiler/diff -----------------> schema.identity + Foundation JSON
facts.model --------------------------> schema.identity + Foundation JSON
facts.ports --------------------------> facts.model
facts.commit -------------------------> facts.model + facts.ports
source.model -------------------------> schema.identity + Foundation JSON
source.adapter -----------------------> source.model + schema.identity
identity -----------------------------> Foundation JSON
package ------------------------------> schema + Foundation JSON
deployment.model ---------------------> schema.identity + Foundation JSON
deployment.validation ----------------> deployment.model + schema + source
                                       + identity
projection.model ---------------------> schema + Foundation JSON
projection.ports ---------------------> projection.model
projection.materializer -------------> facts.ports + source
                                       + projection.model + schema
projection.revalidation -------------> facts + schema + materializer
action ------------------------------> deployment + facts + projection
                                       + schema + source
query --------------------------------> projection ports/models
storage.memory -----------------------> facts + projection ports/models
storage.sqlite -----------------------> facts + projection ports/models + schema

domain packages -X-> storage
query           -X-> storage
memory adapter  -X-> SQLite adapter
SQLite adapter  -X-> memory adapter
ontology        -X-> Harness / HarnessWork / Method / Product
schema / source / facts / projection / query / storage -X-> identity
facts / source / identity / projection / query / storage / deployment
                -X-> package
schema / source / facts / projection / query / storage / deployment
                -X-> action
```

Product 或领域适配器在需要语义类型化时可能依赖于公共 Ontology 契约。Ontology 不依赖于一个执行运行时或产品子系统。

## 数据来源的职责归属

- `schema/`：草稿，稳定的语义标识，StateAuthority 声明，编译器，不可变模式，诊断信息和差异；
- `facts/model.py`：不可变 Fact 消息封装，有类型的断言，来源信息和 FactBatch；
- `facts/ports.py`：Fact read/write 端口，稳定提交值以及原子 `FactSelection`，包括明确守卫的 Action 提交；
- `facts/commit.py`：纯提交规划，日志校验，沿袭关系校验和双时态选择；
- `source/`：不可变模式绑定的来源决定权绑定，映射 object/property/link 快照，精确的内容凹陷的切口，申报覆盖，观测到的来源修订版本坐标，适配器清单和已分离的符合性检查；没有具体连接器；
- `identity/`：不可变部署作用域明确的横道快照，来源记录标识，解析状态和一个只读解析器端口；没有匹配，评审，可变的注册表或持久化服务；
- `package/`：一个编译的 Schema，准确的软件包依赖锁，规范交付物摘要和纯闭合集校验；无注册表、版本解析器、多 Schema 装配、对齐载荷或标准载荷；
- `deployment/`：不可变 Schema/Adapter/Crosswalk 交付物锁，来源 instance/binding 选择，不透明存储引用和纯兼容性校验；无运行时加载器或部署服务；
- `action/`：严格 request/guard/plan 契约和纯本体拥有的 `SetProperty` 规划；没有存储访问、授权、来源写、Product、Harness 或 HarnessWork 执行；
- `projection/model.py`：不可变对象，属性，链接，构建状态，值源，物化切，新鲜度观测结果和快照；
- `projection/ports.py`：投影读数和原子替换；
- `projection/materializer.py`：模式校验和确定性快照建造；
- `projection/revalidation*.py`：不可变模式回执和纯校验对准目标模式的 Fact 选择；
- `query/`：不可变 requests/results，流利的构建器和引用评估器；
- `storage/memory.py`: 独立引用 Fact 与投影适配器；
- `storage/sqlite.py`：直接 SQLite Fact 和投影适配器加上物理兼容性失败。

完整的软件包刻意没有 `ontology/core/` 目录。

## SQLite v3

唯一被支持的物理标识是 `loushang.ontology.sqlite`，版本 3，与 `storage_layout=source-aware-projection`。拒绝任何其他存储版本或布局；没有 v2 兼容性读取器或迁移路径用于发展存储。

```text
ontology_metadata       ontology_schema
semantic_facts          fact_batches
projection_metadata     projection_source_inputs
projection_objects
projection_properties   projection_links
```

`authority_objects`，`mutation_journal`和 `projection_unique_values` 不是当前布局的一部分。每个投影对象，财产和链接存储都是受限制的原产地种类加上严格的种类特异性 JSON。启动重建了公共快照，并拒绝缺失的剪切，畸形起源或 origin/cut 不匹配。
