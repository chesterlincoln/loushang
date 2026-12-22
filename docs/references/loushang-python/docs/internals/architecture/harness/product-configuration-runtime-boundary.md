# 产品配置的运行时边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/product-configuration-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/product-configuration-runtime-boundary.md)（机器辅助翻译）

## 设计目的

各产品需要共用可靠的配置机制，同时保留各自的字段、默认值、兼容规则、副作用、凭据和模型策略。下图划分了这些职责。

```text
Harness: layer, transact, decode, scope, notify, resolve, order, report
Product: define, validate, locate, authorize, activate, diagnose, present
```

Harness 提供配置机制，也可提供可由产品显式选择的跨产品配置。各 Product 自行定义具体配置，并管理受配置变更影响的服务。

## Harness 的职责

### 事务层配置

`LayeredConfig[T]` 负责：

- 按从低到高的优先级，以确定的顺序合并配置层。
- 递归合并补丁、替换配置、生成快照并执行防御性复制。
- 每层持久化注入存储和可选；
- 重新装入、更新和替换事务；
- 以层代码和可选键来源信息发布收藏；
- 仅在成功发布状态后通知配置值的订阅方。

更新和替换在持久化之前组成完整的候选项，并在持久化成功后才发布。装配或存储失败不暴露部分内存中值。重新加载验证装入的候选项，并在持久化层无法加载或应用时保留最后一个有效的补丁。`ConfigScope.transform()` 保持补丁读数，转换，替换，持久化和变更在1运行时锁下排队。其回调可读取运行时，但不能执行重入写入；嵌入式写法在状态内部或外部发布前失败。监听器通知仍为提交边界后，可能为后期的独立更新排队。

### 声明式 Product Schema 适配器

`ConfigFieldSpec[T]` 和 `SchemaConfigCodec[T]` 拥有可重复使用的机制，用于：

- 映射一个 Product 属性到接受的输入密钥和一个输出密钥；
- 使用注入的字段解码器、编码器、获取器和替换器；
- 将 Product 声明为可恢复的字段错误报告为结构化问题；
- 处理别名、去除的键和未知的键策略；
- 仅编码与 Product 默认不同的值；
- 通过共享辅助函数应用和编码嵌入式数据类补丁。

实时规格由 Product 提供。Harness 不决定字段的含义，哪些值是有效的，哪些别名仍然兼容或者拒绝或删除的字段应该使用什么诊断文本。

### 可选标准 Agent 设置配置

`loushang.harness.config.agent` 构成现有的配置组件；这不是另一个配置引擎。其 `SettingsManager` 代表作包括所有分层，持久化，作用域事务，发布，快照，并向 `SettingsRuntime`，`ScopedConfigRuntime` 和 `LayeredConfig` 发行集。

配置拥有由 Agent 支持的产品共享的设置：模型和思考选择，队列模式，压缩和重试，资源和软件包，工具和审批偏好，terminal/presentation 偏好以及方法选择。它还拥有他们的标准获得器，定器，收集变更器，编解码器和跨产品默认值。Product 在需要额外的领域字段时，可以使用配置不变或绑定不同的配置配置。

这个可选的配置可能依赖于稳定的 Agent 和 AI 值类型。`config.agent` 以外的中性 `loushang.harness.config` 核心仍然没有 Agent 和 AI 导入，完整的配置软件包仍然没有 Product 导入。

已执行的 Agent 配置内部有单向职责归属：

- `types.py` 拥有不可变设置记录和默认值；
- `_settings_codec.py` 拥有持久化模式，别名，去除字段，字段 decoding/encoding，并完成 `ControlConfig` 序列化；
- `_settings_patch.py` 负责区分 `UNSET` 命令与其他命令、定义类型化更新记录、将这类更新转换为配置层补丁，并为移除会话覆盖项做好准备；
- `manager.py` 拥有作用域，路径，监听器，收藏命令，权限上限检查，稳定 getter/setter 外观接口。

`SettingsManager` 导入只显示为 codec/patch 端口。它不拥有战地级序列器。原储存的作用域补丁中保留持久化被移除的字段，并报告模式问题；已删除的会话覆盖在应用和报告适配器错误之前被删除。这些是故意不同的兼容性语义。

### 范围配置 Runtime

`ScopedConfigRuntime[T]`，`ConfigScope[T]`和 `ConfigChange[T]` 拥有：

- 已命名带类型的视图超过配置的层；
- 作用域路径，底座目录，持久化旗以及补丁快照；
- 修改后的重新装入、更新、替换和非持久化重置操作；
- 变更记录包含操作，层，以前的值和当前值；
- 将变更和价值订阅分开；
- 分层引擎排出的结构化问题。

层名称和路径是构造器输入。Harness 没有规定全局，项目，会话，用户，工作区或组织布局。

变更和修订版本分配是序列化的。监听器触发变更被立即执行，但它们的通知输入一个 FIFO 队列，所以每个订阅方观察到单调增长的修订版本，每个值事件都与其 `ConfigChange.current` 匹配。监听器通知是后提交：一个异常不会回滚一个已经构成和坚持的配置。运行时完成当前 FIFO 的扇形，包括 reentrant 提交，然后向外发布方传播第一个监听器异常。

### 配置值解析

`ConfigValueResolver` 和 `ConfigCommandResult` 拥有可重复使用的机制，用于：

- 字元值和环境名称查找；
- 命令引用解析前缀为 `!` 的值；
- 以超时参数为调用注入运行器；
- 命令结果正常化和缓存管理。

Harness 从不启动一个进程，也不执行一个 Shell。没有注入的跑者，命令引用解析为无值。Coding 保留了 `subprocess` 运行器及其兼容性便利功能，包括进程宽缓存。

### 配置激活

`ConfigActivationStep` 和 `ConfigActivationRuntime` 负责以下事项。

- 在明确定向环流关系图上排序稳定依赖；
- 重复、缺少依赖、自依赖和 Product 副作用运行前的校验周期；
- Product 提供选择器，应用回调，处置回调以及明确不透明上下文；
- 根据变更、始终刷新、强制刷新或依赖级联等条件决定是否刷新；
- 使用应用、跳过、阻塞和失败的结果记录停止或继续失败模式；
- 同步和异步启动、刷新和逆序处理；
- 启动失败之后的可选反向排列回滚；
- 修订报告和幂等的重复处置；
- 在应用或级联失败后出现脏步骤重试；
- 当 Product 处置器失败时可重试处理状态，同时保持其依赖资源的活性，直到清理成功。

每个运行时实例在首次使用时会与同步或异步入口绑定。混合模式被拒绝，回调不能在同一运行时上反转引用一个生命周期操作。生命周期还附着在传递到 `start` 的准确的上下文对象上；重复启动和交叉上下文刷新或处置被拒绝，直至处置完成。失败或取消清理输入清理专用阶段：刷新被拒绝，直到同一上下文重试处置成功。已取消的激活标记其当前步骤的颜色，用于后期的刷新。这使得一个状态机在一个序列化模型后面，同时允许产品选择合适的 API。

激活关系图只描述了副作用顺序。它不是一个服务定位器，依赖注入容器，Product 清单或扩展清单。`depends_on` 从不解决或存储服务。产品构造上下文，持有所有服务实例，选择步骤，并执行每个回调。

## 产品职责

Coding 和未来 Product 适配器保留：

- Product 专用配置记录和未被共享的配置所允许的字段；
- Product 故意覆盖变更标准默认值，校验或允许实地分组；
- 全局和项目设置路径、作用域名称和文件约定；
- Product 仅兼容性方法，命令和 UI；
- 配置副作用选择，依赖订单，回调实现，上下文建造，失败升级和生命周期集成；
- 诊断代码、措辞、严重程度、补救和 CLI/TUI 投影；
- 提供商注册，模型选择策略，并坚持模型选择行为。请求认证的解译仍保留在 AI 中。

Coding 的初始化可能使用 `ConfigActivationRuntime` 来保存并明确它的软件包，资源，扩展，审计和模型刷新顺序。回调仍为 Coding 代码，运行于由 Coding 负责的服务上。移动命令机制不会将这些效果或服务移动到 Harness 中。最初的 Coding 采用是一发启动关系图；现有的会话控制器继续拥有运行时重载行为。

## Model、认证、与凭据边界

`ModelRegistry`、提供商注册和模型选择仍然是 Product 关注的问题。请求认证声明和凭据标题解析仍然是 AI 关切。Coding 不拥有 `AuthManager`，登录或登录命令，凭据持久化或凭据刷新。

Harness 配置从不存储凭据。它可能携带 Product 提供的不透明值，但不得发现敏感信息，序列化凭据对象，选择提供商，解决账户或引用 model/auth 服务。

## 不涉及的范围

此迁移不为：

- 定义通用 Product 配置模式或清单；
- 使激活成为服务定位器或依赖注入框架；
- 将 Product 设置字段，默认值，校验，路径，兼容性或便利 APIs 移动到 Harness；
- 将 Product 副作用顺序、回调、服务或诊断措辞移至 Harness；
- 执行 Harness 中的 Shell 命令或存储凭据；
- 移动 `ModelRegistry`，提供商注册，坚持模型选择或 AI 请求认证进入 Harness。
