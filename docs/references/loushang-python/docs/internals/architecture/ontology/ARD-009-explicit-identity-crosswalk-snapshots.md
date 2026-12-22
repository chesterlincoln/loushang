# ARD-009 · 身份映射与显式确认快照

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-009-explicit-identity-crosswalk-snapshots.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-009-explicit-identity-crosswalk-snapshots.md)（机器辅助翻译）

## 背景

映射后的源对象和链接已携带规范的 Ontology 对象 UUID，但 ARD-003 尚未规定如何将源记录键解析为 UUID。此前，固定的 ERP 参考适配器在内部生成 UUID。结果虽可重复，却让单个适配器在没有显式授权的情况下决定企业标识，也无法表示匹配结果有歧义的情况。

标识匹配、评审队列和主数据标识随 Product 和部署而异。将这些能力纳入 Ontology 内核，会在尚未明确持久化、评审及治理需求时就引入第二个业务记录系统。当前只需明确一项约束：适配器必须使用由标识提供方显式给出的不可变结果，结果缺失或有歧义时不得自行推断。

## 设计决策

### 1. 新增叶级 `ontology.identity` 契约

`loushang.ontology.identity` 只拥有可序列化的标识结果值和一个只读解析器端口。它依赖于 Foundation JSON 和标准库。Schema，来源，事实，投影，查询，存储和部署并不依赖于它。

Product 装配根可以将解析器注入具体产品适配器。适配器然后可以发出普通的 `MappedSourceInput`；现有的来源和物化契约保持不变。

```text
Product identity provider --> immutable CrosswalkSnapshot --+
                                                           |
Source system -----------> Product Adapter + Resolver -----+
                                                           |
                                                           v
                                                  MappedSourceInput
                                                           |
                                                           v
                                                   Ontology materializer
```

Ontology 既不是宿主，也不是引用匹配者评审 UI 或者是可变的标识注册表。

### 2. 明确作用域来源记录标识

`SourceRecordIdentity` 是 Tuple：

```text
source_instance_id
binding_id
record_type
source_record_key
```

同一供应商键可能出现在不同的数据库实例，绑定或记录类型中；不得忽略其中任何一个方面。显示值不是标识键。备用键发现和实体匹配仍为提供商职责。

### 3. 明确区分已确认、缺失和有歧义的结果，不允许猜测

每个 `IdentityResolution` 有且只有以下三种状态中的一种。

- `confirmed` 包含一个规范 UUID 和非空的决策引用。
- `unresolved` 既不包含规范 UUID，也不包含候选项。
- `conflict` 包含至少两个候选 UUID 和一个决策引用，未选定任何 UUID。

只有 `confirmed` 才能作为对象 ID。`require_confirmed_identity(...)` 返回该 UUID，或抛出稳定错误码 `identity_missing`、`identity_unresolved`、`identity_conflict` 或 `identity_source_mismatch`。该辅助函数从不替使用方选择候选项，因此排列顺序不会影响结果。

决策引用为不透明。它可以指：由 Product 负责的主数据记录，评审 case，审批或另一个持久化解释，而不使 Ontology 理解这个系统。

### 4. 提供方输出保持不可变，按内容寻址

`IdentityCrosswalkSnapshot` 包含：

```text
format
deployment_id
identity_namespace
revision
ordered resolution entries
```

它有严格的确定性 JSON 和一个 SHA-256 `crosswalk_digest`。条目订单通过完整的来源记录标识进行光学化，重复来源记录故障构造。`identity_namespace` 识别提供商的规范对象 - ID 空间；它不是 Ontology 生成 UUIDs 的指令。

快照是部署瞄准提供商输出，而不是标识决策的可变来源真伪。Product 负责选择和保留它，并确保它的 `deployment_id` 与正在构成的部署匹配。

### 5. 部署配置绑定

[ARD-010](ARD-010-deployment-bound-source-instances-and-identity-lock.md) 定义了不可变 Crosswalk 命名空间，修订版本，摘要和来源作用域的配置 v2 锁。

已分离的映射载荷的当前 `MaterializationCut` 仍然准确：规范对象 UUIDs 是该载荷的一部分，因此影响它的摘要。它不是记录的横道修订版本或摘要，所以来源键的审计对 UUID 决策还需要 Product 宿主保留选定的横道快照。这一限制是明确的，而不是用第二个隐含的来源信息模型来表述。

## 依赖方向

```text
ontology.identity -------------------> Foundation JSON
Product Adapter ---------------------> ontology.identity + ontology.source

schema / source / facts / projection / query / storage / deployment
                            -X-------> ontology.identity
ontology.identity           -X-------> Product, database, matcher, review UI
```

## 影响与取舍

- 适配器具体不再从隐藏在其实现中的本地约定中制造规范标识。
- 缺少且模棱两可的记录在被无声熔化之前失败。
- 多个应用程序实例可以重用相同的适配器而不会仅仅因为它们的供应商记录键是等价的而发生碰撞。
- 标识提供商技术和持久化可以在不进入 Ontology 内核的情况下由 Product 而变化。
- 大型或频繁变化的标识注册表需要一个指数化的提供商实现；内存中快照是一个契约和引用切片，而不是生产级存储的声明。

## 与其他决策的关系

- ARD-003 的要求作为单独的记录来保存不确定的标识，现在有一个可执行文件显式解析边界；其范围更广的多来源标识策略仍被推迟。
- ARD-004 在映射输入中仍然拥有规范 UUIDs 以及它们的内容 - digest cuts。此 ARD 仅定义 Product 适配器代码如何获得这些 UUIDs。
- ARD-006 仍然保留 Product 中的具体适配器执行。新的解析器在同一 Product 边界处注入。
