# ARD-003 · 状态归属声明与多源物化

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-003-declared-state-authority-and-multi-source-materialization.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-003-declared-state-authority-and-multi-source-materialization.md)（机器辅助翻译）

## 状态归属

[FactStore](ARD-001-factstore-semantic-authority.md) 保存已接受的语义记录。业务状态的归属决定了哪个系统有权接受对某个具体值的修改。经映射的数据源可以继续保有这项权限。

例如，ERP 可以继续作为项目预算的权威记录系统，同时由 Ontology 保存与该预算相关的某项监管声明。反过来，如果一份不可变、带版本的映射源输入足以重建属性值并追溯其来源，就无须为该属性再构造完整的 Fact 封装。

## 设计决策

### 1. 区分三个相互独立的维度

架构分别命名业务状态的归属、断言的产生方式和值的来源链。

```text
StateAuthority
  source-backed | ontology-owned | derived

AssertionKind
  asserted | derived | inferred

ValueOrigin
  source | fact | schema-default
```

`StateAuthority` 说明业务状态归谁管理、哪种写入契约可以修改该状态。对于 `derived`，管理权归已发布的计算契约，不归可写存储系统。`AssertionKind` 说明语义断言是如何产生的。`ValueOrigin` 说明投影值来自哪份不可变输入。

前两个维度都使用 `derived` 一词，但含义不同。StateAuthority 为 `derived` 的临时值不属于 Fact，因此没有 `AssertionKind`。若将该值发布为 Fact，该 Fact 必须使用 `AssertionKind.DERIVED`。反过来，派生 Fact 并不声明它所描述状态的 `StateAuthority`，后者仍由模式单独声明。

FactStore 仍然是其申报的作用域内记录的语义记录决定权。它不改名为 `StateAuthority` 或与之混淆。

### 2. 按操作粒度声明状态归属

决定权可声明为：

- 对象存在；
- 对象属性；
- 链接实例类别。

初始实现允许每个可写状态的一个初级决定权。如果多个来源提供相同的状态且没有发布解析策略，则物化报告存在冲突，而不是由适配器顺序，摄入时间或附带存储顺序选择。

决定权三个类别具有这些最小含义：

- `source-backed`：一个外部系统拥有状态。来源刷新可以替换映射的基值。未来的 Action 不能像来源所证实的那样，提交为本地值；它需要单独申报的来源写入或管理下的编辑策略。
- `ontology-owned`：没有外部来源拥有状态。接受变更是通过 Ontology 的语义写契约而提交的，幸存来源刷新。
- `derived`：已公布的逻辑计算状态。它不能直接编辑；调用方变更其输入或发布新的逻辑版本。

以来源为后端的动作的顺序，确认，重叠和核对语义被推迟到后期的 Action 回写 ARD。此决策不要求每个来源备份编辑到调用一个外部系统，也不引入一个管理的编辑存储。

### 3. 给语义定义稳定标识

来源绑定和生成的 APIs 不得依赖于可重命名的显示或 API 名称。因此，被公布的对象类型，属性以及链接类型需要明确软件包局部稳定 ID。一个全球可溶解的标识由软件包命名空间加那个稳定的 ID 组成。

名称，标签，别名，生成的 API 名称仍为元数据版本。映射，决定权声明和世系是指稳定的 IDs。然后可以区分重命名与去除，然后添加。

### 4. 将已映射的来源输入作为一等物化输入

Ontology 拥有一个映射来源输入的纯契约。数据库，API，CDC，文件和 SaaS 适配器具体属于 Product 或部署集成层。

最低来源输入标识是：

```text
MappedSourceInput
  binding_id
  mapping_version
  source_revision
  payload:
    immutable mapped snapshot
    | immutable mapped change set + base_revision
```

契约不需要原始的来源数据复制到 Ontology 中。它确实需要不可变或内容地址的输入，可以复制选定的对象、属性和链接值。只有当其底座修订版本和所需的不可变链具备时，变更集才能再生产。一个既不暴露一个稳定的修订版本，又不披露可复制的快照或变更链的连接器报告覆盖度不明，而不是声称有当前数据。

Product 或部署集成负责保留或重新获得所安装的切数所命名的映射输入，只要它保证了可重建性。Ontology 拥有输入标识和校验契约，而不是原始的来源保留系统。如果无法再获得所需的输入，诊断信息报告可重建性为未知或退化，而不是静默削弱重建保证。

应用版本映射将来源记录标识解析为规范对象 ID，并保留备用键。身份未确定的记录须保持分离，直到明确作出身份解析决定。不得使用显示名称作为合并键。

### 5. 保留 FactStore 并缩小其职责范围

FactStore 仍适用于：

- 本体拥有的状态；
- 由人、Agent 或规则发布的重要语义断言；
- 需要独立的双时态有效性、证据、更正机制或监管追溯记录的条目；
- 具有独立语义生命周期的声明衍生物或推断物；
- 后来的决策和结果语义记录中，他们自己的 ARDs 选择了这个持久化模型。

FactStore 不需要用于：

- 未映射的生来源记录；
- 完整的来源表机床每场机械复制件；
- 日志、点击流、高频遥测或文件正文；
- 普通来源从一个版本映射的输入可复制的后置值；
- 用于重算的廉价和确定性的瞬间衍生值；
- 投影，索引和缓存。

未来的建模仍可考虑由数据源支持的事实。若某个来源值具有独立的双时态或审计生命周期，且值得承担相应成本，绑定可选择将该值转为事实。当前物化器不接受此类事实来表示由数据源支持的状态。相关契约留待后续显式定义，不应将其视作普遍适用的数据摄取规则。

### 6. 固定不可变的选择结果与数据截面

Fact 物化首先获得一个原子选择：

```text
FactSelection
  facts
  fact_watermark
  valid_at
  recorded_at
```

记忆在1锁下捕捉到。SQLite 在一栏下将其捕获为事务。物化器消耗不可变选择，不再读取活动 FactStore。

多输入物化记录准确的输入组合：

```text
MaterializationCut
  schema_identity
  source_inputs[(binding_id, mapping_version, source_revision)]
  fact_watermark
  valid_at
  recorded_at
```

这是一个修订版本向量，而不是一个声明，不相关的来源系统共享一个全球事务。第一个实现只需要足够的结构来复制和比较削减；它不需要分布式同步平台。

### 7. 将投影标识与观测到的新鲜度分离

不可变 `ProjectionState` 描述了所建的：

```text
ProjectionState
  schema_identity
  projection_version
  materialization_cut
  built_at
```

一个单独的运行时值描述目前观察到的：

```text
ProjectionFreshness
  status: current | stale | unknown | degraded
  observed_source_heads
  observed_fact_watermark
  observed_at
  diagnostics
```

提交 Fact 或观察新的来源修订版本不变更已安装的快照构建坐标。查询或协调器将快照数据截面与观测头进行对比。每查询依赖感知新鲜度可在以后添加；初始契约可报告投影全局状态。

最初的新鲜度评估器是纯的：它的输入是不可变快照切，当前的 Fact 水印以及来源头观测结果由 Product 或部署集成提供。缺失的来源头观测结果输出 `unknown`；Ontology 没有从证据的缺失中推断 `current`。

ProjectionStore 安装验证快照结构和单调投影版本，而不是新鲜度通过适配器——局部知识。调用方可能要求安装之前的当前数据截面，但是它通过同样明确比较契约的内存和 SQLite 来进行。SQLite 与 FactStore 合用同一地点不得创建存储适配器无法执行的隐藏覆盖检查。

SQLite 必须在同一个读事务内重建投影。内存和 SQLite 两种实现均须通过同一套数据新鲜度一致性测试。

### 8. 对投影值来源关系做最小化抽象

最初的 `ValueOrigin` 联合类型只包含：

```text
FactOrigin(fact_id)
SourceOrigin(binding_id, mapping_version, source_revision,
             source_record_ref, field_ref)
SchemaDefaultOrigin(schema_identity)
```

对象存在和链接使用操作子集 `FactOrigin | SourceOrigin`；只有本体拥有的属性可以实现 `SchemaDefaultOrigin`。缺失的来源支撑的属性仍然未知，即使其模式定义带有默认。因此，一个映射对象携带用于建立规范标识的来源字段，一个映射链接携带建立关系的来源字段或记录。

Ontology 负责编辑和发布衍生的声明最初可以使用 `FactOrigin`。递归计算行，Action 编辑源和策略源被推迟，直到显示的契约需要它们。瞬变的衍生值也从第一个物化片被推迟：它们不得被误贴为 `FactOrigin`。在此类值输入投影之前，后期的决策必须添加一个计算源，以识别已公布的逻辑版本及其选定的输入。

### 9. 保护子系统依赖方向

`loushang.ontology` 拥有模式，决定权，来源输入，事实，物化，投影，查询和未来规划契约。它不拥有具体企业连接器或外部能力执行。

```text
Product source adapter        ---> Ontology source contracts
Product ontology adapter      ---> Ontology + Harness + optional HarnessWork
Product method binding        ---> Method + Ontology

Ontology -X-> Harness / HarnessWork / Method / Product implementation
```

来源同步不需要通过 Harness。Product 装配在需要持久化调度，恢复或执行证据时可以使用 HarnessWork。Harness 和 HarnessWork 在公共协议中不获得 Ontology 类型。

## 相关契约

[ARD-002](ARD-002-ports-and-immutable-projections.md) 定义了独立存储适配器和整个快照替换。[ARD-005](ARD-005-source-aware-sqlite-v3.md) 定义了 SQLite 格式。

本篇 ARD 还取代了 [Schema 进化](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/schema-evolution.md) 中的目标身份规则。对象类型、属性和链接类型的名称改为按版本管理的元数据，不再用作稳定标识键。比较和重命名识别均以显式的稳定语义 ID 为准。原有的离线比较、影响分类、确定性和范围排除规则继续有效。模式和模式差异格式 v3 为对象类型、对象属性和链接类型引入了这项标识规则。模式 v4 沿用该规则并增加 Action 标识。接口仍以名称为标识键。

## 影响与取舍

收益

- 企业系统对于它们实际拥有的状态来说仍然是权威；
- 普通来源数据不需要无约束的每件 Fact 副本；
- 本体负责且已发布的语义声明保留严格的来源追溯信息和双时态更正语义；
- 投影可以暴露精确的多输入构建坐标，而不假想有全球来源事务；
- 来源适配器，Action 和生成的 API 工作获得一个明确的权限模型，而不是独立发明写入职责归属。

代价

- 模式需要明确稳定 IDs 和决定权声明；
- 物化结果及其投影中的溯源信息改用联合类型，不再局限于 Fact；
- 新鲜度需要运行时比较契约；
- 当前的 SQLite 布局不能不变地表示目标模型；
- Action 回写和管理版行为仍被故意解决。

## 范围之外

此决策不添加：

- ERP、HR、CRM、OA、CDC、流式输出或文件连接器；
- SourceSync 服务，调度器，重试引擎或数据湖；
- 自动实体解析或多来源合并策略；
- Action 规划器，回写执行器，叠加，saga 或赔偿引擎；
- 决策，情景、结果、Agent 或 HarnessWork 集成；
- SQL 推式，增量物化，分布式服务或新的 SQLite 格式；
- RDF，OWL，JSON-LD，SHACL 或一个 environmental/domain 软件包。
