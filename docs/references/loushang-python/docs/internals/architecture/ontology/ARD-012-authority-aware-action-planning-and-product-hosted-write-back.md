# ARD-012 · 按状态归属规划操作并由产品执行回写

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-012-authority-aware-action-planning-and-product-hosted-write-back.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-012-authority-aware-action-planning-and-product-hosted-write-back.md)（机器辅助翻译）

## 背景

第二阶段之前，Ontology 运行时能描述业务状态、物化出一份不可变的只读快照，并解释每个值是由数据源提供、由本体管理还是通过计算派生。但用户还不能通过已发布的语义 Action 修改这些状态。

若把所有 Action 都当作对象的增删改查操作，就会破坏 ARD-003 确立的状态管理边界。

- 由本体管理的备注可以作为 Fact 提交。
- 如果预算由 ERP 管理，必须通过 Product 适配器向 ERP 提出变更请求。
- 派生的风险评分必须重新计算，不允许直接编辑。
- 外部系统已受理请求，不能证明后续读取的投影已包含所请求的值。

因此，在编写代码之前，首项 Action 决策必须明确规划、并发、幂等、授权、执行、确认和核对的职责边界。它必须复用现有的 Schema 标识、部署配置 v2、`MaterializationCut`、Fact 提交和数据源绑定契约，不引入分布式事务。

## 设计决策

### 1. 在编译后的 Schema 中声明对外发布的 Action 语义

`ActionDefinition` 是版本的语义元数据。阶段 2 在 Schema 草案和 `CompiledOntologySchema` 中添加了它，所以它是按内容寻址在 `OntologyPackageArtifact` 内部，由部署配置 v2. 中现有的 Schema 锁选择

在编译的 Schema 之外，不会有第二个可变的 Action 目录或注册表。阶段 2 直接将未部署的模式 v3 契约替换为 `loushang.ontology.schema/v4`；没有 v3 兼容性读取器。

第一个格式刻意缩小：

```text
ActionDefinition
  semantic_id
  name
  target_object_type_id
  parameters[]
  effect: SetProperty(property_id, value_parameter)
  policy_requirement_ref
  description
```

动作和每个被引用的目标使用软件包局部稳定的语义 IDs。参数使用现有的 Ontology 值类型。编译器验证目标对象类型，属性，参数和值类型协议。动作并不凌驾于房产的 `StateAuthority`。

第一个副作用词汇只包含一个现存对象上的 `SetProperty`。对象 creation/deletion，财产清理，链接变更，多效，任意表达，嵌入式 HTTP，SQL，Shell 和 Python 被推迟。这足以在不设计一般工作流程语言的情况下，证明两种可写决定权路径。

### 2. 使用纯函数规划 Action，并通过快照校验

已执行的 `loushang.ontology.action` 软件包接受不可变值并返回一个不可变计划。它不打开存储，调用 APIs，写入数据库，评价标识凭据或执行工具。

一个 `ActionRequest` 概念中包含：

```text
deployment_id
deployment_profile_digest
schema_identity
action_id
request_id
target_object_id
strict JSON arguments
ProjectionGuard:
  schema_identity
  projection_version
  materialization_cut
actor_context_ref
valid_from
recorded_at
```

保护机制识别出用户服务或 Agent 选择动作时所选择的确切投影。`built_at` 不是语义保护机制的一部分。规划器需要一个匹配的不可变 `ProjectionSnapshot` 和已分离的 `FactSelection`，它们完全复制它的 Fact IDs，水印，`valid_at` 和 `recorded_at`。选择提供任何前身 Fact 消息封装保存世系所需的，而不给规划器存储。规划器验证目标与参数，并用规范 `plan_digest` 发出一个 `ActionPlan`。不匹配的 Schema，投影版本，切，Fact 选择，对象类型，参数或目标明显失败；规划器从不默不作声地针对新状态重新计划。明确 `valid_from` 和 `recorded_at` 值保持 Fact 规划确定性，并免去隐藏的墙钟。

公认的目标包括两个相互排斥的效果之一：

```text
OntologyFactEffect
  deterministic FactBatch
  expected_fact_watermark

SourceWriteRequirement
  source_instance_id
  adapter_id
  binding_id
  write_capability_id
  expected_source_revision
  semantic SetProperty intent
```

阶段 2 只执行 `OntologyFactEffect`。已发布的以来源为后端的 Action 与 `source_backed_action_unsupported` 失败；`SourceWriteRequirement` 不作为占位公共阶层出现。衍生属性失败为不可写入。

规划使用精确验证的部署配置 v2 选择，使 `SourceBinding` 值能够解决一个来源备份属性到一个具体来源实例和绑定。0或多个匹配启用绑定失败。请求锁的配置内容摘要，所以同一个部署 ID 不能静默在幂等性键下方的变更路由。计划包含没有端点，凭据，数据库句柄或可执行文件适配器对象。

### 3. 严格按目标属性的 StateAuthority 路由

Action 副作用引用的属性决定路由：

- `ontology-owned` 产生一个 `OntologyFactEffect`；
- `source-backed` 产生一个 `SourceWriteRequirement`；
- `derived` 作为不可写而被拒绝。

对象存在的决定权可能不同于属性决定权。例如，由来源支持的 ERP 项目可能有一个本体拥有的评审注释。设置评审音符仍然跟随该属性，提交 Fact。

第一个片段有一个副作用，因此有一个初级决定权。在单独的决策定义交叉决定权顺序和部分失败之前，不得接受未来的多副作用 Action。它不能跨越 Ontology 和外部系统声明数据库级原子性。

### 4. 通过带条件检查的 Fact 批次提交本体负责的变更

Fact 副作用使用当前的不可变 Fact 模型和一个幂等的 `FactBatch`。其批次标识的范围由部署、动作和请求标识确定；用不同的内容重用标识，仍然是冲突。

正常的 Fact 摄入量仍然是无条件的。然而 Action 执行，以原子方式比较了计划的 `expected_fact_watermark` 和提交的 Fact 批次。调用方随同普通的提交读取的侧面是不够的，因为它创造了 check/time - 使用时间竞态。阶段 2 因此在记忆和 SQLite 中都增加了一个明确的守护 Fact 提交操作，而不是假装 `commit_fact_batch(...)` 供应乐观的并发。现存的同内容回放和同-ID 内容冲突在水印保护机制之前被评价，因此一个恢复的请求可以在日志推进后检索到之前的结果。

被接受的 Fact 提交是持久化语义的状态。它不会变更安装的投影。物化和原子投影的替换仍为单独的读模型刷新，刷新失败则离开之前的投影安装，并可以注意过期。

### 5. 外部来源的变更仅由 Product 托管的适配器执行

Ontology 发出一个已分离的语义要求。Product 托管写适配器将其转换为供应商操作，无论是具体集成使用应用程序 API，还是支持的直接数据库写法，还是另一个被治理的传输。Ontology 没有区分这些运输，从不导入它们的客户端。

所选的绑定和来源实例提供了路由。写入适配器必须将 `expected_source_revision` 绑定在来源原生有条件的写法或等效的并发机制上。如果它不能执行先决条件，第一个由来源支持的切片不能安全地作为可写文件发布，必须拒绝执行。一个成功的 API 或数据库确认只意味着外部系统接受了命令；它不会变更 Ontology 事实或投影。

来源路由不能仅仅因为其读作的绑定拥有财产而写入。未来的适配器清单格式必须为 Action，绑定和语义目标明确声明一个稳定的写法能力，包括有条件的写法和幂等性支持。能力被配置已经锁定的适配器清单摘要覆盖。规划器发出它的 `write_capability_id`，Product 写适配器必须呈现相同的清单。当前的只读 `SourceAdapterManifest` v1 宣布不写入能力，因此它授权不写入以来源为后端的 Action，并且不会被这个决策拓宽。

只有在 Product 读适配器读作后不可变来源快照，普通物化路径安装投影，其 `MaterializationCut` 包括该来源修订版本后，更改的值才成为可观测值。

### 6. 在 Ontology 外将授权绑定到具体计划

`policy_requirement_ref` 是一种不透明语义的要求，而不是嵌入式策略语言。Product 用品认证执行主体上下文并引用其 policy/approval 边界。Ontology 不认证参与者，加载策略，管理凭据或授予能力。

命令为：

```text
read guarded Projection
        |
        v
pure semantic planning --> plan_digest
        |
        v
Product policy / approval decision bound to plan_digest
        |
        v
guarded Fact commit OR Product-hosted source write
```

执行接受一个包含准确计划摘要的稳定的授权决策引用。参数，目标路由或投影坐标变更后，一个计划的决策不能授权另一个计划。Product 还必须强制执行对象可见度和动作发现，然后才能将敏感数据暴露给一个不信任的调用方。

### 7. 区分请求幂等性、执行回执和观测结果

规范请求摘要涵盖部署和准确配置摘要，Schema，Action，请求标识，执行主体上下文引用目标，参数和投影保护机制。在一个部署和 Action 之内：

- 相同的请求标识和摘要返回相同的持久化执行记录；
- 与另一个摘要相同的请求标识失败为幂等性冲突；
- 更改保护机制的重试需要一个新的请求标识。

Product 拥有持久化 Action 执行台账，因为它拥有授权，外部效应和进程恢复。FactStore 并没有成为通用的 Action 运行日志，ProjectionStore 仍然是一次性的读取模型。HarnessWork 可以被 Product 选为持久化 executor/evidence 宿主，但它是可选的，只共享稳定的引用；Ontology 不导入 HarnessWork 类型。

最小执行确认是：

- `accepted`：被守卫的 Fact 提交成功或外部的端点接受幂等的命令；
- `rejected`：执行绝对没有接受副作用；
- `unknown`：调用方无法证明外部的副作用是否发生。

外部的 `accepted` 确认从未报告为观测到的 Ontology 状态。核对是和后来的投影剪切和报告 `observed`，`not_observed` 或 `unknown` 的单独比较。`unknown` 外部的结果在新幂等性键下不得盲目重试。安全重试只有在外部适配器能够保存其语义时才使用相同的键；否则，Product 调节或请求手动解析。

### 8. 保持依赖方向单向

公认的未来依赖方向是：

```text
ontology.action ---------------------> schema + projection read/model
                                       + facts contracts + source + deployment

Product write adapter --------------> ontology.action contracts
Product execution composition ------> ontology + harness + optional harnesswork

ontology.action -X-> Product implementation, vendor SDK, network, database
ontology        -X-> harness, harnesswork, method, agent
```

现有 Ontology 软件包不取决于 `ontology.action`。特别是 Schema，事实，来源，投影，查询，存储，软件包和部署留在它下面。Product 仍然是装配根。

## 失败处理契约

- 无效的 Action 定义，请求，值，目标，决定权或路由在授权或副作用执行之前失败；
- 更改后的投影保护机制作为过期失败，而不是静默重新规划；
- 本体自有水印不匹配提交，不匹配 Action Fact；
- 来源修订版本先决条件失败被否决，不接受为本地叠加；
- 外部超时或丢失的确认是 `unknown`，不成功；
- Action 执行从不直接写投影表；
- 物化或投影替换失败不能取消一个被接受的 Fact 或外部副作用，也不能使旧的投影声明新鲜度；
- 衍生属性不能被路由通过另一个决定权更改。

## 影响与取舍

- 一个已公布的 Action 具有可移植语义意义，而部署则选择其具体来源路由；
- API 和直接数据库集成可以共享相同的 Ontology 契约，而不将连接器代码放置在 Ontology 中；
- 本体负责的写入与由来源支持的写入采用不同的提交机制，但使用相同的规划、授权绑定、幂等和确认概念；
- 写成功，读模型刷新和语义观测结果仍然不同；
- 第一个实现可以在没有工作流程引擎，策略引擎，环境软件包或外部供应商连接器的情况下进行测试。

## 与其他决策的关系

- ARD-001 仍为权威表示 FactStore 语义记录。由 Ontology 负责的 Action 效果使用事实而不是可变的 ObjectStore。
- ARD-003 为 `StateAuthority` 的权威；此 ARD 解决了它的首个写入路由，确认，幂等性和核对推迟，并在第一个切片中明确拒绝交叉决定权动作，不添加一个覆盖或 saga。
- ARD-004 和 ARD-005 是来源的精确切口，不可变投影状态，新鲜度和持久化改为模型持久化的权威。
- ARD-006 仍为权威，为 Product 托管来源读数。此 ARD 对未来写入使用相同的已分离的契约模式，但不会扩展现有的只读 `SourceAdapter` 协议或清单 v1.
- ARD-010 仍为来源 instance/binding 选择的权威。Action 路由消耗了验证的选择，不将端点或凭据添加到部署配置 v2. 中
- ARD-011 仍为软件包交付物的权威。Schema v4 Action 定义现在在不改变软件包消息封装格式的情况下输入现有的软件包摘要。
