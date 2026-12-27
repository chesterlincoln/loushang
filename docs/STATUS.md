# Loushang Rust V1 研发状态

**完整产品尚未交付。** [产品交付目标](PRODUCT.md)覆盖 P01–P09。基线 1.3 仅为首个修复流程的阶段成果。 [逐项验收](acceptance/README.md) · [整体终审](reviews/system/acceptance-1.3.md) · [启动方法](../README.md) · [设计与评审索引](design/README.md)

## 最新交接

北京时间 2026 年 12 月 28 日。已提交的交接截点为 `rust/main@d872cca3d`。继续工作时从[实施清单](work/README.md)和[逐轮放行与退回记录](reviews/system/launch.md)核对截点之后的变化。下方旧批次的“下一步”只说明当时的进度。**P01–P09 均未完成产品终验。** A 修复及撤销、B 跨文件新增、C 只读分析共五个任务实例尚未在同一候选交付。真实模型、四端 160 格及 Linux 安装和维护仍须另验。

| 责任与范围 | 截点时可实测的入口 | 下游还须完成 |
| --- | --- | --- |
| AI 和 Agent，R01–16 | [账号和参数检查](design/ai/43-authorization.md)、[尝试与传输记录](design/ai/45-report.md)、[轮次与派发](design/agent/12-shift-budget.md)、[角色交接](design/agent/14-roles.md) | 多项已有本机或独立消费者证据。R28、U、L 补真实跑通、重连及产品内切换，逐条回核历史缺口 |
| Harness 会话和采样，R17–30 | [新会话文件权限](design/harness/05-writer.md)、[逐次核窗](design/harness/47-attempt-window.md)、[持久摘要](design/harness/48-compaction.md)、[队列采样](design/harness/50-record-queue.md) | I70 让新件在严格掩码下可跨进程重读，未改历史件。I58 可确认并重开摘要。I69 能拒绝过时的队列，但准备成功仍不能证明送达 |
| 工具治理，R31–34 | [审批和原控制者](design/harness/43-control.md)与[独立保管和结清](design/harness/49-custody.md) | I68 支持原号查证，不能从取消推断资源已释放。R40–41 仍须接入外部执行、持久意图与重启后的结果核对 |
| 项目、Coding 和 AppHost，R17、R35–44、K34–36、U03 | [重开项目](design/hosting/14-registration.md)、[受管查询](design/production/11-inquiry.md)、[连续浏览](design/apphost/10-browse.md)与[命令启动和回收](design/hosting/15-launch.md) | I71 允许向前或向后读，换版停止。I56 已修复 I48、I53 退回的问题，能区分启动失败与程序退出。真实仓库检查、差异、撤销和多角色任务仍待接通 |
| 插件、方法与工作，K01–33 | [制包](design/plugins/09-pack.md)、[核对](design/plugins/08-verify.md)、[本地安装库](design/plugins/10-local.md)与[静态组合](design/plugins/11-composition.md) | I63 可按原号核对安装、更新和修复。I72 检查能力依赖和槽位冲突，不激活插件。K05 需核 K04、R31 的接入前提，再验证共享依赖与撤权。方法、角色与履约仍开放 |

**恢复顺序。** 截点后的 `d0f5d532f` 已通过 [R36-B 只读副本](design/hosting/17-copy.md)实施评审 I73，可从只读实例取对照件。Hosting 汇合前须复核旧 apply 的复杂度和未选故障测试。现有 [R36-A 保存](design/hosting/16-save.md)限受信协作写者，普通仓库不能自动覆盖。R37 需另证写后归属和失答。并行启动 R28-B 的真实准备与送达核对、R27-B 的触发与恢复，R29 沿用在途 HR25 工作树，先按原工作逐次核对，禁止推定已提交或自动重发。其他 K、U、L 项依[实施清单](work/README.md)的前置逐项派发。

**截点证据。** 在 `d872cca3d` 的干净导出上合跑 compact、custody、plugin_composition、record_queue、session_mode，五个顶层目标共 59 项通过。另有一项权限故障注入默认忽略，单独实测见 I70。未重复计入子进程。未做工作区全量或真实产品终验。

沿用[上次覆盖复查](reviews/system/resume-r2.md)的标准卷核对方法。139 卷的 4896 项输入及 695 份回执与索引相符。所选 844 个文件中 368 个在实施卷能查到同路径同摘要，476 个未在这些卷查到同路径。含退回卷和背景材料，不能以此认定评审通过、判定其他归档中无证据或推算产品完成率。G01 继续逐件核实角色、阶段、版本和变更影响。

## R2 恢复位置

2026 年 12 月 27 日，用户恢复 Goal 后更新了评审要求。按 [Goal R2](GOAL.md) 继续完整产品研发，停止通过 MCP 调用 DeepSeek 和 Kimi 评审。产品真实模型验收与四端实操要求不变。

依照[现行规范](../AGENTS.md#4-两轮独立评审)，作者自评后并行委派四名独立 Codex 评审者，设计、实现和终审分别取证。此前 [RULES-R8](reviews/system/quality-rules.md) 及下列外部回执保留实际身份，未闭合轮次按现行规则补审。

[HR06 会话动作](reviews/harness/transition-quality.md) D3 与 I1 已完成同版独立评审。单写者分开判断、保存和发布。85 项同选对照另加 1 项保存失败回归，通过三例和独立消费验证。没有改变公开入口或格式，未签收并行执行、跨进程恢复或完整产品。

[HR09 追加与接管](reviews/harness/input-commit.md) D4 已补齐五份隔离设计结论。仅证明受信单写者可将一条补充记入本地会话。[HR12 持久取件](reviews/harness/staging.md) D1 的五份结论只确认取件可查询，不能据此再发模型。[HR13 文字上下文](reviews/harness/steering-context.md) D3 的队列纳入方式已完成隔离评审，与 HR09 的主会话追加互为备选。正式宿主还须持久核对独立进度，验证恢复、迁移、模型取件和实际呈现。

[HR14 输入交付](reviews/harness/input-delivery.md) D1 用现有 Agent 和 HR09 隔离原型核对了实际离线请求。首次回复丢失后再次调用可重复发送，已复现并在原型内限制为一次运行。正式 Driver 尚未接入。接入前需保护发送意图、完整队列和重开前的原历史，并将运行结束与尚未处理的排队项分开呈现。

[HR15 队列接管](reviews/harness/input-resume.md) D1、I1 五份通过。正式 Harness 支持按可信前缀只读核查，再按完整队列接管。预览后追加会在写中断前被拒绝。64 项定向测试、两例和独立下游验证完成。普通入口未改，真实宿主的可信进度、主日志收录和逐次发送授权仍须接入。

[HR16 首次发布](reviews/harness/initial-publication.md) D1 被拒，D2 经同版独立消费补证、I1 经实际故障与下游验证，各取得五份通过。缺失标记时不再补写已有日志或队列。空标记只允许完成有依据的初始化。86 项定向测试通过。仍须治理四个存量函数、验证额外权限组合并改进实际 CLI 恢复提示。下一步核对历史摘录与补充输入的消费边界。

[HR17 历史摘录](reviews/harness/answer-excerpts.md) D1 和 I1 各获五份通过。助手转向工具核实时，下一次请求不再携带已被取代的初稿。34 项定向测试和两套下游配置通过。更早问答可能补位，真实外发仍需重新核权与核算预算。下一步核对会话存储的失败语义和补充输入的提交与消费。

[HR18 会话读写](reviews/harness/storage-contract.md) 设计及实施各获五份通过。真实文件验证完整编码的字节边界、超限后重取批准、同步失败和目录占名。108 项定向测试通过。两处修改文件报告的最高 CRAP 为 9。补充输入实验复现接管后首次读取可能接受缺少撤回记录的旧队列，空会话还可能重建丢失的队列。HR19R 先修复这一缺口，再继续验证本地收录与真实消费。

[HR19R 队列连续性](reviews/harness/queue-continuity.md) 首轮设计因示例缺少写前复核未通过，修订设计和实施各获五份通过。接管后首次读写也核对已确认的原件，缺失时禁止另建。主工程 102 项定向测试、独立下游九项和两次示例通过。共同回退仍依赖独立可信进度。

[HR19 本地收录](reviews/harness/committed-input.md) 首次设计与首次实施均退回，修订设计和修订实施各获五份通过。受信宿主可按原请求将排队项收录到本轮，恢复后区分已收录与留待确认。收录不证明送达。修订后的任务不沿用原核验结论，自动问答摘录跳过该回合。主工程 105 项定向测试、独立下游 18 项、示例及四端合成历史显示试验通过。另验不同依赖配置下的活动报告。34 项复杂度与覆盖率计量仍需按包复查。

[HR20 主历史进度](reviews/harness/history-progress.md) 首轮设计漏验整份进度缺失，修订设计与实施各获五份通过。受信宿主可核对祖先和已确认条目，只推进至有依据的位置。12 项定向测试、示例、独立下游及两种近 32 MiB 历史验证通过，四个关键变异均被检出。七份 Rust 文件最高 CRAP 为 9.1。

[HR21 本地回复](reviews/harness/model-outcome.md) 首轮误将流式预览列在提交之后。补验完整预览后取消、提交后发布失败和三处进程退出，修订设计与正式实现各获五份通过。受信宿主可按原采样核对本地回复。主工程 80 项定向测试、独立下游 13 项、示例和五项关键变异验证通过。最高 CRAP 9.0。取号失败的写接管见 HR22。

[HR22 写接管](reviews/harness/write-identity.md) 旧版在取号失败时触发 panic，内部中断重号还会误报成功。D1 示例丢失独立进度，退回修正。D2、I1 各五份通过。终版通过 58 项定向测试、独立示例、四种错误处置和原故障程序复验。六项选定变异均被检出。13 个 Rust 文件的最高 CRAP 为 9.5。实测在隔离副本中注入失败，真实机器故障、断电与长期证据保管另验。

[HR23 工作与准备](reviews/harness/work-handoff.md) D1、I1 各五份通过。串行工作可按原准备链与采样反查，重开后核对意图、可见性和独立确认。19 项定向测试、独立下游 5 项、示例、128 来源的小输入实验通过。最高 CRAP 为 9。6 项工具变异及 3 项手工变异均被检出。真实保管、传输和服务准入尚未签收。

[AP09 终态转交](reviews/apphost/terminal-forwarding.md) D1 提示歧义未通过，D2、I1 各五份通过。普通和受管入口搭配两种记录器均保留原通知，实测关停示例成功与超时。与准备门的整体装配另验。

[HR25 重开查证](reviews/harness/invocation-recovery.md) D1、D2 未通过，D3 五份设计通过。已完成八组旧日志进程对照和隔离原型的 12 项定向验证。原型只在进程内模拟保存。下一步实现正式日志、异常交还与跨进程读回，按 I-A 至 I-D 逐项验证。

[HR24 原采样终态](reviews/harness/sampling-report.md) D1 被撤权夹具漏转发阻断，D2 和 I1 各五份通过。47 条定向测试、隔离消费者和六种 HTTP 回环核明进程内通知。准备与逻辑终态的持久关联、重启接管及受管装配仍待验。

[AI42 逐次传输](reviews/ai/transport.md) D1、I1 各五份通过。SDK 保留逐次传输观察，权限示例在关闭新借用后仍向原对象转交终态。主工程 105 条定向测试执行、独立下游 14 条和示例通过。七个变异均被检出。SDK、受管入口和原采样接收已分别验证，持久化和端到端装配待验。

R2/HR23-study 实测第二次准备有意图却未追加和已追加却未确认两种情况，均未进入第二次发送回调。R2/HR21-study 实测取消或直接退出后重开的四个新宿主均显示就绪，原操作号没有再次发送。另一次试验中，换操作号可再次调用离线适配器。R2/HR22-study 另验交权和撤权后新实例，重新授权仍不足以判断是否继续原工作。需区分继续原请求和独立新工作。真实宿主的可信进度持久化、发送与收录核销、跨端接管和正式工作流仍未验收。

[HA02 会话配对](reviews/harness/pairing-policy.md)、[AP01 装配准入](reviews/apphost/option-admission.md)及 [HA05 执行恢复](reviews/harness/execution-recovery.md) 已核对变更前的五份设计回执。HA02-I1 与 AP01-I1 已合入，普通及受管入口在发布前复验工具配对。HA05-I1 与 AP07-I3 汇合，仅覆盖同一进程内原执行者凭据。托管记录及跨进程恢复仍待核对。

[AI41 解码器质量](reviews/ai/decoder-quality.md)的设计与本机等价整理实施已通过。按协议拆分解码，纠正 Responses 的用量说明，保留进度和终态对照测试。真实服务与上层集成仍需独立验收。

当前[待补评设计](reviews/README.md#等待补审的设计)均保留原件与独立回执。2026 年 12 月 26 日，HOST09-D4 两次经 MCP 发送项目材料被自动审批拒绝，相关原件未沿其他渠道外送。恢复后，[单文件写入证明](reviews/hosting/write-proof.md) D5 已收齐五份设计结论。[写后归属](reviews/production/repair-binding.md) D2 有 Kimi 的限定通过，DeepSeek 送审被自动审批拒绝。未送达或调用失败的批次仍未通过。

[AI30 账号与传输](reviews/ai/wire-matrix.md)设计及实施均取得五份限定通过。当前清单 44 条路由，核对 88 次普通请求、34 次结构化请求和 10 条结构化拒绝路径。[AI32 回环期限](reviews/ai/loopback.md)已在该版基础上完成设计与实施评审。两项均不涵盖真实授权、线上模型或产品请求期限。

[AI33 内置模型清单](reviews/ai/provider-readiness.md)两轮通过。用 `sh scripts/check-ai.sh --readiness` 离线检查 44 条绑定，25 种组合只在 HTTP 准备时拒绝。未访问真实服务。

[AI35 响应恢复](reviews/ai/response-matrix.md)已完成两轮限定评审与独立下游验证。三协议均核对新旧提案参数，真实传输另验。[AI36 Messages 交错](reviews/ai/message-frames.md)D2 和联合实施 I2 均获五份限定通过。

[AI31 事件解码](reviews/ai/event-decoding.md) D3、[AI37 分片确认](reviews/ai/response-events.md) D2 和 [AI38 控制事件](reviews/ai/control-frames.md) D1 补齐五方限定设计评审。与 AI36 联合实施。I1 因 AI37 的错层字段测试会提前失败而未通过。I2 经单字段变异、内外部复验、五份同版确认和 261 项汇合检查后通过本机协议范围。保留旧复杂度和真实网关验证。

[AI34 撤回回调许可](reviews/ai/attempt-guard.md)已完成正式 SDK 离线消费与两轮评审。关闭后拒绝新回调，另行取消在途调用并核对退出。外部发送结果仍需对账。

[AI40 目录与账号切换](reviews/ai/session-switch.md)已完成可信串行宿主的离线示例、契约测试及两轮评审。换回原声明不能复用原队列批准。真实授权与在途传输另验。

[AG06 串行批次](reviews/agent/tool-batch.md)已完成离线 SDK 消费的两轮评审。三项库存中第二项失联时保留首项、核对第二项、停止交付第三项。实机执行与跨进程恢复待验。

[AG07 准备时停止](reviews/agent/prepare-cancellation.md)已完成两轮评审和独立 SDK 复验。外部等待未退出时不能据取消信号宣告回收。真实资源期限及回收责任仍在宿主。

[AG08 连续输入](reviews/agent/continuous-delivery.md)与 [AG09 邮箱](reviews/agent/mailbox.md)均已完成两轮五份限定评审。独立消费者核对晚到、冲突、续接和单侧撤回，动态授权、多命令与持久恢复仍待验。

[AG11 采样准入](reviews/agent/sample-admission.md) D1 与 I2 五方通过独立 Agent SDK。已消除首次轮询前的调度间隔，受管宿主、重试和原写权仍待联调。

[AG10 撤回后核实](reviews/agent/late-outcome.md) 已完成两轮评审。独立消费验证提前拒绝、撤回、迟到核实和再次驱动顺序，真实设备与持久恢复另验。

[HA04 子任务撤权](reviews/harness/child-scope.md) D1 因审批版本未绑定策略被否决。D2 在当前会话上补验父子上限、正向决定后取消和重开核实，五份同步设计结论通过。正式实施及跨进程治理未通过。

[HA06 注册簿](reviews/harness/agent-registry.md) D1 和 I1 均通过。本机小树按注册身份释放，同名重用不会复活旧引用。由控制器托管子任务，处理关闭期间的投递和派生、任务退出及清理失败保留占位。

[HA07 子树托管](reviews/harness/child-control.md) D2 和 I1 通过。已验证按深度关闭、清理失败保留额度、线程退出及交接重试。实际调度者仍须验证首投未知、撤权、重试退避与持续托管。

[HA01 交付前写权核验](reviews/harness/authority-start.md)两轮限定通过。主工程快照定向 170 项，独立消费 20 项。失权后恢复权限也不能继续使用原写者。H-03 其余项、H-04 和原执行者证明仍开放。

[HC03 只读复核窗口](reviews/harness/review-window.md)已合入。改名与异常后缀保留原记录，确认前重新核对原历史。

[AP05 单项交付查询](reviews/apphost/result-status.md)已合入。材料换版时不再沿用旧确认，限受信本机的同一查询截点。

[AP06 交互退出](reviews/apphost/interaction-end.md)、[AP07 本地资格](reviews/apphost/local-binding.md)和 [AP08 受管采样](reviews/apphost/guarded-turn.md)已在联合实施 I3 分别通过。原执行者关闭后核实结果、失权与回执丢失均有直接证据。AP07-X1 在 AI41 上通过三协议本机回环拒绝及流未结束两种情形。普通启动器仍待接入真实受管租约。[TUI01](reviews/apphost/terminal-shortcuts.md) 已修正 48 列末行退出提示与 Esc 说明，缩放裁切、浏览器与读屏保留。

[HOST09 私有状态](reviews/hosting/private-state.md)已合入受信本机 SDK。绑定、关联撤权与回收完成两轮限定评审，主库定向汇合 37 项。真实清单、会话写权、四端退出与收尾仍在接入。

[HOST10 命令启动](reviews/hosting/command-start.md)的 I2 未通过。I3 在隔离工程修复持续观察故障阻塞清理、启动器异常退出误判和放行前许可过期。下一步按当前文件工作区和受管绑定重审设计。部署证明、三类异常示例及合版复审尚缺。

[HOST13 文件工作区](reviews/hosting/file-access.md)已完成两轮评审。通过公开接口独立读取和编辑，无需预设命令。

[HOST14 协作保存](reviews/hosting/save-lifetime.md)仅通过受信协作目录的设计。未解决无锁外部编辑保护。

[CP08 逐项复核](reviews/production/worktree-review.md)已完成受控示例与测试的两轮评审。合成仓库中保留暂存、未暂存和未跟踪内容，能区分写入成功与写后核验中断。普通仓库与真实授权仍开放。

**交付阻断 F08。** 在 1ea8fcbee 隔离工程的公开 Coding 和 Session 路径，外部只改变目标、对照文件或检查脚本，均可能让未修好的批准版本显示 Verified，重开后仍然如此。[复现与复验条件](reviews/coverage.md#f08-修复结果的归属)。当前不得据此签收。

[构建隔离盘点](reviews/system/build-isolation.md#历史证据重开与复验)的 QA02-D1 工程设计与合成探针已经补齐五份通过。七项历史疑点已分别在新目录定向核对。HM05-D6 曾因背景与实跑源码不同被否决，D7 补入原件。七项同版补证均通过。HR06-D2、HM05-D7、HR01-D4、AI28-D4、AI29-D2 限设计，HW06-I3 限创建掩码，PL05-R1-I2 限长路径。没有追认历史二进制或整包交付。QA03 已隔离三个 SDK 入口的中间产物，三协议下游本机回环通过。

[静态复查](reviews/system/static-quality.md)覆盖 31cac9ac4 的 155 个 Rust 源文件。三方未放行。首批优先消除草稿前缀失真、输入截断和误提交，另核对六包审计的目录隔离、写入归因、输入身份与目录加载反例。

按[并行分工](reviews/parallel.md)从底层推进。[Foundation/F01](reviews/foundation/json.md) 有界 JSON 两轮通过。主工程 16 项，独立工程两种配置各 16 项，另验下游特性合并 14 项。[Method/M01](reviews/method/definition.md) 两轮通过，独立和主工程各 18 项及两个示例。[Hosting/HOST01](reviews/hosting/lifetime.md) 两轮通过，主工程定向 48 项，独立 40 项，另补两项真实进程试验。在 224662b23 汇合后，工作区格式、检查、严格 Clippy 和 494 项测试通过。[会话只读核对](reviews/harness/inspection.md)两轮通过，主工程 29 项，独立 28 项，另验无 procfs 查询。[PL01-R2a 本地插件发现和预检](reviews/plugins/manifest.md)两轮通过，主工程 21 项、独立 23 项，七组分层检查通过。[写者提交保护](reviews/harness/writer.md)两轮通过，独立和主仓各覆盖 40 项会话检查。[HW01 工作受理与跨会话引用](reviews/harnesswork/ledger.md)两轮通过，各 16 项工作层测试和两个示例，当前限进程内。在 20d90ce05 汇合后，格式、工作区全目标检查、严格 Clippy 和 552 项测试通过（无忽略项）。[AG04](reviews/agent/package.md) 两轮通过，双模式各 56 项和五个示例入口。长任务结清、并发差异和持久宿主仍须分别验证。各自进度以[逐包记录](reviews/README.md)为准，真实消费者尚待汇合。

[AG05 等待与结清](reviews/agent/wait.md) 两轮通过。主仓与独立 SDK 各 81 项及六个示例入口通过，主仓另验 74 项联测。等待套件重复 15 次，19 个注入故障均检出。仍需接真实执行服务。

[HW02](reviews/harnesswork/attempts.md) 两轮及示例复核通过。受信宿主能区分履约失败、独立检查拒绝和无法取证，按原报告回查受检版本。工作终局、真实执行和重启恢复仍待验。

本批 Agent、会话、工作记录及只读插件宿主共同运行格式、全目标检查、严格 Clippy 和工作区 693 项测试，失败 0，忽略 0。BATCH-AG05-H06-HW02-PL02H 下 260 份源码与运行输入的前后清单摘要均为 `1044e9331278b3128980182793c84cbeebb7c3b5a88d33e97bfc4a2e10668e9b`，results.txt 摘要为 `c24228b087a0310f09fbe338f4636ca17653c11e4fda010f85a13e42f4f789ae`。同一提交 43a05bd1c 的归档经清单核对，七组分层检查通过，layers.log 摘要为 `fc9e91fc1738663cf88e5b4a0f4c603532042d967f2dd6a5bf26a7d38f83d5a6`。本批未执行真实模型或四端验收。

[H08 只新建](reviews/harness/creation.md) 两轮通过，定向 92 项、独立 89 项，另验 20 轮同名及异名跨进程竞争。排他创建保护原会话。永久分配、草稿提交与端侧入口仍待验。

[HOST02 工作区身份与并发写入](reviews/hosting/identity.md) 两轮通过。主仓 67 项、独立 59 项，另验跨进程竞争、目录搬迁、同步失败和资源限制。锁只适用于协作写者，P06 仍须验证普通编辑器修改与差异归属。

[HW03 单工作派发和终局](reviews/harnesswork/lifecycle.md) 两轮通过。主仓 79 项、独立 80 项及各 7 个示例，另验 4 项故障注入。单工作暂停、取消和结案均有依据。实际执行者、跨进程恢复和目标级控制仍待联调。

[H09 分支](reviews/harness/branches.md) 两轮通过，基于 0ab05fbf6 的主工程归档 111 项、独立工程 98 项。祖先记录保留身份，审批、执行与履约不继承。两边各另跑一次同名测试子进程。与输入队列的正式联调、模型取用及跨端导航待验。

[HIN01 连续输入](reviews/harness/queue.md) 两轮通过。修复新增队列使整个来源无法继续扫描的问题。主仓 75 项、独立定向 89 项，另验满载、撤回、两种竞争顺序和父子队列隔离。首次并行回归有两处立即重开 Busy，复跑通过，[H02b](reviews/harness/release.md) 后续修复了可重复构造的被动副本问题，原两次失效的具体诱因未捕获。受理尚未联通 Agent 的消费位置。

[H02b 写权释放](reviews/harness/release.md) 两轮通过。固定 4e3d4785c 加本次会话改动，在 BATCH-R2-SESSIONS 中核对 293 份输入前后不变，清单 SHA-256 为 `735b9b175a13cecde561da5e6310e353114716e38480d65b07c84026578c5679`。格式、全目标检查、严格 Clippy、工作区测试通过。795 项报告中含一次子进程重复，去重后 794，失败和忽略均为 0，results.txt SHA-256 为 `0b417cd9075857e4b90ed9c148299553a604d135f02c7998ac3b881174a2cf40`。此批不含并行研发的清理、Git 和多批目标。

[GO02 多批目标](reviews/goal/series.md) 两轮通过。主仓定向 88 项、独立 89 项，两处各 5 个示例。进程内可按原工作核对失联的启动、暂停后续分配、补证后登记。反复保留 128 步大候选峰值约 283 MiB，产品仍须限额。跨进程重建与真实执行另验。

7dede6830 的归档核对 BATCH-R2-SESSIONS 输入清单一致，七组分层检查通过，layers.log SHA-256 为 `0e0404494f0272e22033e2bff5cacc5442fe82331c129d8b732aa022870cf816`。

[H10 单会话清理](reviews/harness/retirement.md) 两轮通过。按原选择和完整输入检查点核对空闲版本，丢失确认后可查询并继续收尾。主仓 80 项、独立 94 项和示例通过，另验首次并发、旧选择、满额与故障恢复。不含用户授权、跨端撤权、工作引用阻断或物理擦除。

[HC01 上下文预算和整组装配](reviews/harness/packing.md) 两轮通过。独立、主仓各 9 项及示例，覆盖 41472 种装配、偏斜大组、四项变异。另补两项边界。下一步验证缩减、换模后同名观测失效、消息协议与最终请求。

[HOST03 局部 Git 核对](reviews/hosting/git.md) 两轮通过。独立 92 项与 4 个示例，主仓定向 52 项与示例。另验硬链接、缓存及回执不匹配。仅支持另行授权、符合限制的 SHA-1 松散对象和 v2 索引，不能据此宣告普通项目整体无差异。仍需验证仓库发现、打包对象、真实编辑保护和撤销。

642a519bf 汇合 GO02、H10、HC01 与 HOST03 后通过格式、全目标检查、严格 Clippy 及工作区测试。866 条测试结果中，fork_with_fresh_reader 的子进程重复报告一次。去重为 865 项，失败和忽略均为 0。BATCH-R2-642a519bf 的 314 份输入清单前后摘要均为 `fc7175bd224e4a15a27c60e58366601597a24ca2347d675b2254928fe4571dc6`，results.txt 摘要为 `40f86f9773ee9ed8d79a58d45f4600276f326c976e53e754271bc3d4adc0f928`。按相同清单核对提交归档后七组分层检查通过，layers.log 摘要为 `cd1b5429ddfab61f8cbb8ff527cd761787cbae4df52a0c9e40e0cbd23ab32cc9`。这些检查不覆盖真实模型、四端接管或安装维护。

[HC02 单批上下文缩减](reviews/harness/reduction.md) 两轮通过。主仓与独立工程各 24 项和两个示例，另补恰达目标时保留旧摘要。验证仅预览、保留组、缩减失败与超额、丢弃和取消的优先级。产品仍需接入实际消息、摘要评价、模型计量、持久化和权限复核。

[HW04 单工作只读重建](reviews/harnesswork/rebuild.md) 两轮通过。主仓 109 项、独立 110 项及各三个示例通过，另测 16903 条记录跨进程重建和四项边界。须另持可信确认信息，帧不能赋权。原库身份文件缺失时示例提前退出，补验读者可先展示历史再报告证据缺失。持久写入和恢复执行仍待验。

[HOST04 工作区发现](reviews/hosting/discovery.md) 两轮通过。主仓与独立工程各 49 项及示例通过，另验读取失败和目录枚举中取消。可在明确获准的目录和后缀中按路径或字面量查找并复核命中，范围包括忽略文件，不能据此授予写入或外发。Coding 入口待联调。

在 52f5bda07 上汇合 HC02、HW04、HOST04。格式、工作区全目标编译、严格 Clippy 和 920 项测试通过，无失败、无忽略。汇总含子进程重复执行的 fork_with_fresh_reader 共 921 次。七组分层检查通过，初次沙箱内 workspace 返回 Isolation，改用沙箱外同版归档复验。治理层故意注入反向依赖的编译失败是脚本的反例。R2/BATCH-R2-52f5bda07 中 337 份输入前后清单和干净归档核对相同，清单 SHA-256 为 `279d38fce8d8d79cb2be6ac61ae35702faad35ab85fb8122ebc2ba513bd4431d`，results.txt 为 `d8636c081c0333bc3bb523bb3953dfc188f9e873758463d805b5da7236d82205`，layers.log 为 `408a6e81e83196105cde7ce2aa7d5b3cbeb3309d69a8e274dd54b0aa191b7e14`。未验真实模型及四端。

[AI27 发送前输入核对](reviews/ai/27-input.md) 两轮通过。主仓定向 66 项，独立 SDK 329 项及 28 个示例通过，另验丢弃流及并发决定。只在受信记录回调里关联修整后的逻辑请求与当次正文。逐采样会话绑定、持久提交和真实模型任务待验。

[PL03 受信同步实例](reviews/plugins/instances.md) 两轮通过。主仓 71 项、独立 56 项，分别跑通七个与六个示例。补验同一实例多个操作的路由、逐次授权和撤权。支持直接依赖、整组换代和逆序释放，受信工厂须能同步完整清理。未开放不受信代码执行，异步资源、产品和跨端授权待验。

[HM01 采样绑定](reviews/harness/sampling.md) 首轮发现记录确认时取消仍可能发送，修复新旧入口后设计复审与实现评审通过。主仓 101 项，独立工程 12 项及示例通过。逐次绑定主请求与工具后续，供应方重试不重绑。24 MiB 历史的发布构建实测取消后收尾约半秒，仍需隔离同步工作，完整持久化与授权接入待验。

[HW05 单工作保管](reviews/harnesswork/custody.md) 两轮通过。主仓定向 130 项，独立工程 32 项及三个示例通过。验证 16903 条同步保管、进程强退、确认不明隔离及子进程句柄。依赖两个受保护的 Linux 本地目录、原关联和可信下界。重启只读，不证明硬件掉电安全或可写接管。

在 464baab16 上汇合 AI27、PL03、HM01 和 HW05。干净归档的格式、工作区全目标检查、严格 Clippy 和 979 项测试通过，零失败、零忽略。含子进程重复执行 fork_with_fresh_reader 共 980 次。七组分层检查及禁止治理层反向引用的反例符合预期。R2/BATCH-R2-464baab16 的 360 项前后输入清单一致，另一份归档也通过清单核验。清单 SHA-256 为 `85f4446a9013a0f1fb80a17425d807b8f128ac30c1437770107a469a24dc5c9e`，results.txt 为 `bbb7927d5d233290263b435cc137b77f77d0ceda9913a18af849e2aea801fce6`，layers.log 为 `3b45cf6aefd14b18dacc4efa791abfe0fc855f4798015fe95d1a1c8d5638c6ce`。不含后续未提交工作，未验真实模型及四端。

[HOST05 精准编辑](reviews/hosting/edit.md) 两轮通过。独立工程 69 项，主仓定向 92 项，另验两处独立差异和末次取消。两处注入读故障均拒绝交付，W01 仍须区分读取 I/O 和拒绝访问。仅限已授权的既有单文件，新增、跨会话撤销和真实审批仍待验。

[HM02 模型输入](reviews/harness/model-input.md) 设计补齐示例输入后复审通过，实现轮通过。独立工程 17 项，主仓 38 项，另补一字节边界及数字表示。两路近满的同步捕获约需 217 毫秒，须控制并发和调度。仅有私有投影，增量保管、持久确认、终局与重启待验。

[PL04 提示与 Skill](reviews/plugins/resources.md) 两轮通过。主仓 88 项及八个示例、独立工程 73 项及七个示例，另验 2048 项路由与撤销。按代次和来源区分预览、准备用途。限显式选择的无参数文本包，原生目录发现、产品实际外发与跨端接管待验。

[HM03 增量归档](reviews/harness/input-archive.md) 两轮通过。独立工程 14 项、主仓 31 项，另验证失序与坏引用。17 批共用 1493336 字节图片，编码共 1513475 字节。累计展开近 2 GiB 时冷核对约 6 秒。存储和会话许可仍须另验。

[HOST06 单文件新建](reviews/hosting/create.md) 两轮通过。主仓 116 项、独立工程 93 项，测试夹具隔离修订后定向复跑 24 项并复审通过。已有父目录内排他发布，保护 Git 暂存和已删除路径。末次检查后父目录被移动时须核实。权限接入、忽略与撤销另验。

在 3555b3df0 联合回归时，新建竞争曾提前观察到 Absent。[修订观察时机](reviews/hosting/create.md)后，固定副本与 1838d0260 的 393 项代码、数据和构建输入核对一致。BATCH-R2-3555b3df0-I3 的前后清单 SHA-256 均为 `0fa7bc73d460fcf88263082d9b4a113765a2e1196f96f8fce30b9078607466b9`。格式、全目标检查、严格 Clippy 和工作区测试通过。1072 次成功含一次 fork_with_fresh_reader 子进程重复，1071 个不同测试名，无忽略。results.txt 摘要 `318ecba83e242bfd123850186893eca65ba31c132a637c9a9baecb223e932e29`。七组独立分层验证及反向引用拒绝通过，layers.log 摘要 `0f15ea1b79d1080c033839a78258e2f7d190d8b8721fbfa31954f520c78064cc`。本次未包括后续 HOST07 等工作。

[HOST07 正文采样故障](reviews/hosting/read-fault.md) 两轮通过。主仓 143 项、独立 124 项，另验故障注入、跨包真实会话和合版 25 项。Coding、插件仍有部分提示合并，须在 P06.1 处理。

[PL05 指定根的原生 Skill](reviews/plugins/skills.md) 修复包间冲突位置及超额枚举名漏检，设计和实现均经复评通过。主仓定向 126 项、9 例，独立 111 项、8 例。默认根、产品授权与实际取用待验。

[HM04 本机准备记录](reviews/harness/input-journal.md) 两轮经修订复评通过。主仓定向 66 项、4 例，另验同步故障、短写、进程退出和实盘 4096 批。不能将当前可见的历史作为原回执或发送证明。

[PL05-R1 逐根核准 Skill 来源](reviews/plugins/skill-roots.md)在受信 Linux SDK 内通过。独立消费验证两种配置和撤权失效，真实宿主授权与多端使用仍待验。

[AI28 目录声明](reviews/ai/catalog-shape.md)两轮通过。拒绝多个位置数组变体，保留旧快照和在途请求。真实授权与跨端模型迁移仍开放。

[AI29 工具回填预检](reviews/ai/roundtrip.md)两轮通过。调用方可以在保留原件时做严格预检。真实工具计数、超限后持久恢复和不重复执行仍由 H-05 验证。

[HW06 单工作重启续写](reviews/harnesswork/resume.md)的受信 Linux 范围已通过。失联任务仍须核实，工作保存与执行权分开。未验多工作恢复与实际跨端接管。

[HR01 会话工具批身份](reviews/harness/resolve-identity.md)限定 H-01a。工具号冲突整批拒绝。启动前失权仍可触发调用，H-03 继续阻断，不能据此批准生产执行。

[HM05 发送前的持久确认](reviews/harness/preparation-gate.md) 限定两轮通过。修正原会话保管验证，主仓与独立 SDK 各 26 项和示例，独立 SDK 另验示例超时。未验生产授权、真实远端及终局关联。HA02 已核对直接调用的配对准入，仍须与持久记录门联调。

[H07 脱敏活动记录](reviews/harness/export.md) 两轮通过，主仓 34 项、隔离 16 项，另验四类执行方确认的 HTML 文案和引用。仅生成指定版本的静态网页或 JSONL，分享授权、保存、传输和分支操作待验。

[H03-R2](reviews/harness/settlement.md) 两轮通过。主仓定向 66 项、独立 51 项并补验 2 项。当前仅支持原执行方存活时的会话重开，控制者备注不再解除未知结果。

查找旧历史时可用 [H04](reviews/harness/discovery.md) 在受信目录中找回绑定并核对原文。两轮通过，修正枚举权限错误后主仓 59 项、隔离 62 项通过，另验非特权只读目录和无 procfs 预览。选择本身不授权接管。

[H05 会话标题](reviews/harness/naming.md) 两轮通过。主仓 91 项、独立 68 项及额外 3 项边界补验通过。AppHost 可从历史重建标题，写入口与四端操作待验。

[H06 从现有会话接管](reviews/harness/resume.md) 两轮通过。主仓定向 101 项、隔离 78 项，另补三项边界与 15 次竞争验证。预览不会抢占写者，文件丢失不重建，预览后的变更必须重新核对。跨端恢复依赖实际控制者和权限联调。

[PL02](reviews/plugins/assembly.md) 两轮通过。主仓 37 项，独立工程 39 项，另复验原件丢失后继续使用旧路由和整组卸载。当前范围为静态声明。

[PL02-H.1](reviews/plugins/host.md) 两轮通过。嵌入式 Coding 可核准只读别名、接管并卸载。独立工程 220 次测试执行，主仓补验 51 项及示例通过。启动器、真实跨端授权与可执行实例尚待接入。

按[覆盖清单](reviews/coverage.md)推进。[SYS](reviews/system/r2.md)已通过七组分层与[续接协议](design/03-continuation.md)两轮评审。十一项公共约束测试与独立示例通过。真实会话、工作记录、在途接管与制品仍须在后续包验证。[P01.1 身份和离线查询](reviews/ai/r2-identity.md)、[AI04 显式分层目录](reviews/ai/04-layers.md)各自通过两轮三方评审。[AI05 区域与通道](reviews/ai/05-endpoint.md)和[AI06 历史推理](reviews/ai/06-history.md)均已完成两轮三方评审。P01.1d 的[内置认证优先级](reviews/ai/07-auth.md)两轮通过。[AI08 生效默认值和上游名称](reviews/ai/08-defaults.md)两轮通过。[AI09 声明校验](reviews/ai/09-validation.md)两轮通过。历史对象在 AI26 联合核对，协议和凭证的回环证据见下。跨账号和工作区的授权切换及历史隔离待 P03、P07 与 P08 联调。

P01.2a 的 [AI10 正文与媒体预检](reviews/ai/10-preflight.md)已通过两轮三方评审。主工程及独立 AI 工程同一批 138 项测试通过，各运行 11 个示例入口。另复验 Agent 与治理 19 项及两个调用示例。[AI11 回复来源与历史摘录](reviews/ai/11-excerpts.md)两轮通过，工作区 223 项通过，独立 AI 工程 145 项、12 个示例入口通过，不再出现 restored_text 警告。[AI12 工具预检、历史配对与预览](reviews/ai/12-tools.md)两轮通过，工作区 236 项，独立 AI 工程 158 项及 13 个示例入口通过。[AI13 原生推理控制](reviews/ai/13-reasoning.md)两轮通过，两套 AI 工程各通过 172 项及 14 个示例入口。[AI15 断线与重发](reviews/ai/15-retry.md)两轮通过，工作区 255 项，独立 AI 工程 177 项及 15 个示例入口通过。[AI14 调用期限](reviews/ai/14-deadlines.md)两轮通过，两套 AI 工程各通过 191 项和 16 个示例入口，包含 AI15 联测。[AI16 只读观察](reviews/ai/16-observation.md)两轮通过，两套 AI 工程各 200 项及 17 个示例入口通过。[AI17 输出媒体](reviews/ai/17-response-media.md)两轮通过，10 项针对性测试通过。[AI18 用量与费用](reviews/ai/18-usage.md)两轮通过，115 项针对性测试和示例通过。[AI19 响应 JSON](reviews/ai/19-response-json.md)两轮通过，两套 AI 工程各 236 项和 20 个示例入口，另验数字特性合并 15 项。[AI20 工具事件](reviews/ai/20-tool-events.md)两轮通过，156 项针对性测试通过。

P01.2d 的 [AI21 Responses 接收](reviews/ai/21-responses.md)两轮通过，157 项针对性测试通过。[AI22 Chat 和 Messages](reviews/ai/22-chat-messages.md)两轮通过。两个 AI 工程各 299 项及 23 个示例入口，工作区 377 项通过。[AI23 出站与认证](reviews/ai/23-outbound.md)两轮通过，117 项针对性测试，覆盖 130 次受控回环。[AI24 SSE 分帧](reviews/ai/24-sse.md)两轮通过，137 项测试通过。[AI25 账号辅助头与调用关联](reviews/ai/25-request-headers.md)两轮通过，127 项测试通过。[AI26 整包联合验证](reviews/ai/26-package.md)两轮通过。主工程与独立工程各 320 项 AI 测试、27 个示例入口，工作区 398 项回归通过。SDK 可独立使用。P01.3 的宿主授权及真实线路仍待联调。[AG01 取消与工具收尾](reviews/agent/r2-loop.md)两轮通过。主工程、独立工程各 23 项及两个示例，治理与会话联测 21 项通过。[AG02 连续输入](reviews/agent/inputs.md)两轮通过。主工程与隔离工程各 35 项和 3 个示例通过，另验 AppHost、治理和会话 29 项。[AG03 运行观察](reviews/agent/observation.md)两轮通过，主工程与隔离工程各 50 项、四个示例入口，另验两项异步边界。持久输入和历史恢复仍待验证。研发证据见[逐包台账](reviews/ai/README.md)及工作目录外的 R2/reviews.zip。评审归档将各次否决与后续通过并列保留。

[交付任务](acceptance/product.md)尚未按 R2 运行。旧版调试构建、评审和测试数字不结转。面板运行状态以实际会话为准。

## 恢复入口

先读[完整 Goal](GOAL.md)、[重审台账](reviews/README.md)、[AGENTS.md](../AGENTS.md) 和[产品交付目标](PRODUCT.md)。开发分支 rust/main，按授权本地提交，不推送。保留既有未跟踪的 .loushang/，不读取或提交。

已撤销把评审 MCP 嵌入产品的三次误改，恢复 bf6fb2004 的程序和原始验收记录。1.3 按用户要求取消对产品验收厂商的指定。已核对 lane/gui 0ab5bc1c26d9 与原生模型实测。59adba501 的[验收驱动](reviews/system/selection.md)与[整体终审](reviews/system/acceptance-1.3.md)已完成。产品重建自 c23d75ef1。四端共用本机调试构建 `target/v1-linux-x86_64/loushang`，远程 CI 和发布未执行。

## 开发次序和实际边界

最早的 5488563da 只用内存原型验证跨层协作。正式开发从 AI 目录与调用开始，在其上实现 Agent 循环，再补齐 AI 的 HTTP 协议，依次接入工作区、会话与治理、Coding、AppHost 和客户端。可用 `git log --reverse --oneline dd67b07ea..rust/main` 复核。以下是目前的程序边界，不能凭界面推断其他能力已经完成。

| 自底向上 | 已实现并有测试的接口 | 仍有限制 |
| --- | --- | --- |
| AI | Catalog、Model、complete、stream、complete_structured、Adapter，三种 HTTP 协议 | SDK 可显式组合用户和项目声明并按完整身份覆盖。宿主未自动发现项目文件，不能推定目录里所有线路都在线可用 |
| Agent | run 和 Host 负责预算、采样、工具提交、拒绝和取消 | 执行串行，由宿主恢复事实。未做多 Agent 编排 |
| Harness | Session、Product、Interaction、Registry、Work 提供会话、治理、扩展和履约投影 | 每个会话单写者。声明式插件可启停和调用已注册操作，不能加载外部代码。履约投影目前为修复方法设计 |
| Production | Coding 通过 repair.v1 执行读取、审批替换和隔离复测 | 只处理获选的已有文本、固定命令。方法由产品实现，不能任意加载第三方方法 |
| AppHost 与端 | App、Client 给四端同一套会话操作与恢复入口 | 本机单工作区，未提供远程多实例管理或完整 Python GUI 命令集 |

[逐层移除上层依赖的实测](acceptance/layers.md)覆盖六个独立调用示例。目前为一个 Cargo 包，模块边界由公开 API 和测试表达，尚未按独立 crate 隔离依赖。以下里程碑仅记录已交付的部分。当前以本页 R2 恢复位置为准。

## 里程碑

| 范围 | 程序提交 | 契约与验证 |
| --- | --- | --- |
| 交付基线与原型 | 591b54c08、5488563da | [Python 现状](baseline/system/README.md) · [架构评审](reviews/system/architecture.md) · [Coding 原型](../prototypes/coding/README.md) |
| AI | c02de7383、799219193、bfd8de606 | [Python 能力基准](baseline/ai/README.md) · [三节点设计](design/ai/README.md) · [12 个提供商、14 个端点、44 个绑定](acceptance/README.md#逐端点核对) |
| Agent | dbe4d0f25 | [唯一模型和工具循环](design/agent/01-loop.md) |
| Harness、工作区和本地插件 | c602b21e9、e82402e17、a744dc362 | [会话与治理](design/harness/README.md) · [隔离执行](design/hosting/01-workspace.md) · [声明式插件](design/production/01-capabilities.md) |
| Coding 与 AppHost | 0e158c202、a744dc362、bb4ecacd3 | [方法与履约](design/production/02-coding.md) · [应用操作](design/apphost/01-service.md) |
| 客户端 | 51813bdd1、377e82e27、6a8f8c8c1 | [CLI 与 TUI](acceptance/terminals.md) · [Web 与桌面 GUI](acceptance/surfaces.md) |

历史评审证据存在缺口，所有节点须重新评审、补齐和实操。以下数据来自 1.3 的局部验证。日常执行相关测试与示例，大模块做集成验证。当时以空构建目录执行 `sh scripts/check-workspace.sh`，138 项测试通过，14 个 Rust 示例逐一运行，详见[完整回归记录](acceptance/workspace.txt)。后续改进见[验收报告](acceptance/README.md#复验与观察)。

## AG04、H03-R2、PL02 和 GO01 汇合

[GO01](reviews/goal/planning.md) 两轮通过。主仓 17 项、独立 20 项，两边各两个示例，另补验两种重试。目标确认与首批受理均不证明任务已执行。四项汇合后格式、全目标检查、严格 Clippy 和工作区 601 项测试全部通过，忽略 0 项。AG04 的共享检查脚本重跑 AI 两种模式，各 320 项测试及 27 个示例入口，不含真实服务调用。另在 778bff359 快照通过七组分层验证，BATCH-778bff359/layers.log 的 SHA-256 为 `41c434b626668573032c810be1290e4d43474bf3cb9cbafbc32bc4f02e7e9d51`。

R2/BATCH-AG04-H03-GO01-PL02 在 20d90ce05 和以上四项源码上执行，238 份输入在回归前后逐项相等。后续控制台和实际产品验收继续按总清单推进。

```text
746fa9beeedb0bfc3e284dd85d841e435854184527593619b8a4321d6541004c  before.sha256
746fa9beeedb0bfc3e284dd85d841e435854184527593619b8a4321d6541004c  after.sha256
689b67a8d958a2319de0b3453b9e3158f12f94013da0cfe01ae000e202aed5fb  results.txt
0486c260eb073a23307a35104086e951f8e787e7359ab2025bb527369a7faa0e  files.sha256
a57db69dedaaead86b56162545177ca5ce3a638222820a65e5633e725f1c4cd6  main.log
3d4c1fa3ffdb4a9bc0720641a153e04826fe0b12a23a97336f0da1f9239a9b47  isolated.log
```
