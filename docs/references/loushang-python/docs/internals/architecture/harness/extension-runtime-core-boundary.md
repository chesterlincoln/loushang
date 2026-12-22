# 扩展运行时核心

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/extension-runtime-core-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/extension-runtime-core-boundary.md)（机器辅助翻译）

## Harness 的职责

Harness 拥有这些机制：

- 扩展事件词汇和清单声明解析；
- `LoadedExtension`，贡献项注册记录，输入结果和中性激活决策记录；
- `ExtensionContributionAPI` 表示钩子，工具，命令，旗帜，快捷键和消息渲染器注册；
- 描述符驱动的 Python 模块加载、遗留对象适应、清单附着和贡献投影；
- 确定性命令命名，先胜 flag/shortcut/tool 解析，来源来源信息并重复诊断信息；
- 稳定依赖感知路由规划、失败装配观察者分发、不透明状态 reducers/interceptors 和顺序输入转换；
- 资源贡献项执行和 `promptPaths`、`skillPaths` 和 `themePaths` 正常化；
- 以注入的上下文工厂来包装工具执行。
- `ExtensionRuntime`，它将已经装入通用注册表的扩展编组，路由计划，调度器，资源发现，command/flag/shortcut，工具，渲染器，诊断，扩展可见度表面。
- `ExtensionSessionRuntime`，将已有的生命周期协调器应用到约束的 Product 会话的运行时绑定，start/refresh 事件，重装资源刷新，诊断信息和上下文无效。

实现在 `loushang.harness.extensions` 下分为职责集中的模块：`manifest`，`types`，`api`，`loader`，`registry`，`dispatch`，`resources`，`contributions`和 `wrapper`。这些模块不从顶级的 `loushang.harness` 导出。

Harness 消耗了已经发现的 `ExtensionDescriptor` 值。它不选择搜索根目录，信任扩展，启用一个产品能力或决定是否将一个描述符传递给加载器。产品在装入可执行文件扩展代码之前必须应用其信任，审批和激活策略。

## Coding 适配器

可选 Agent 配置拥有：

- 会话条目，消息，模型选择，思维级别，标签和提供商注册回调的 `ExtensionAPI` 加法；
- 标准 Agent 权限默认值和能力映射在 `policy_from_manifest` 中；
- 将这些添加物装入中性 Harness 扩展加载器和运行时的加载器和运行器配置。

产品保留：

- [Product Runtime 核心边界](product-runtime-core-boundary.md) 定义的由 Harness 负责的运行时绑定/上下文机制的回调注入；
- 会话 switch/fork/compact/tree 决策和 Coding 事件投影；
- 系统提示词增强、model/provider 行为、Agent 工具调用结果适应、压缩行为和 UI 集成；
- Product 专用的提供商工厂，凭据，默认激活，诊断信息措辞和 transport/UI 投影。

完整的 `loushang.coding.extensions` 软件包被移除。Agent 产品导入 `ExtensionAPI`、`ExtensionLoader` 和 `ExtensionRunner` 来自 `loushang.harness.extensions.agent`；中性记录仍然由职责集中的模块直接在 `loushang.harness.extensions` 下拥有。

## Runtime 装配

`ExtensionRuntime` 在 Product 装入，信任，并选定扩展后开始。它拥有标准扩展接口的机械装配：注册解析，分发路由，资源贡献执行，上下文工厂基于工具包装以及 diagnostic/visibility 投影。它的两个上下文工厂是明确的注入点：每扩展工厂支持发送钩子和工具，而可选资源工厂保留一个 Product 的资源刷新上下文语义。

运行时没有 Product 会话状态，不解释模型选择，审批结果，UI 状态或 Agent 特有钩子结果。可选 Agent `ExtensionRunner` 配置只选择 Agent API，策略和加载器；产品注射活性运行时绑定和任意 Product 错误投影。它不得重新执行注册表快照，资源发现，通用 input/event 分发，命令完成，旗状态或扩展能见度序列化。

可选的 Agent 扩展配置拥有 `ExtensionInputRuntime`，`ExtensionAgentHookRuntime` 和 `ExtensionAgentEventRuntime`。其目标软件包为 `harness.extensions.agent`，分为 `input.py`，`hooks.py`和 `api.py`，`loader.py`，`policy.py`，`runner.py`，`input.py`，`hooks.py`和 `lifecycle.py`；删除原会话和 Coding 所属模块位置。它交付标准扩展原产输入，由有类型的 Agent context/tool 钩子组成，并在不导入 Product 的情况下观察 Agent 生命周期事实。

配置是进程内集成边界型，不是事件总线型或插件型容器。钩子结果是唯一有文件记载的控制路径。生命周期回调是观测结果仅不创建第二个 `RuntimeEvent`，传输或外部进程 JSON 协议。配置得到一个注入的时钟，可用的 session/run/turn/tool 调用关联值因此生命周期回调是确定性并可归属。Product 仍然提供其运行时绑定工厂，会话 replacement/fork 语义，提供商实现，诊断信息措辞以及 transport/UI 投影。

这些 Agent 扩展配置模块可能依赖于稳定的 Agent/AI 消息和工具值契约，因为它们运行一个实时的 Agent 会话。它们与中立的扩展核心是分开的：它们决不能是导入 Coding，Product，提供商执行，认证，模型解析或 UI 实现。它们也不是导入 `harness.session`；会话编组通过交付，准备输入，生命周期能力进入配置至有类型的端口。

## 策略注入

Harness 提供中性 `ExtensionPolicyDecision` 和保守的描述符启用的默认。可选的 Agent 配置供应标准 Agent 权限级映射。其他配置可能将自己的 `ExtensionPolicyResolver` 注入中性加载器。

Harness 也离开运行时状态不透明。`ExtensionContributionAPI` 仅在产品绑定它们时使用能力形状的回调。Coding 的绑定记录可能包含额外的 session/model/UI 回调，而不将那些字段拉入共享的契约。

## Extension 注入类别

扩展分为三个不同的执行语义类：

| 类别 | 行为 | 失败策略 | 示例 |
| --- | --- | --- | --- |
| **贡献** | 声明全部归并；每个运行独立 | 一个失败产生一个诊断；其他人继续 | 工具、命令、技能、方法、提示词、resource_root |
| **干扰器** | 处理器形成一个处理流程；每一个都可以看到上一个的输出 | 步骤失败由 `on_error`(skip / fail_chain)管理 | 钩子、策略 |
| **替换** | 每槽位只有一个活动提供商；解析顺序中第一个活动的提供商胜负和冲突被诊断 | 失败向由 Product 选定的回退传播；没有链条可以跳过 | 审批、model_provider、通道适配器、存储后端 |

Harness 拥有调度类。Product 适配器和 OEMs 决定哪一个扩展在每一个类别中活跃，并给每个槽位注入策略。

## Extension 路由与顺序

Extension 执行被编译为事件作用域路由计划。描述符和注册的处理器记录载有明确的订单和错误策略字段：

```python
@dataclass(frozen=True)
class ExtensionSurfaceDescriptor:
    type: ExtensionSurfaceType
    name: str
    extension_id: str
    source_path: Path
    active: bool = True
    priority: int = 0
    permission_requirements: tuple[str, ...] = ()
    diagnostics: tuple[DiagnosticDraft, ...] = ()
    metadata: dict[str, object] = field(default_factory=dict)
    # Appended to preserve the legacy positional constructor contract.
    after: tuple[str, ...] = ()       # canonical route/extension references
    before: tuple[str, ...] = ()
    on_error: Literal["skip", "fail_chain"] = "skip"
```

路由使用具有优先级和注册顺序的稳定的地形顺序作为断结器。当 `after` 或 `before` 的制约产生循环时，Harness 会保留紧密连接组件之外的边缘，释放一个诊断，并在冲突组件内部使用优先级+注册顺序。旧版 `LoadedExtension.hooks` 值在现有的扩展和处理器顺序中合成注册。

## ExtensionSurfaceType 尚未覆盖的范围

控制层面闭合增加了可执行文件 `policy` 和 `approval` 贡献路径。Method 和 Channel 接口仍归各自层所有，不作为未处理的 Harness 词汇添加：

```python
ExtensionSurfaceType = Literal[
    # existing
    "command",
    "tool",
    "prompt",
    "skill",
    "hook",
    "model_provider",
    "ui",
    "autocomplete",
    "resource_root",
    # implemented control-plane contributions
    "policy",          # inject a PolicyEvaluator chain member
    "approval",        # select an ApprovalResolver replacement
]
```

Runtime 值使用焦点控制贡献记录而不是可变描述符元数据。策略贡献项按已解决的路由顺序计算；审批是槽位与确定性冲突诊断信息的独家替代。策略贡献项以默认告终；咨询跳过语义必须明确。所选的审批替换在宣传失败前验证其结果并报告 route/source 诊断信息，而取消仍未诊断。装配之前的 Product/OEM 代码供给激活和信任决策；Harness 在整个可执行文件接口中始终采用不活动过滤。运行时契约和兼容性矩阵参见 [控制层面 Runtime 边界](control-plane-runtime-boundary.md)。

## 失败与顺序契约

Extension 顺序和处理器注册顺序稳定。一个失败的处理器增加了一个来源信息含诊断，引用了可选的运行时错误回调，并且不会在后来的处理器中停止。

有重复名称的命令在避免字面名称碰撞的同时，得到确定性数字的调用后缀。复制工具，旗，捷径为先胜制，并生成诊断信息，用于拒绝的缴款。产品可在稍后通过提供不同的注册表层来取代这个策略；核心不推断用户意图。

## 规范导入

Agent 产品使用规范 Agent 配置；中性扩展契约继续直接使用其焦点 Harness 负责方：

```python
from loushang.harness.extensions.agent import ExtensionLoader, ExtensionRunner
from loushang.harness.extensions.manifest import parse_extension_manifest
from loushang.harness.extensions.types import ExtensionPolicyDecision
```

完整的旧版 `coding.extensions` 软件包被删除。新建跨产品代码导入或者可选的 Agent 配置或者可直接聚焦的中性 Harness 负责方；没有保留 Product 兼容性路径。

## 依赖方向

目标方向是：

```text
loushang.coding                               # Product composition only
  -> loushang.harness.session
  -> loushang.harness.extensions.agent        # optional typed Agent profile
  -> loushang.harness.extensions               # neutral routing/runtime
  -> loushang.harness.resources / tools / contributions

loushang.harness.extensions.agent
  -> stable public Agent/AI values + injected Harness ports
```

直接在 `loushang.harness.extensions` 之下的中性模块不能是导入 Coding，Method，Work，TUI，AI，提供商，UI，Session 或者另一个 Product 软件包。可选的 `loushang.harness.extensions.agent` 配置是唯一的异常：它可能缩小导入的公 Agent/AI 值契约和 Harness Agent transcript/host 值，但永远不会 `harness.session`，Coding，Channel，Work，Method，TUI，提供商执行，认证，模型注册表或者一个 Product 软件包。`harness.extensions` 包根目录不得急于导入或将导出重新改为可选 Agent 配置。

信任，审批和激活仍保留在这关系图之前：一个 Product 或 OEM 在 `ExtensionRuntime` 组成之前选择符合条件的扩展，Agent 配置从不绕过这个决策。如果 OEM 集成需要未来进程钩子适配器，则与这个有类型的进程内配置分离。

Coding 不得再次同时实施由 Harness 负责的清单，加载器，注册表，调度器，资源贡献，运行时装配或工具包装行为。
