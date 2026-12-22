# HarnessTUI 会话交互架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harnesstui/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harnesstui/README.md)（机器辅助翻译）

## 会话恢复契约

HarnessTUI 展示已验证的历史、就绪状态，以及明确标为尚未发送的待处理文本。在恢复、切换和失败过程中，始终区分显示目标与执行目标。

相关恢复契约 [ARD-004](../decisions/accepted/ARD-004-resume-history-and-current-authority.md)，[ARD-005](../decisions/accepted/ARD-005-resume-continuation-commit.md)和 [ARD-006](../decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)。该设计获接受并不意味着可写版本已具备发布条件或性能已达标。

## 职责

[G15 设计](../apphost/foreground-hosted-tui-g15.md) 在现有的控制器和共享的呈现上指定了明确的托管 Mux 终端 Shell。[G16 客户端](../appserver/detachable-local-workspace-g16.md) 通过单独的局部连接使用此共享的 Shell。其安装的附加路由重用会话屏幕和编辑器，带有每个窗口的草稿和绑定的异步控制。Harnesstui 将只读 help/approval 细节绑在当前的 attachment/question 上；的 TUI `TextPager` 只拥有文本布局和导航。进程启动，原生本地连接和应用程序生命周期留在 Harnesstui 之外。

此层拥有可重复使用的 Harness 面向终端交互功能，包括：

- 将中性会话快照和动作调整为 TUI 记录和接口；
- 协调产品无关会话投影状态，例如工具计时和重复结果压制；
- 中性工具结果视图、会话记录区块和确定性呈现投影；
- 产品无关平面终端会话渲染和投影目标超过呈现 —— 准备中的记录和事实；
- 共享 Harness 状态配置，产品弹壳可以弹出并显示；
- 可重复使用的设置页面、Harness 状态配置、接口分帧和模型选择中性 TUI 项的交互；
- 可重复使用的会话读数、pending/working 呈现和输入协调；
- UI-side 审批呈现和决策路由在中性 Harness 审批生命周期定义了相应的端口。

`loushang.tui` 继续拥有终端机制，渲染，布局，输入解码，宿主剪贴板图像获取，通用界面组件和会话记录呈现原始。`loushang.harness` 继续拥有中性运行时和持久化会话契约。HarnessTUI 可能从结构上解释标准规范化的 Session 事件和会话记录形状，而 Product 适配器则提供 Agent 结果转换，能见度选择，命令策略和最终呈现复制。`loushang.coding.ui` 拥有产品 UI 装配，而 Coding 则保留意向类型，策略，品牌和运行时组装。

## 目录互动工作流程

`loushang.harnesstui.commands.interaction` 和 `loushang.harnesstui.selection.interaction` 拥有命令和模型目录的产品无关快照对解析工作流程。一个产品捕获一个不可变交互快照，Harnesstui 预测其通用调色板，解析器返回一个结构 `list`，`selected`，`empty`，`ambiguous` 或 `cancelled` 结果。同步和异步调色板选择器都得到支持。命令描述符仍为不透明，选定的描述符由标识返回；模型交互只消耗产品准备的 `ModelChoice` 值，并返回选定的选择而不应用它。

`loushang.harnesstui.commands.source` 实现一个产品提供同步或异步命令来源进入该不可变快照。它不发现 Session 或定义命令优先；这些保留仍为产品端口和策略。

这些工作流程不获取 Session 目录，解析 Coding 意图，使 model/provider 对象正常化，变更活动模型持续设置或选择产品措辞。Coding 继续拥有 `CodingCommandCatalog`，命令算作本地及其优先，Session 和模型详细适应，端点偏好策略，`ModelSelection` 应用，默认模型持久化，斜命令别名以及所有选择状态，模糊 int 和失败副本。Harnesstui 应用由调用方选择的感知来源命令，包括本地最后命令或只值命令，并解决准备的目录。通用调色板界面组件、补全容器、搜索列表和终端交互机制仍留在 `loushang.tui` 中；仅是现有的 Harnesstui 呈现模块项目调用方提供描述符和选择。

明确模块路径 `loushang.harnesstui.commands.source`，`loushang.harnesstui.commands.interaction` 和 `loushang.harnesstui.selection.interaction` 是这些工作流程的稳定入口。Python 软件包初始化器不添加便利重—导出。

## 设置和编写接口

`loushang.harnesstui.settings.workflow` 拥有可重复使用的设置-dashboard 工作流程：tab 装配，焦点，状态和状态行刷新，模型 - page 刷新以及结构应用效果。产品供应准备 `ConfigRow` 和 `ModelChoice` 快照加回调用于应用配置和模型变更。工作流程从未收到生的 Session 或 SettingsManager。

Coding 保留了它的六个设置代号，标签，getter/setter 映射，校验副本，模型目录收购，端点策略，模型应用程序和默认模型持久化。这些产品事实住在 `coding.ui` 之外；其剩余设置页模块仅是轮次进入共享工作流程端口的装配适配器。

`loushang.harnesstui.surface.factory` 从准备的调色板和中性选择项中构建框接口。标题、字幕、页脚、位置和尺寸仍为调用方提供策略。它不解析 Coding 命令，负载模型，变更一个输入编辑器或决定审批结果。

## 会话附着

`loushang.harnesstui.conversation.attachments` 在宿主剪贴板读完后拥有产品无关提示词图像附着协调。它将一个中性 `ClipboardImage` 坚持到一个调用方供给目录中，得到一个输入编辑器标记相对于一个调用方供给显示根目录，并跟踪等待附着的轨道，因此提交命令遵循组成文本中的标记顺序。读取、不支持类型、配额和持久化失败作为中性结果返回；产品提供自己的状态副本。

宿主剪贴板后端和 MIME 探测器仍保留在 `loushang.tui.clipboard_image` 中。标准配置接收一个注入式机器局部 `RuntimeScope` 和其私有运行树下方的相位定质；产品可能提供另一个目录配置，并将一个中性提示词附着修改为模型呈现值如 `ImagePart`。Harnesstui 不导入 AI 消息类型，也不是硬码的 Coding 工作区布局。

屏幕宿主从一个应用程序拥有的 `RuntimeResourceOwner` 中获取作用域，它也保留了独家运行租约和具体 ArtifactStore。宿主关闭 Product 内部的负责方屏幕后提供运行时上下文，运行本地使用方完成。Harnesstui 继续仅通过 `RuntimeScope` 到剪贴板输入构建器；它不暴露租约或具体 ArtifactStore 到附着代码。在阶段4A 中，交互路径不需要交付物投影；未来的使用方只能收到它们使用的焦点端口。

`DraftStore` 是首选的受约束的负责方。前者输出的 `PendingPromptImageRegistry` 名称在 1.0 状态转换前期仍为兼容性别名。由巢的输入路由器生命周期拥有和处置，而不是 `RuntimeResourceOwner`；共享的作用域只定位其私有的文件。现有应用范围配置回调保留其单应用参数；只有明确的 `ClipboardImageRuntimeStorage` 策略收到一个 `RuntimeScope`。

明确模块路径 `loushang.harnesstui.conversation.attachments` 是这个能力的稳定的入口。会话 Python 软件包的初始化器没有添加便利重—导出。

## 会话状态、队列、与读取器

`loushang.harnesstui.conversation.screen_state` 拥有可重复使用的屏幕会话呈现状态：保留显示记录，记录修订版本，窗口代次，实时助手缓冲区，工具记录替换，待输入队列和呈现准备状态事实。这是 UI 投影状态，不是 Harness Session 生命周期，持久化或运行时编排。

`loushang.harnesstui.conversation.window_budget` 拥有纯活动窗口预算编制算法及其通用省略标记。它在终端宽度之外独立计算来源逻辑行，在记录之间包括一个分隔符行，保留了最新的毗连尾巴，并且可能只将尾三角只保留最古老的边界记录。Coding 继续选择默认行预算，当压缩运行时，完全被逐出的计数如何累积，并释放出使基准重置的理由。

可重复使用的会话记录来源协议，活动窗口来源，记录装配辅助函数和模式会话读取器也在此居住。记录装配可以将历史与一个活窗口合并，保存呈现只保存装饰，复制与活动窗口前缀共享的预测历史后缀，并选择最近的助手文本，但它只运行在产品提供 `DisplayRecord` 值上。Coding 保留了以 Session 为后端的来源，因为它仍然实现了 Coding Session 历史和 AI 消息形状。

`loushang.harnesstui.conversation.queue` 拥有防御队列读数，清除了队列正常化，还原草案，`PendingQueueView` 装配在会话上——类似端口。产品保留队列可用性策略，追踪汇以及决策关于何时显示或恢复队列的输入。

此切片不拥有会话生命周期，持久化，运行时编排或 Agent/AI 对象构造。状态和活动窗口算法在移动到这里后保留了现有的语义。递增会话记录分解，使缓存、承诺和草稿分解、流式输出 Markdown 再利用和尾片剪切在 `loushang.tui.ui_parts.transcript` 中实时；Harnesstui 不重复或包裹渲染引擎。

Coding 产品绑定导入这些负责方直接。兼容性重制导出不得重制；`loushang.harnesstui` 绝对不能依赖 Coding。

此切片引入的稳定导入是明确模块路径 `loushang.harnesstui.conversation.screen_state`，`loushang.harnesstui.conversation.window_budget`，`loushang.harnesstui.conversation.queue`，`loushang.harnesstui.conversation.reader` 和 `loushang.harnesstui.conversation.source`。会话 Python 软件包尚未暴露更广泛的便利 API。

## 工具 Transcript 与状态配置

这个迁移切片保留了 Agent，AI 和 Product 模块的可重用呈现核心独立。可选 Agent 装配位于单独的绑定模块中。

`loushang.harnesstui.conversation.tool_transcript` 拥有中性工具结果视图和用于将工具活动投射到会话记录的显示器契约。它的输入描述了呈现准备的事实而不是 Agent 或提供商对象。确定性会话记录状态，块构造和记录投影属于这里，因为它们可以跨以 Harness 为后端的终端产品重用。

`MappingToolTranscriptViewAdapter` 和 `build_mapping_tool_transcript_projection` 扩展了标准映射形状 Session 事件契约. 现有的负责方。适配器再利用 `ToolTranscriptProjectionBinding` 和 `ToolTranscriptProjector`；这不是第二个投影器。

`loushang.harnesstui.conversation.agent_binding` 是可选的 Agent 配置。它由现有的中性历史工具会话记录，平面目标，屏幕目标负责方组成，具有稳定的 Agent 事件和消息契约。它拥有标准的 Agent 历史处置和结果转换而无需重复它们的投影引擎。产品导入这个模块当它们需要 Agent 会话时；中性模块不要急着导入。

`loushang.harnesstui.conversation.agent_application` 拥有准备的 Agent 屏幕和纯应用程序状态。对于活屏幕产品，它也拥有会话记录历史的原子会话开关刷新，事件订阅，状态上下文，完成提供商和审批呈现器。产品注入完成加载器和问题日志。相邻的 `loushang.harnesstui.conversation.agent_surfaces` 模块组成标准恢复，从现有的接口组件中删除，叉，重命名，Agent - 树和侧问题工作流程端口；它不拥有 Product 连续性提供方，设置，诊断信息，热键，模型策略或复制。

Coding 不再拥有一个平行的意向解析器，会话控制器，动作宿主，历史处置表，工具投影器或 plain/screen 事件适配器。它的产品绑定提供命令目录，回调，Product 复制，附着对-AI 转换，设置接口，审批呈现和最终渲染器配置。这保持了依赖从 Coding 到 HarnessTUI 的指向，同时保留了 Agent-自由中性会话核心。

`loushang.harnesstui.status.line` 拥有一个共享的 Harness 状态配置及其产品无关呈现规则。产品 Shell 提供配置的值，并决定这些值何时值变更。这个能力不是通用的 `loushang.tui` 状态栏机制：TUI 继续拥有界面组件，布局，造型原始，无效和帧渲染。Harnesstui 不得进入这些机制或引入第二个状态栏运行时。

`loushang.harnesstui.status.snapshot` 拥有中立地位事实。`loushang.harnesstui.status.provider` 负责通过回调获取状态配置，并处理与具体产品无关的状态栏设置变更。`loushang.harnesstui.status.persistence` 在不导入产品管理器的情况下将这些设置调整为调用方提供鸭子类型的设置存储。`loushang.harnesstui.status.plain` 拥有压缩，行面向工具栏投影相对于呈现状态值。Coding 继续拥有实时 Session 读取，具体设置存储，作用域选择以及提供商更新时间。已删除的 Coding 状态模块不是兼容性再导出。

这些显式模块路径是这个切片的稳态导入。Python 软件包的初始器不需要提供方便再导出。

## 会话事件投影

`loushang.harnesstui.conversation.projection` 拥有可重复使用的状态机，将中性会话事实投射为 `ConversationProjectionTarget`。它坐标为运行起始，队列快照，助手流式输出，工具调用快照和经过时间，重复工具结果，重复助手错误。`SessionConversationEventAdapter` 将已有的负责方扩展至路由，标准规范为 Session 事件映射。它通过注入的 `ToolTranscriptProjectionBinding`，在结构上消耗消息角色和文字，并消耗代表工具值；它从不导入 Agent，AI 或 Coding。

`loushang.harnesstui.conversation.plain_target` 拥有可重复使用的 Plain 投影目标及其通用的 retry/compaction 状态副本。Coding 直接向共享的适配器中注入能见度旗帜和 Agent 工具结果转换；删除前 `coding.presentation.tui.events` 外观接口。`loushang.harnesstui.conversation.screen_target` 拥有可重复使用的 Screen 投影目标：它将中性事实映射到一个产品无关 Screen App 端口上，包括乐观的用户-echo 处理，助手生命周期调用，工具记录 upserts 以及压缩记录分发。Coding 注入了它的运行工具标题解析器，工具记录投影器和 retry/compaction 状态副本，因此工具标签和所有产品的措辞仍然保留在 Harnesstui 之外。

接口在队列读取，文本加入或工具渲染之前的共享适配器中发生利息检查。这保留了 Plain 和 Screen 独特的事件兴趣，防止被忽略或重复的事件变更注入的 Product 工具递归运行时。队列读取器再利用 `conversation.runtime_view.stable_string_queue_reader`；投影模块不创建另一个队列抽象。工具经过时间括号结果适应和中性投影，而如果投影失败，每个目标都会保留其先前的清理行为。

助理文本增量形成严格的通过热路径。共享的适配器必须直接调用 `ConversationProjector.assistant_delta`，方法必须直接调用目标，而不构建中间的事件，动作列表，tuple，映射，生成器或凸起的缓冲区。缓存、分割、无效、帧装配和终端的写法仍保留在 `loushang.tui` 和产品渲染器中；此投影层不替换或绕过 TUI 渲染契约。

上面的 `projection`，`plain_target` 和 `screen_target` 模块路径是这个能力的稳定的导入。Python 软件包的初始化器不提供方便 Re-导出。

## 会话屏幕装配

`loushang.harnesstui.conversation.screen_frame` 构建产品无关工作行，待队列状态栏，底部帧几何从 `ScreenConversationState` 开始。产品在构建屏幕绑定时注入不可变副本一次；渲染时没有分配配置副本。

`loushang.harnesstui.conversation.screen_app` 拥有可重复使用的全屏会话 Shell：状态转换，助手流式输出协调，会话记录读取器接口，使请求通过时间调度，活动窗口替换，会话记录区域同步以及屏幕布局。它直接持有规范 `loushang.tui.ui_parts.transcript.TranscriptRegion`，并保留记录列表，缓存和标识段。

Coding 保留了真正的 `ScreenCodingTuiApp` 子类。绑定提供了它的输入编辑器提示词，帧副本，主题，欢迎面板，会话记录呈现，320 行预算，压缩措辞，路径压缩和工具输出预览策略。共享的应用程序不包含导入 Coding，AI，Agent 或生产品事件。明确 `screen_frame` 和 `screen_app` 模块路径是稳定的；会话 Python 软件包初始化器不会重现导出。

## 会话 Transcript 样式

`loushang.harnesstui.conversation.transcript_style` 拥有可重复使用的呈现已准备好的会话记录语法，将语义片段映射到主题符号。它承认工具标记，动词，旗帜，活动动作，连接符，时间和省略元数据，错误以及工作分割符，然后在不改变纯文本或可见宽度的情况下添加 ANSI 的造型。

Coding 仍然拥有 `_coding_line` 和 `_coding_lines` 中的 glyph 和 rail 转换，其默认主题令牌值，路径压缩，重复 command/timing 压制以及工具输出预览策略。共享样式器不参与分割，缓存无效，帧规划或终端写入；其模块级正则表达式，片段顺序，每行调用形状仍然是冻结渲染性能契约的一部分。上面的显式模块路径是稳定的，不由会话 Python 软件包初始器再导出。

## 会话交互控制

用于全屏会话的可重用控制面命中8个明确入口：

- `loushang.harnesstui.conversation.clipboard_policy` 拥有标准运行作用域化的草稿路径，配额策略以及会话剪贴板图像的用户造型副本；
- `loushang.harnesstui.conversation.input_policy` 拥有中性预测输入能力、方向-first/fallback 策略和会话按键绑定定义；
- `loushang.harnesstui.conversation.input` 坐标解码为输入，完成，接口，运行式投递模式和中性附着；
- `loushang.harnesstui.conversation.control` 坐标中止，方向以及后续动作在调用方上——提供控制器和状态回调。它还定义了不可变 `ConversationTextAction` 和结构 `ConversationActionHost` 产品端口；
- `loushang.harnesstui.conversation.dispatch` 拥有产品无关分发，结果呈现和稳定的事件流生命周期；
- `loushang.harnesstui.conversation.run_context` 拥有 UI 订阅清理，稳定排放，追踪和上下文退出排序；
- `loushang.harnesstui.conversation.host` 拥有标准中止 settling/follow up/steer/local/dispatch 路由状态机和动作宿主端口；
- `loushang.harnesstui.conversation.screen_runner` 拥有在显式屏幕上可重复使用的终端 read/route/run 循环，路由器和结果端口。

`ConversationInputRouter` 是唯一的 Harness 会话输入语义负责方。它解释 idle/running Enter，运行的提交引导或后续，等待队列恢复以及会话取消。它重新使用 TUI `ComposerInputTarget` 和编辑器辅助函数的功能，但不将整个事件委托给通用 `loushang.tui.InputRouter` 作为第二个运行状态路由器。通用 TUI 只发出中性 prompt/editor 信号，没有会话运行状态。

这些模块从中性 UI 值构建会话交互。他们不拥有 Harness Session，运行时构造，Product 意向类，模型渲染图像类型或命令策略。`ConversationRoutingProfile` 接收解析器，退出谓词，本地动作映射，后续投影，命令副作用解析器和生命周期作为明文回调，然后将它们编译成现有的 `ConversationHostProfile`。Harnesstui 的标准剪贴板配置拥有运行扫描 `drafts/clipboard` 中转和通用结果副本；Coding 保持 `PromptIntent` 和 `BashIntent`，`ImagePart`，Session 和可观测性的设置，及其中断，队列和错误消息。

动作宿主是依赖反转扩展接口，而不是第二生命周期或分发引擎。Plain 产品可能构成现存的运行控制，分发以及后面的结果呈现器。屏幕产品可能将生命周期职责归属保留在 `screen_runner` 中，只绑定宿主的4个动作方法。`loushang.harnesstui.testing.action_host` 为回放提供相应的回调适配器，而不将产品策略引入共享的层。

屏幕运行器对已有的渲染调用进行坐标，但不移动或替换会话记录分区，无效化，使缓存，帧装配或终端写入。那些热的路径职责和独立的渲染性能契约保持不变。会话 Python 软件包初始化器故意不重置导出这些入口。

`AgentScreenConversationApplicationBinding` 和 `AgentPlainConversationApplicationBinding` 为 Agent 产品组成这些现有的端口。它们绑定共享历史，事件投影，状态，队列，恢复提示，追踪事件，会话记录来源，并反转清理，不另创建 screen/plain 宿主。Coding 的 `ui.mode` 仍然是屏幕应用的 Product 装配根，接口管理器，controller/action 宿主，渲染器，完成，复制，主题和策略。原 `loushang.coding.presentation.tui.runtime` 反射外观接口退役。恢复 - hint 发现和标准 Agent 会话历史投影生活于 `loushang.harnesstui`；可重复使用的页脚状态位于 `loushang.harness.session.footer` 中，因此非 UI 会话代码从不 UI 层的导入。Coding 只提供 Product 命令前缀，坚持会话加载，最终呈现和复制。Agent 审批演示人绑定和 Session 状态转换清理扩展了现有的 `AgentScreenConversationApplicationBinding` 模块。它们只依赖于结构 Agent 会话和屏幕接口端口，所以每个 Agent Product 都使用相同的绑定和清理机制。产品继续拥有审批策略，接口呈现和回退副本提供给绑定。

## 会话应用宿主装配

可重复使用的应用程序 Shell 被拆分为狭义的，显式的入口：

- `loushang.harnesstui.conversation.application_host` 拥有制备的平原和屏幕运行测序，订阅生命周期，历史安装以及干净的退出回调；
- `loushang.harnesstui.conversation.plain_app` 由中性平原生命周期，路由，status/settings 视图，信息呈现和结果呈现组成，来自注入产品端口；
- `loushang.harnesstui.conversation.plain_prompt_host` 拥有一发和多发轮次平原提示词循环，超过准备的回调；
- `loushang.harnesstui.conversation.history` 发送持久化中性 `ConversationRecord` 载荷进入呈现准备中的会话记录记录；
- `loushang.harnesstui.conversation.transcript_display` 拥有通用显示器的变换，如重复命令压制，渲染-width 选择和绝对路径压缩；
- `loushang.harnesstui.conversation.startup`，`.resume`，`.runtime_view` 和 `.debug_action` 拥有小型的呈现准备的视图模型和确定性 UI-side 顺序。

这些宿主从未获得一个 Coding Session 或 Runtime，也不解释生 Agent/AI 事件。Coding 通过申报的配置和端口提供其 command/model/debug 策略，生事件和会话记录适配器，工具标题和预览，启动事实，恢复命令，复制，产品效果。

## 纯文本会话呈现

`loushang.harnesstui.plain.renderer` 拥有可重复使用的 plain-终端渲染器：stdout 刷新缓冲区，助手缓冲，会话记录缓冲区投影，Markdown 和终端区块，status/error/tool 呈现宽处理以及中性呈现配置。它只消耗 TUI 记录，中性工具块和呈现状态值。

Coding 保留了稀疏的 `PlainCodingUiRenderer` 配置适配器。适配器拥有 `Loushang TUI` 标题，`/feedback` 中断副本，Coding glyphs，行映射和 Ran/Tested 命令回退。现有共享事件适配器和 Plain 目标拥有事件路由；Coding 保留 Agent 工具结果的适应，并注入 Plain 专用的事件利息旗。

共享的 Plain 渲染器和目标不参与 Screen 处理流程的会话记录分区，无效化，缓存，帧装配或终端写法。冻结的路径职责仍留在 Screen 产品渲染器和 `loushang.tui` 中。

稳定导入是明确模块路径 `loushang.harnesstui.plain.renderer` 和 `loushang.harnesstui.conversation.plain_target`；它们的 Python 软件包初始化器不能提供方便 Re-导出。

## 设置、选择、与接口装配

一般设置词汇属于终端框架。`loushang.tui.settings` 拥有 `ConfigRow`，共享设置主题，数值格式化，行查找，输入辅助函数以及可重复使用的 `SettingsListPage`。它没有 Harness 或产品依赖，可以被任何终端应用程序使用。

Harnesstui 拥有这些通用界面组件组装的可重复使用的交互：

- `loushang.harnesstui.settings.page` 为通用 TUI 设置列表提供了兼容性名称 `ConfigSettingsPage`；
- `loushang.harnesstui.settings.dashboard` 拥有制表板设置 Shell，静态信息页，focus/footer 交互以及中性状态和用法视图模型；
- `loushang.harnesstui.settings.model` 拥有模型在产品上设置相互作用提供中性选择；
- `loushang.harnesstui.status.settings` 拥有状态行设置行，预览，并在中性状态配置上进行交互；
- `loushang.harnesstui.surface.view` 拥有框架底部接口视图及其信息页滚动行为；
- `loushang.harnesstui.surface.factory` 拥有纯信息和命令接口建构器，高于呈现已准备好的文本和中性 `SelectItem` 值；
- `loushang.harnesstui.surface.controller` 拥有应用程序侧接口意向正常化，提交分发，bottom/overlay 投放簿记以及瞬态审批呈现序列化；
- `loushang.harnesstui.selection.model` 拥有 scoped/all 模型选择值大于产品提供 `SelectItem` 值；
- `loushang.harnesstui.selection.catalog` 拥有不透明 `ModelChoice` 及其文本，完成，调色板，匹配，设置列表以及选择器 - row 投影；
- `loushang.harnesstui.commands.presentation` 拥有鸭子类型的命令文本，完成，调色板，匹配，显示顺序和选择器 - row 投影。

这些模块本身的可重用交互机制，布局，已有的共享副本以及视觉行为，但不包括产品数据或决策。接口协调器使 UI 意图正常化，并将审批演示文稿序列化；它永远不会解决审批策略，执行一个被守护的动作或者拥有审批审计状态。Coding 继续拥有设置——管理器持久化，模型和命令发现，模型应用程序，命令目录和斜线命令策略，状态提供商更新，审批 resolver/runtime 绑定和产品复制，并将产品数据改编为中性标签和选择。通用 `Surface`，`SurfaceHost`，`SelectionSurface`和 `SearchableList` 机制，包括实际聚焦，堆栈，几何和宿主生命周期，仍留在 `loushang.tui` 中。协调器没有参加会话记录渲染，使无效，缓存管理，帧装配或终端写入。

模型设置页面释放出共享的 UI 意图 `InputIntent(kind="setting", text="model.current", note=<choice value>)`。产品决定如何解决、应用和坚持不透明选择值；Harnesstui 从不调用 Session 或设置管理器。

上面的模块路径是稳定的导入。Coding 直接绑定所准备的产品数据和回调，而不分级或再导出这些共享执行；Python 软件包初始化器不添加方便导出。

## 加载输入职责归属

原生屏幕第一启动在 Product 准备开始主机前在 Linux，macOS 和 Windows 上使用相同的独立加载 input/render 负责方。协调器在 Product UI 绑定前加入该负责方，并保留草稿，输入 parser 和原生解码状态。排队装填输入在提交前进行处理。TUI 提供可转让的读取器适配器；HarnessTUI 不使用导入平台后端。契约和未完成的原生 macOS/Windows 校验参见 [ARD-009](../decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)。
