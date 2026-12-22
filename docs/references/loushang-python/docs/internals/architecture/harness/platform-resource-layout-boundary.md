# 平台资源的目录布局

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/platform-resource-layout-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/platform-resource-layout-boundary.md)（机器辅助翻译）

## 设计决策

Harness 负责跨产品的标准资源布局及具体的发现机制。各 Product 负责领域内容、产品专用的补充项、激活策略、信任策略和运行时投影。

本决策区分两类默认值。

- **平台默认值**适用于所有 Loushang 产品，可以由 Harness 提供，并允许显式覆盖。
- **产品默认值**用于选择领域行为或内容，由产品适配器提供。

提供平台默认并不违反 Product Kernel 职责归属。它使每个产品无法重建相同的文件系统和软件包运行时。

## 标准根目录与布局

Harness 拥有此标准共享的根目录中的解析：

```text
$LOUSHANG_HOME, otherwise ~/.loushang/   # user-global shared resources
<workspace>/.loushang/                   # workspace/project shared resources
```

工作区根目录由宿主或产品提供。Harness 不选择产品允许访问的文件系统树。

标准资源布局可能包含：

```text
prompts/
skills/
extensions/
themes/
packages/
```

Harness 也可能暴露一个可选的产品命名空间，如 `~/.loushang/products/<product>/`。产品注册该额外根目录；它不重新执行标准根目录解析。

平台提供了标准的作用域词汇和压倒性优先的预设：

```text
temporary > project > user > package > built_in
```

候选项索引，确定性绑断，碰撞诊断信息，禁用记录，合并决策为 Harness 机制。产品在它的领域语义需要不同的顺序时，可以明确覆盖预设。

## Agent 指导约定

`AGENTS.md` 是一种跨产品 Agent 指令约定，而不是 Coding 文件格式。Harness 拥有可重复使用的约定实现：

- 已接受的标准文件名和大小写变体；
- 发现以调用方供应的工作区根目录为界；
- ancestor/path 作用域评价；
- 文本加载，来源信息，诊断信息，顺序，并合并记录。

`CLAUDE.md` 等兼容性格式可以作为可选的 Harness 预设执行。产品和 OEMs 决定哪些预设由默认启用，并可以注册产品只注册约定。

Harness 返回指令资源。它没有决定它们出现在产品系统提示词中的位置或者它们有多突出或者它们是如何被归纳或截断的。

## 内置软件包

Harness 拥有内置的资源软件包机制：

- 软件包描述符和注册；
- traversable/resource 根目录解析；
- 枚举标准资源目录
- 来源信息，诊断信息，并合并参与。

产品拥有其内置的资源内容，并与 Harness 注册。例如，Coding 可能注册 `loushang.coding.resources`；设计可以注册 `loushang.design.resources`。软件包槽位和加载机械是共享的，而提示词，技能主题和扩展内容仍然是由 Product 负责的。

## 软件包、Plugin、与 Extension 角色

规范术语来源于 [Product 和 OEM 词汇表](../../glossary/loushang-product.md)。在资源运行时中，三个概念仍然分开：

- **资源软件包** 是资源的分布或物化根目录；
- **Plugin** 是一个清单支持的可选标识和激活视图，可以解决包根目录；
- **Extension** 是资源描述符描述的可执行文件或声明式行为，并被录入扩展接口。

标准投影是：

```text
plugin source -> plugin manifest -> resource package root -> resource descriptors
                                                        -> extension descriptors
```

配置的包根目录不需要 Plugin 清单。Plugin 可能只包含提示词，技能主题或资产，因此没有 Extension。软件包安装，Plugin 赋能，描述符发现，Extension 准入和 Extension 激活是不同的状态转换。前三个项目中没有一个是执行权限。

## 职责划分

Harness 负责：

- 平台家和标准工作区资源根目录解析；
- 标准目录布局，作用域词汇和优先级预设；
- 可重复使用的 `AGENTS.md` 和可选择的兼容性约定执行；
- 资源描述符，候选项，快照，绑定，合并决策和诊断信息表示时没有产品状态；
- filesystem/package 发现，过滤，确定性合并，重新装入和软件包物化机制；
- 内置的软件包注册和计数。

产品适配器负责以下事项。

- 产品的提示词、技能、主题及扩展内容。
- 选择标准约定或兼容约定，并确定默认启用哪些约定。
- 增补或覆盖资源根目录，包括产品命名空间。
- 产品特有的校验规则、资源禁用策略和软件包过滤条件。
- 信任策略、权限、审批默认值和远程来源策略。
- 提示词、工具和运行时投影，以及显著程度、排序和用户界面展示。

OEM/deployment 层可以超越 Harness 平台根目录和 Product 策略而不改变发现引擎。

## 已实现的运行时

产品无关运行时现在位于 `loushang.harness.resources` 之下：

- `layout` 拥有 `LOUSHANG_HOME`/`~/.loushang`，工作区 `.loushang`，产品命名空间，标准资源目录和作用域优先级；
- `builtin` 拥有内置的软件包注册和计数；
- `types` 拥有描述符，绑定，快照，合并决策和软件包摘要；
- `loader` 是稳定的公用外观接口，拥有加载器状态，运行时选项，重载，查询以及标准工作区资源根目录模式；
- `_loader_pipeline` 拥有不可变加载器对处理流程发现请求，候选项来源排序，发现对解析编排，诊断和合并决策聚合以及 `ResourceSnapshot` 组装；
- `_loader_discovery_context` 拥有上下文文件祖先的转盘，描述符构造，诊断信息以及最近的上下文选择；
- `_loader_descriptor_parsing` 拥有来源型中性 prompt/skill 文档头部元数据投影型，描述符型建造，技能校验型没有 I/O 型；
- `_loader_discovery_filesystem` 拥有文件系统目录 traversal 并读，技能忽略规则，扩展条目查找和主题 JSON 校验；
- `_loader_discovery_builtin` 拥有内置的软件包转盘，逻辑软件包路径和读取，类别发现和内置诊断信息；
- `_loader_discovery_temporary` 拥有临时运行时路径解析，单-file/directory 分发，来源元数据和路径诊断信息；
- `_loader_discovery` 拥有外部软件包和 project/user 来源协调加来源——特定过滤；
- `_loader_package_policy` 拥有外部包根目录/滤波器正常化，根目录诊断信息，滤波以及每根目录资源核算；
- `_loader_resolution` 拥有碰撞处理和 winner/active 候选项决策而不导入发现；
- `_loader_precedence` 是来源优先表的单负责方，等级和稳定的 candidate/winner 排序键；
- `_loader_types` 拥有私有的发现记录和共享的私有常数，但不优先使用策略；
- `packages` 拥有来源 identity/config 解析，清单，物化，资源根目录解析，并注入来源策略契约；
- `plugins` 拥有中性插件来源，清单，注册表，解析器和管理器机制；
- `skills` 拥有可重复使用的技能加载器外观接口及其设置协议。

`ResourceLoader` 默认值到标准 `<workspace>/.loushang` 资源根目录和标准 `AGENTS.md` 文件名。产品可以明确选择一个遗留项目——根目录模式或可选的兼容性文件名。内置的资源软件包必须由产品注册；Harness 没有 Coding 软件包名称或内容默认。

以上私有模块为实现负责方，而非额外的公共 APIs。使用方通过公众资源外观接口. 继续导入 `ResourceLoader`，`ResourceLoaderProfile` 和 `ProfiledResourceLoader`。

Harness 软件包物化需要注入来源策略评估器，在不提供时安全拒绝物化。Coding 注入其现有的 `PackageSecurityPolicy`，保留 HTTPS/trust 行为而不将产品风险默认值移动到 Harness 中。

## 安全边界

资源发现并非资源授权。Harness 可以不激活或执行而列举和描述一个候选项。Product/deployment 策略决定是否可以启动远程软件包，扩展，可执行文件资源或未信任的工作区内容。

Harness 决不能导入 Coding，设计，Research，PPT，Cowork，TUI，Method，Work 或 AI 提供商软件包执行标准布局。

## 范围之外

此设计不将产品提示词文本，技能内容，扩展权限，软件包审批策略设置持久化，UI 呈现或 model/auth 解析移动到 Harness 中。
