# ARD-011 · 可确定性构建的本体软件包

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ontology/ARD-011-deterministic-ontology-package-artifacts.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-011-deterministic-ontology-package-artifacts.md)（机器辅助翻译）

## 背景

编译的 Ontology Schema 已经拥有软件包 ID，命名空间和版本，但它仍作为一个已分离的值消耗。环境生态系统目标需要独立提供领域软件包以及随后提供软件包的协调和标准知识。在添加一个注册表，版本解析器之前或多软件包运行时，Loushang 需要一个确定性交付物边界，可以回答两个较小的问题：

1. 此软件包是由哪一个 Schema 字节汇编而成？
2. 它直接需要哪一个软件包交付物？

同时尝试运行时模式合并将混合交付物闭合，语义导入规则，部署选择和物化行为。

## 设计决策

### 1. 添加纯 `ontology.package` 交付物契约

软件包格式为：

```text
loushang.ontology.package/v1
```

`OntologyPackageArtifact` 包含：

```text
format
package_identity       # complete SchemaIdentity
schema_digest          # canonical compiled-Schema SHA-256
ordered dependencies   # exact direct package locks
compiled_schema        # the complete canonical Schema document
```

完整的交付物拥有自己的内容衍生的 `artifact_digest`。Schema 标识和 Schema 内容摘要仍然是独立坐标，两者必须匹配绑定编译的 Schema。

### 2. 明确依赖的精确版本，避免推测性约束

`OntologyPackageDependencyLock` 记录了一个完整的依赖 `SchemaIdentity` 和整个 `artifact_digest`。

v1 契约故意没有版本范围，可选依赖，功能，排除或冲突解析策略。这些需要一个尚不存在的软件包解析器和发布模型。精确的锁足以在不发明此系统的情况下构建和验证不可变本地绑定。

`build_ontology_package_artifact(...)` 是一种纯的辅助函数，它从供给的不可变交付物中直接得到依赖锁。依赖命令通过完整的软件包标识被 canonical 化。

### 3. 校验闭合集合，无需装配运行时模式

`validate_ontology_package_set(...)` 核实：

- 软件包 IDs 在所选集中是独一无二的；
- 命名空间在软件包 IDs 之间是独一无二的；
- 每个直依赖都存在；
- 依赖标识和交付物摘要分别匹配；
- 依赖边缘为环形。

它以规范软件包 ID 顺序返回交付物。它不合并对象类型，解析导入，编译交叉软件包继承或链接或生成一个运行时 Schema。

语义 IDs 仍为软件包本地。两个软件包中的等位语义 IDs 不是冲突，因为其全球可解的标识包括软件包标识。未来的 import/composition ARD 必须定义一个软件包在添加运行时装配之前如何指代另一个软件包的语义定义。

### 4. 将软件包交付物保留在运行时依赖之外

```text
ontology.package --------------------> ontology.schema + Foundation JSON

facts / source / identity / projection / query / storage / deployment
                              -X-----> ontology.package
ontology.package              -X-----> registry, filesystem, network, Product
```

部署配置 v2 仍为单-Schema 选择，不为导入软件包交付物。连接一个软件包闭合到部署需要后期的多软件包配置决策；此 ARD 不默默扩大 ARD-010。

### 5. 预留对齐和标准载荷，不伪造内容

环境领域知识、与成熟本体的对齐关系以及标准知识，后续可作为具有独立标识的软件包制品分发。它们的载荷契约不等于编译的可操作 Schema，也不代表 v1. 中任意通用 JSON 资源

对齐关系，外部本体版本引用，标准条款，适用性，度量衡，阈值和可执行文件逻辑仍然是独立的未来契约。这里建立的交付物消息封装提供了内容地址和依赖的先例，而不是那些语义。

## 影响与取舍

- 独立建造的 Schema 软件包有规范可移植字节和精确依赖证据；
- - 版本内容漂流变更，既包括 Schema，也包括交付物摘要；
- 缺少、更改、重复、命名空间冲突，在涉及注册表或运行时之前，循环软件包失败；
- 软件包校验可以在不装入部署的情况下被作者和 CI 工具使用；
- 当前的单- Schema 物化器和 SQLite 布局不变。

## 与其他决策的关系

- ARD-003 和 ARD-004 仍然是软件包的权威——局部语义 IDs 并完整 Schema 标识。
- ARD-008 和 ARD-010 仍为权威，用于当前单机-Schema 部署配置和交付物选择。软件包交付物还不是部署锁。
- 拟议的领域 Ontology 生态系统设计仍然是领域、调整、标准、适配器和部署装配的 Target。这个 ARD 只执行它的第一个不可变 Schema 软件包交付物原始。
