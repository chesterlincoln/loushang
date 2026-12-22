# 会话的统一访问接口

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-facade-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-facade-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.session.SessionFacade` 基于已装配的可选 Agent 会话，为 Product 提供标准操作接口。它通过职责明确的小型端口组合 Harness 现有的运行时，不会新建 Agent 循环、会话记录仓库、工具注册表、命令目录或压缩实现。

该外观接口提供以下功能：

- 稳定的会话标识，以及由 Product 持久化的显示名称更新；
- 感知队列的状态查询，以及会话记录的上下文、记录项和文件读取；
- 访问已启用的工具及命令目录，按顺序分发命令；
- 提交提示词、引导、跟进、查看或清空队列、订阅运行时事件、继续、中止以及等待空闲；
- 执行选定的命令工具，支持转发输出、取消和重试；
- 通过统一的会话记录检查接口查看分叉候选项和助手文本。
- 读取与产品绑定的提示词模板，显式发起异步、尽力而为的资源刷新请求。
- 通过 Product 提供的端口执行可选的诊断查询和软件包操作。Harness 外观接口不选择诊断信息存储，软件包来源，物化器，序列器或信任策略。

`SessionControlPort` 是标准宿主和 Product 适配器使用的这个外观接口的狭义，非基因部分。它包含标识，prompt/queue/abort 控制，运行时事件订阅，重试控制以及与 Product 绑定的维护控制。它故意将模型选择，提供商认证，扩展 UI，Product 命令模式，Bash 选项和呈现载荷排除在外。

`SessionOperationRuntime` 是能力组合在一起的调用层在一个绑定的 `SessionControlPort` 之上。它使输入，队列，生命周期，标识，重试和维护可用性明确而未定义 RPC 命令模式。产品可能只暴露出选定的群体，并保留自己的 request/response 映射，任务生命周期和错误措辞。

宿主接收到一个 `SessionOperationResolver`，而不是保留一个绑定在具体 Session 上的运行时。解析器在新，还原，分叉或克隆后从 Product 的当前控制中构造操作运行时。它的动态形态需要活性的运行时 Session，并且永远不要回到以前捕获的 Session。固定会话宿主通过 `session_operation_resolver` 明确约束其控制。在提交的轮次结算后返回 `prompt()` 操作；宿主不将第二个 `wait_for_idle()` 附加到普通提示词分发。明确的闲置等待对于独立启动的操作，如中止收尾和遗留的 RPC 等待命令仍然有效。假想和 Work 适配器共用同一已结算的提示词契约，不显示可配置的 " 等待提示词 " 模式。

运行时的 `abort_turn()` 操作只停止当前轮次。TUI 层的 `stop_active_interaction` 是显式组合操作，还会清空 Session 队列并中止选定命令的执行。

可选操作组不可用时返回 `SessionOperationUnavailableError`。若 Product 的具体实现缺少方法或在内部抛出 `AttributeError`，应视为编程错误，不得将其转换为“不可用”结果。

`harness.session.facade_optional` 组织面向 Product 的各组可选操作，包括应用输入、设置、模型、诊断、软件包及扩展。各组分别准入。`SessionFacade` 继承其无状态转发接口，现有方法和构造器端口保持不变。可选层只负责类型化委派和能力缺失时的稳定回退，不负责发现 Product 能力，也不通过动态属性转发实现公开操作。

旧版 RPC 命令组直接依赖模型与设置、会话记录、Bash、生命周期索引和命令目录时，使用职责单一的私有 Product 协议。这些协议只在局部限定类型，既不另建 Session 外观接口，也不公开涵盖全部能力的 RPC 接口。

审批展示通过可选的 `SessionApprovalInteractionPort` 接入。它将展示方绑定、响应、权限快照和权限操作委派给 Product 现有的解析器。只有 `ApprovalBroker` 管理待完成的 Future、超时、回退与取消。展示方绑定返回带代次保护的租约。绑定新的展示方会原子替换旧租约，沿用原动作 ID 和 Future 重新投递尚未解决的请求。关闭当前租约会拒绝该 Session 的全部待审批请求。已被替换的旧租约不能解除新展示方的绑定。

`SessionRuntime` 型，Agent 会话记录配置型，会话能力运行时型，维护型运行时型仍为自己的负责方。外观接口只通过一个可重复使用的 Product 接口使其已经绑定的操作可用。

## 产品绑定

Product 提供其已经获得的：

- `SessionRuntime` 与轮次策略，应用程序输入策略，事件路由和会话记录提交绑定；
- 装有会话记录、工具、命令、命令执行、视图、重试、标识、维护、资源和可选 diagnostics/package 端口的 `SessionFacadePorts` 捆；
- 提示词内容、model/thinking 选择、上下文策略、生命周期清理和通道事件投影。

视图端口可以把状态和上下文用量投影为 Product 自身的领域类型。外观接口不强求所有产品共用一种会话状态模式或命令结果模式。

## Coding 绑定

Coding `AgentSession` 继承了可选的 `_ResumeContinuationSession` 配置，后者继承了相同的 `AgentProductSession` 和外观接口。它初始化了共享的接口，而不拥有私有转发的外观接口。它将其现有的会话记录，工具，命令，命令执行，检查，重试，标识维护，资源刷新运行时与该共享的接口结合，连同其诊断信息桥和 Coding 软件包控制器。共享的外观接口只拥有委派契约；Coding 保留了软件包 catalog/materialization 策略和诊断信息的措辞。它保留了模型目录和认证解析，提供商注册，默认工具和提示词内容，Coding 命令处理器，扩展 API 事件和 `user_bash` 映射，Pi 风格的协议别名，package/root/trust 策略，诊断的措辞，压缩策略，生命周期清理和 TUI/RPC/HTML 投影。

Harness 用原生 snake_case 参数和结果记录暴露了中性 `BashExecutionRuntime`。没有 Coding Bash 控制器或 Pi 风格的 `executeBash`/结果别名层。

`AgentSession.session_control` 将 `AgentSession` 本身暴露为 Harness `SessionControlPort`；没有私有的外观接口对象。Coding RPC 路由共同控制命令到 `SessionOperationRuntime`，同时保留其遗留的事件订阅回退和 Pi JSON 投影：后者携带 Coding 事件名称，别名，关联字段以及可选的工具渲染，所以是 Product 适配器而不是 Harness 事件模式。

标准 Coding Channel 适配器将一个 `WorkOperation` 输入 `loushang.harnesswork.WorkRuntime`；它仍然是注入的 Channel 端口，而不给 Channel Harness 依赖。它的 Coding 领域执行器拥有 Work 执行和取消连接绑定的会话。

## 依赖规则

`harness.session.facade` 和 `harness.session.facade_optional` 可能依赖于 `SessionRuntime`，Harness runtime/event/tool 契约和工作区输出类型要求的公 Agent/AI 消息值。导入 Coding，一个 Product 存储，model/provider/auth 运行时，扩展跑者 API，Product 配置或任何 UI/RPC/HTML 模型也不得使用。Product 策略通过绑定的端口而非导入。可选层绝不能用导入和核心外观接口；这保持了依赖方向的循环。
