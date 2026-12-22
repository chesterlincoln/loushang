# 会话与产品运行时的装配

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-product-runtime-composition-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-product-runtime-composition-boundary.md)（机器辅助翻译）

## 设计目的

`harness.session.ProductSessionRuntime` 是面向类 Agent 产品的通用装配适配器，适用于需要一个由会话记录支撑的活动会话的产品。它组合现有的 `SessionLifecycleRuntime`、`AgentTranscriptSessionRuntime` 和 `SessionLifecycleOperationAdapter`，不另建会话引擎、生命周期锁、会话记录仓库或操作语法。

适配器使职责归属的传动明确。Product 提供 `ProductSessionRuntimePorts` 值，只保留不能使策略和效果保持中性。

## Harness 的职责

Harness 拥有装配和委派用于：

- 新的、恢复的、分叉的、导入的、替换的、以及操作线的处置；
- 现有 Agent 会话记录配置提供的会话记录 directory/index 访问；
- 常见的操作结果，生命周期相，回调顺序和失败路由；
- 当 Product 暴露这些会话记录操作时，通用会话 rename/delete 委派；
- 常见于提交指数调度、替换回调和 restore/import 失败路由之后；
- 标准 `ProductTranscriptSession` create/open/fork/dispose 绑定，不选择具体产品会话记录子类；
- 当前值会话、会话引用、cwd 和叶条目查找至带类型的 Product 端口；
- 通用 `resolve_fork_target` 位置语法和父级目标选择，其中 Product 提供边界和载荷回调；
- 仅通过反射调用可选的生命周期事件、解析导入时的工作目录、发出关闭通知和释放已绑定会话的辅助函数。

所有算法都保留在既定的生命周期，会话记录和操作运行时中。`ProductSessionRuntime` 是一种薄的职责边界，而不是任何一种它们的替代品。

## Product 绑定契约

`ProductSessionRuntimePorts` 供应会话记录 create/restore/fork/dispose 回调，Product 会话构建器和可选校验器，会话记录对会话 identity/cwd/reference/leaf 查找，a 分叉配置和靶解析器，生命周期钩子，可选 diagnostics/index 回调，可选 rename/delete 回调以及 Product 导入 cwd/error 翻译。

端口包含没有 Coding，UI，提供商或传输模式概念。一个文件，数据库，远程或混合会话记录存储可以在不改变 Harness 运行时的情况下执行它们。Product 可以选择不同的分叉配置，生命周期策略，诊断信息作用域或呈现适配器。

分叉，会话记录生命周期，cwd 处理，诊断信息和扩展生命周期都是可重复使用的能力。Harness 拥有他们的算法和契约。`ProductTranscriptSessionBinding` 将一个由 Product 选择的会话记录子类适应现有的生命周期存储，而 `build_agent_session_lifecycle_hooks` 将现有的 Agent 会话适配器绑定到审批，扩展，关闭以及处置效果。也没有引入新的运行时或事务负责方。

Coding 现仅供应其会话记录子级，分叉默认配置，公失-cwd 错误适配器，会话工厂事件，诊断服务，model/auth 策略和 Product 呈现。标准 Agent 消息分叉投影，生命周期效果和诊断路由是共享行为。

## 依赖规则

`harness.session.product_runtime` 可以导入 Harness session/runtime 模块，可选为 Agent 会话记录配置。它不得导入 Coding，另一个 Product，UI，Channel，Work 或 Method。配置型通用于 Product 会话，会话记录型和分叉载荷。

产品可能依赖于此适配器和下层 Harness 契约。一旦适配器获得通过，它们不得保留一个平行的生命周期或会话记录目录引擎。

## 已绑定应用关闭 (A174)

`AgentProductSessionRuntime._dispose_session_runtime_dependencies` 拥有一个明确绑定的 Product 配置的完整应用程序关闭程序。它使用现有的准备台账，历史读收尾，规划负责方，实际 `AgentTranscriptSessionFactory`，并用栅栏围住 Product 选择。它引入了无任务，镜状态，近注册表或生命周期语法。默认公共核心 `dispose_session_runtime` 路径和构造器保持不变；保护程序需要配置的现有负责方字段。Coding 保留了公众方法，懒惰连续性条目绑定和错误前缀。

最初的壁垒仍然是不同的。循环准入，选择隔离标记，会话记录循环检查和准备排水可以立即停止。一个工厂隔离标记失败被保留，但一个准备失败可以取代它。Session 停用失败停止所有依赖的 factory/Continuity/selection 释放。Session 停用，规划，历史成功后，会话记录工厂，连续性和 Product 选择按原顺序尝试；第一个失败保留了标识，后来的失败添加了原来的音符。取消保持这些相同的障碍，而不是进入一个新的紧密群体。

连续性关闭是现存的依赖近调用。其完整的绑定生命周期现在由原连续性作用域的私有 `_binding_lifetime.py` 执行；Coding 提供槽位，实际名义数据类型和错误策略。根目录协调器不借用 Coding Task/slot 算法。AgentProductSession 负责方坐标为推迟的子项，注册，发布证据和 Sandbox 的停用。参见 [会话与模型调用的收尾](session-model-call-closure-boundary.md#bound-product-profile-retirement-a176)。原始基础组件关闭操作保留了自己的决定权。
