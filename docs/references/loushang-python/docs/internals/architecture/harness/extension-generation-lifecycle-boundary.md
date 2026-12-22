# 扩展和资源的代次管理

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/extension-generation-lifecycle-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/extension-generation-lifecycle-boundary.md)（机器辅助翻译）

## 设计决策

一个会话保持一个稳定 `ExtensionRunner`。重新装入会构建一个未公布的候选项代次，而不是在原位变更那个跑者。有序的处理流程是：

1. 重新装入 Extension 和资源声明；
2. 让候选项发现其资源贡献；
3. 准确 Extension/generation 负责方下的候选项级实时贡献项；
4. 在一个同步边界上公布候选项运行时状态和资源绑定；与
5. 发布之后的替换代次倒置。

马场跑者是唯一的 Extension dispatch/runtime 负责方。候选项代次再利用它的装配状态和现有的注册原始物；它们不是第二个插件容器、服务定位器、能力图或事件总线。

## 声明预检

每个制备的代次都会冻结一个规范，修改其运行时能力声明的快照，并授予权限。Product 可以注入一个同步，只值的预检，通过最初 Session 构造时使用的准入和解析规则来预测候选项。候选项准备之后但资源发现，激活，注册发布之前的预检运行或任何能力图变更。

如果有效的关系图负责的 Provider 输入会变更，则 Product 拒绝候选项与 `extension_graph_provider_restart_required`。诊断识别了更改的槽位，并编辑了指纹，从未编辑工厂，回调对象，路径，环境值或凭据。现有的候选项回滚路径随后保留了原有的 Extension 代次，资源捆，注册，挂载代次和使用方租约。失去声明和内容专用变更不会制造关系图变更。此桥不是 Provider 注册表型，也不执行关系图热置换。

Coding 目前只允许 `interaction.side_question` 的 Extension 替换。初始选择由 `harness.session` 契约版本 1 挂载；后有效添加，去除或选择变更被与有类型的重启要求的诊断相同的前发现预检拒绝。一个不变的声明可以使其刷新的内容没有另一个关系图绑定。

Coding 如果被要求保护一个最初挂载的由 Extension 负责的资源 Provider，则仍然无法建造，因为最初需要验证的 declaration/resolver 状态不是这个契约的一部分。打开 Provider 扩展接口需要单独的依赖闭合重置决策；CLA6 并不意味着部分支持。

## 注册职责归属

每个被接纳的 Extension 有一个包含 Extension ID，稳定运行时 ID 和代次的 `RegistrationOwner`。`ExtensionGenerationRegistrations` 收集了准入和任何后来的 hook/API 变更过程中产生的准确的 `RegistrationLease` 值。准入使用一个设置的 `RegistrationScope`；后发布的变更用途承诺1 - 条目作用域。卸载按反向顺序处理作用域和负责方，在取消获胜前加入异步清理，从不删除属于另一个负责方的同名注册。

工具和 Provider 注册表保留了它们的兼容性外观。实时代次路径使用精确的标识，隐形舞台层，分层的胜利者修复。`RegistrationScope.commit()` 在同步发布点激活了阶段租约；部分激活在错误逃逸前按反向顺序回滚。代次扫描的 Provider 去除是负责方扫描的墓碑层，而不是兼容外观层全局名称的调用去除；候选项回滚因此揭示了之前的获胜者。初始化工具兼容性条目只有在准确的 `ToolDefinition` 和来源来源信息匹配时才能被代次 1 采用。初始化冲突解析期间被拒绝的同名 Product 工具不被 Extension 运行时采用或反弹。Provider 动作从一个负责方在调用顺序中减小，包括阶段 register/register 和 unregister/register 序列。负责方扫描 Provider 墓碑暂时解开关联的来源扫描 API 适配器通过不透明 AI-owned 修复令牌，因此回滚完全恢复了两个接口。命令，钩子，旗帜，快捷键，渲染器和资源声明仍然是不可变 Extension 装配中的数据；发布换掉装配，而不是为每声明个代币创造活注册表代币。

## 发布与失败语义

发布之前，上演的 Tool/Provider 层并不是有效的赢家。同步初始准入失败使用每个租约精确的非等待回滚并重置设置作用域，因此重试不能继承隐藏的舞台条目。异步候选项的失败或取消只使候选项绑定状态失效，每候选项注册反转。老跑者状态，资源绑定，注册以及之前发行的上下文租约仍然为权威，可以使用。

发布不进行等待。跑者装配和资源绑定在同一个同步调用中被更改。如果资源提交或视图重建失败，则在错误逃逸前恢复，候选项注册则回滚。发布成功后，旧上下文租约成为过期，新代次即使加入旧代次清理时调用方取消，仍保留权威。清理失败后仍保留为重试失败；不再调用已经成功的确切处置者。

当一个 Product 提供不重装的资源绑定时，舞台会话端口会激活或刷新现有的代次，而不是制造空置替换。产品与另一个 Extension 运行时保留了之前的无效刷新 - bind 兼容性路径，除非它们明确暴露了舞台代次扩展接口。

## 持久化边界

候选项激活至发布或回滚，旧代次停用和关闭清理共用一个跑者本地生命周期关卡。关闭标记了释放关卡之前处理的跑者，因此一个已经制备的候选项在清理和所有后来的 bind/refresh/API 变更失败时拒绝操作之后无法发布。整个关闭和停用扫荡，而不是只有一个处置者，在调用方取消重提前加入清理。可重试退役——代次清理仍归跑者所有，直到后来的尝试成功。发布失败在注册同步回滚但在异步候选项处置开始前恢复了之前的资源和视图。

世代状态和活回调不是会话记录的事实。一种制备的模型请求通过现有的 Model 输入会话记录协议继续使用提交规范提示词，消息，工具模式，选项和 Provider 载荷材料。因此，历史重建使用内置的事实，不读取已删除的 Extension 来源文件或检查当前实时的代次。此变更不引入交付物存储。

## 产品绑定

Harness 拥有候选项准备，准确的注册收藏，上演资源发布，回滚，停用和关闭清理。产品供给资源加载，设置激活，Tool/Provider 绑定端口，诊断投影以及 prompt/tool 视图重建。Provider 凭据，Extension trust/admission 策略，Product 提示词和呈现仍然停留在这边界之外。

## 范围之外

- 不得在依赖的能力关系图之间任意更换热量；
- 没有通用事务管理器或全局插件上下文；
- 不将每个 Extension 贡献转换为顶级能力；
- 无变更至钩子失败封装；与
- 无新 Blob/Artifact 持久化协议。
