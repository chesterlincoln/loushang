# R2 上游职责与用户任务核对

[系统基线](README.md) · [产品术语](product-terms.md) · [续接设计](../../design/03-continuation.md) · [逐项覆盖](../../reviews/coverage.md) · [验收任务](../../acceptance/product.md)

上游固定为 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture)。在干净的指定工作树用 `git ls-tree -d --name-only HEAD:src/loushang` 得到 17 个目录。下表上游路径相对 `docs/internals/architecture/`，默认参照各目录 README.md、`architecture-overview.md`、`subsystem.md` 和 `current-target-gap-ledger.md`。以专项的现行契约校正总览。目录数不代表独立运行时数量，总览列 16 项，另一个目录是插件作者接口。已退出的 resource、runtime、protocol、observability 不能重复计作责任包。

Rust 对照点为 `8cbda4bbac483e5a7b7a0100012e04e4340b0ee7`，源路径相对 `src/`。这是文档、公开协议与现有 Rust 源码的静态核对。不据 Python 测试、示例、目录名或旧版运行记录推断通过。S 编号标识本表的核查项，P 编号回指[产品清单](../../PRODUCT.md)。右列均待对应消费者实证，不能替代分包评审。

## 从数据到执行

| 项目与上游依据 | 现有 Rust 和使用缺口 | 可判定的联调结果 |
| --- | --- | --- |
| S01 `loushang.foundation` · subsystem §Foundation · P01、P03、P04、P07、P09 | 严格 JSON 和通用可观测性归基础层。ai/response_json.rs 已限深、限值数并拒绝重名，ai/invoke/monitor.rs 有观察端口。插件、日志存储、客户端各自解码，缺共同约束，易把同一输入解释成不同操作。 | F01 先独立验值、复制、重名、数字、资源上限和往返。消费者逐项复验原错误与限制。另核查跨层运行身份、问题关联、诊断脱敏，观察失败不能改写运行或履约。 |
| S02 `loushang.ai` · ai/domain-model.md · P01.1–3、P07.1、P08 | ai/catalog、invoke、http 已有多来源目录、冻结调用及三协议。launcher.rs 的 open 仍取内置模型，harness/runtime.rs 仅比对名称，不能证明切换时有权转发历史。 | 四端解释胜出来源、失效回退和实际端点。换同名配置或账号，拒绝时零外发，重授后只送获准历史。用真实模型另验 A 或 B。 |
| S03 `loushang.agent` · decisions/ARD-001 · P02.1、P03.1、P05.2 | agent/drive.rs 的 run 通过 Host 采样、展示流、提交及串行执行。缺可区分的补充与后续输入，以及跨角色的执行观察。 | 最小宿主与实际会话分别验证单次、连续、插入、排队及取消。断流、半批失败、超预算不能重做已提交的工具。任何角色只走一个循环。 |
| S04 `loushang.harness` · harness/current-owner-map.md · P03.1–2、P04 | harness/session.rs、storage.rs 维护单写日志、游标与恢复，governance.rs 负责审批，runtime.rs 拼历史。缺多会话管理、压缩与队列依据、子任务以及持续撤权控制。 | 工作区和会话按稳定身份列举、命名、分支、导出、清理。压缩后重开仍能查输入顺序、上下文预算和证据。批准后启动前撤权或换代不能执行。 |
| S05 `loushang.hosting` · decisions/ARD-002、accepted/ARD-022 · P03.2、P06.1、P07.2 | 上游持有本地进程、端点与子进程会话，Harness 负责授权、沙箱和执行记录。hosting/workspace.rs 还管文件授权列表、指纹与替换，isolation.rs 隔离固定命令。普通项目缺可干预的长任务路径。 | 任务 A/B 运行项目命令，切端仍能看进展、停止指定命令并核实进程树回收。无人等待仍有执行方收尾，子进程不得占用控制输入。超时、输出裁剪和退出分开报告。 |

## 从贡献到交付事实

| 项目与上游依据 | 现有 Rust 和使用缺口 | 可判定的联调结果 |
| --- | --- | --- |
| S06 `loushang.plugin` · harness/plugin/plugin-lifecycle-plc8-contract.md、plugin-support-matrix.md · P04.1–2、P05.1 | 作者接口产出声明，产品和各能力决定准入。harness/plugins.rs 的 Registry 已查摘要、依赖、冲突与启停，launcher.rs 只允许启用已发布的读操作别名。缺独立行为和多族真实消费。 | B 从本地发现、检查、装载方法和工具并使用。逐项验命令、提示、资源、Skill、角色和方法。C 触发冲突、更新失败、重载、禁用和移除，旧句柄失效且资源释放。第二种非 Coding 装配复用同一治理。 |
| S07 `loushang.method` · method、goal-method-work/minimum-loop-architecture.md · P04.2、P05.1 | 上游定义可复用的方法、计划和预期产物。production/coding.rs 仅有 repair.v1 修复规则，用户不能自定阶段和检查角色。 | B 选择并修改方法、角色、约束、门槛和预期产物，能审阅和调整候选计划。执行绑定具体修订，修改模板不重写过去。 |
| S08 `loushang.harnesswork` · harnesswork/goal、decisions/accepted/ARD-019、020 · P05.2、P06.2 | 持久承诺、事件、实际产物引用与终局由工作层拥有。harness/work.rs 的四态 Work 由 Coding 的 project 按会话重算，新 Begin 重置，无法按工作重建多批履约。 | B 以失败依据重规划，暂停、重启、切端后核对同一工作及各次尝试，另验取消。检查者、方法、来源和产物版本一致才可交付。C 缺回执保持待核实。 |
| S09 `loushang.work` · work、harnesswork/migration-ledger.md · P05.2、P07、P09 | 上游迁移期转发并保留计划、命令及会话集成。Rust 无此兼容入口，apphost/service.rs 从产品取工作视图，不能据此建立另一份权威日志。 | 从 CLI、服务查询和重开路径对照同一工作身份、事件序列与终局。只读重放无副作用，不能凭展示结果补写事实。无 Python 历史迁移承诺。 |
| S10 `loushang.ontology` · ontology/README.md、该目录 ARD-003–012 · SYS、P05.2、P06.2 | 可选的版本化语义事实与可重建投影。当前 Rust 无独立本体实现，Coding 用工作区指纹判断修复是否过期，尚不足以追溯跨目标引用。 | C 核对两个隔离目标的来源、对象、版本和读取范围。来源变更、不可读或覆盖不全时显示过期或未知。派生结论不能倒写源事实。 |
| S11 `loushang.coding` · coding、harness/workspace-tool-pack-boundary.md · P06.1–2 | 产品提供领域角色、工具选择、仓库策略和验收。launcher.rs 强制预列文件和命令，production/coding.rs 支持读、替换、验证。用户难以自行定位问题或新增功能。 | A 从需求检索、定位、复现、拒绝再审批、改动、诊断、复测、看 Git 差异。冲突时保留外部内容，撤销只去掉本次变更。B 新建文件与测试，独立副本应用补丁验证新旧行为。 |

## 从宿主到各端

| 项目与上游依据 | 现有 Rust 和使用缺口 | 可判定的联调结果 |
| --- | --- | --- |
| S12 `loushang.channel` · channel · P05.2、P07.1、P08 | 选定的工作操作、工作事件、运行视图有窄 JSONL 关联契约。Rust 的 apphost/mod.rs 提供 View，surface.rs 返回操作反馈，缺跨边界工作事件关联。 | 区分受理、后续通知和终局。丢失受理回执时按原操作核查，重复或乱序通知不能触发执行。产品命令和服务调用不强制经统一总线。 |
| S13 `loushang.apphost` · decisions/ARD-003、apphost · P07.1–2 | 上游按准入目录路由并管理每会话唯一活绑定。Rust launcher.rs 固定组装 Coding，apphost/service.rs 的 App 持有一次装配。缺产品、工作区和会话的选择及释放顺序验证。 | 内嵌和托管选同一产品及有效配置。重开依据原身份，错产品拒绝，装配失败逆序释放，关闭后旧控制失效。 |
| S14 `loushang.appserver` · appserver/app-protocol-v1.schema.json · P07.1、P08 | 对外契约、严格编解码及连接适配。Rust surface.rs 的五类私有请求经 surface/http.rs 进入进程内 Client，缺完整的发现、订阅、版本和失败语义。 | 托管与内嵌返回一致的可用操作、状态和控制结果。非法帧无副作用，区分权限、修订冲突、过期连接和需要重取快照。 |
| S15 `loushang.appservice` · appservice、apphost/durable-hosted-application-continuity-g13.md · P07.1–2、P08 | 负责托管会话、集合成员修订、连接附着、快照游标及有界通知。Rust apphost/mod.rs 的 observer、take_control、view 已区分读写和游标。缺多端在途交接与掉线恢复实证。 | B 更换写者后，观察者和旧写者均不可审批。慢读者重取快照不漏结果，断连重附可核查已提交输入。恢复成员关系不恢复执行权。 |
| S16 `loushang.tui` · tui/native-terminal-core、decisions/accepted/ARD-009 · P08.2 | 终端输入、布局、绘制和回放机制。terminal.rs 的 Screen、wrap、clip 与会话操作同处一处，加载期输入交接和长内容仍待验。 | 真终端验证缩放、宽字符、滚动、取消、焦点及退出恢复。加载时保留草稿，交接前按键不能误提交或误审批。 |
| S17 `loushang.harnesstui` · harnesstui、hosted-session-commands.md · P07、P08.1–2 | 负责将会话快照、事件、队列及审批投影成终端交互。clients/mod.rs、terminal.rs 仅解析有限动作并呈现修复视图。 | CLI 从帮助发现入口完成 A，核实退出状态与续接。TUI 用键盘完成 B 并切回原端检查。内嵌与托管对照命令可用性、补充输入、历史与撤权结果。 |

## 嵌套职责与跨包反例

- **S18 子执行（P02、P03、P05、P06）**　`harness.multiagent` 及 `harness/multiagent/child-session-composition.md` 将派生、隔离、通信和可重试清理交给 Harness。角色和工具上限由产品决定，工作层判断独立检查。现有单循环缺子会话管理。B 检查者不能继承实施者的写权，子任务取消后释放工作区，清理失败由原执行方继续处理。
- **S19 代码智能（P03、P04、P06）**　`coding.lsp` 的查询、诊断与服务寿命，`coding.arch` 的确定性导入图、边界查询及可选语义边，见 `coding/lsp/` 和 `coding/arch/`。Rust 尚无相应服务。要求检索和诊断能定位到当前文件版本。服务关闭或缓存失效后不得报旧结果为当前，语义信息缺失不能冒充完整分析。两份完整子域设计仍为提案，保留各已接受子契约，不据此预定语言后端。
- **S20 能力图（P03、P04、P05）**　`harness/capability-catalog.md` 和 `harness/capability-dependency-and-mount-lifecycle.md` 已记录规划、事务绑定、运行和只读投影。模型输入依赖会话，会话依赖资源并可选依赖工作区，Coding 按选择挂载 LSP/Arch。Rust 的插件依赖表不能说明实例绑定。循环或不兼容依赖要在执行前拒绝，失败回滚，按代次和作用域释放，其他使用者仍能工作。按 accepted/ARD-021 限定 Skill 搜索根、深度和预算，不完整发现不得误选低优先级资源，刷新失败保留旧代。进程级连续性仍在推进，不能假定任意热替换可用。
- **S21 续接（P01.3、P03、P04、P05、P07、P08）**　`decisions/accepted/` 的 ARD-004–007 分开可读历史、当前准入、绑定与首条消息共同提交、同一产品绑定中的就绪检查及原执行日志对账。Rust 已有[续接规范](../../design/03-continuation.md)，真实服务待验。读历史不能发起调用，旧意图未知时不得凭新尝试或人工备注清账。复核原执行方后仅提交一次，工作记录引用 Transcript/Blob 而不另存权威正文。
- **S22 目标与观察（P05–P08）**　`goal-method-work/capability-status.md` 第 0 节补充已有会话附着、有限托管和交互入口。嵌套的 `harnesswork.goal` 协调要求版本和多批工作，产品选择下一批、设置预算并核查领域证据。Rust 缺这条链路。进度查询不得冒充重新验收，预算到期仍须收尾。按 ARD-019、020 验证只读重建、当前性和交付判据，不假定崩溃后自动重跑。
- **S23 Web 与桌面（P07、P08.3–4）**　`gui-web-host-interface.md`、`gui-session-capabilities.md` 和 `gui-ui-guidelines.md` 区分连接、业务配置及本地偏好。上游模型与推理、会话改名、工具、权限、压缩、Goal、扩展、LSP 各有入口，动态命令可见不保证能执行。Rust web/ 与 surface/desktop.rs 共享修复页面。浏览器完成 B 并断连刷新，安装后桌面窗口完成 A 并关闭重开。两端均检查键鼠、缩放、长内容、焦点与审批详情。详情不全不能误批，丢回执只读核对，换代后旧决定无效。配置讨论稿不决定 Rust 的认证或远程部署。
- **S24 交付（P09.1–2）**　按 accepted/ARD-008 和本期验收核对声明支持的 Rust 配置、数据与工作区，升级不得要求清空项目，故障不得切回旧写者。无可升级版本则验同版重装及拒绝不支持版本。旧调试构建不足以证明同版制品的干净安装、卸载、独立构建、全部示例、四端实操、真实模型、回归和三方终审。

## 版本差异与适用条件

S10 按本体专项目录校正 subsystem 的旧 SQLite v2 描述。ARD-003–007 将状态归属、稳定语义标识、来源快照、SQLite v3、产品适配和跨版本复核分开。008–011 固定部署选择、身份映射、来源实例和可复现包。012 的 Schema v4 已有按权限规划及本体自有事实的受控提交，源系统写回与对账仍缺实现。源系统拥有的事实须经产品适配方核实，派生值只能重算。R2 对来源和新鲜度的要求独立于是否采用本体数据库。

S06 以支持矩阵区分原生资源、受限数据包和显式批准的只读 Worker。原生扩展或声明验证成功不能证明任意第三方包获准执行。S13–15 的前台标准流、本地连接与受管入口各有独立范围，不能推导默认激活、跨机服务或在途执行自动恢复。上游候选不减免 R2 已承诺的本地重载、第二种非 Coding 装配、人工续接、跨端接管和完整工作验收。协议、配置、存储格式均未验证跨语言互通。
