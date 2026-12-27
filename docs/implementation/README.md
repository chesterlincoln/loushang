# Loushang Rust V1 实施清单

2026-12-27 · rust/main @ 00a284021 · [已评审路线](../proposals/r2-delivery-route.md) · [R2](../GOAL.md) · [节点证据](../reviews/README.md) · [验收原文](../acceptance/product.md)

**研发暂停。** 恢复后先做 00，再按 01 分工。这里的空框表示本次交接还没有签收，旧代码和局部结果可以复用。勾选时在同行追加证据链接、核对人及日期。改动影响原结论时撤勾并记录原因，保留旧证据。

## 00 开工前由集成负责人核对

- [ ] 00.1 对照用户最新指示、[规范](../../AGENTS.md)、[当前状态](../STATUS.md)、[产品范围](../PRODUCT.md)和[覆盖表](../reviews/coverage.md)。登记实际分支、HEAD、工作树差异与 lane/gui 提交。若偏离本版，先逐项更新受影响卡。
- [ ] 00.2 分开登记已提交树、HR25 候选和其他未跟踪材料。保留 HR25 工作区文件及测试输入的逐文件摘要，核对其与本机 R2/HR25-I1/tree 的差异。不能把本地整改稿、IDE 文件和其他人的设计夹进提交。
- [ ] 00.3 给本批每张卡指定一名写入者，核对 SYS、Foundation 及本次直接使用的设计与实现回执。先标明可沿用、须补席和须重审。前置不齐只做现状、复现和不依赖该结论的设计，禁止抢先改正式实现。
- [ ] 00.4 在各模块现有台账记录责任人、具体节点、开始版本、允许修改的文件、独立输出目录、下一消费者和预定失败对照。公共导出、依赖锁、共享文件与索引由集成负责人串行汇合。

## 01 首批直接派工

| 谁来做 | 恢复后的第一项操作 | 交回什么才可换项 |
| --- | --- | --- |
| 集成负责人 | 下方 HR25.1–4，核清已做工作和剩余风险。另三席不写 model_input | 在途候选按原范围送实施评审或列出退回设计的原因。I-D 保留真实消费者 |
| 工作区维护者 | [W-01](#w-01) 比对 [启动器](../../src/launcher.rs) 185、284 行与 [受保护用例](../../examples/private_state.rs)，核对合成目录实验 | 文件隔离结果和待联验命令清单，移交 APP-01。后者还等 H-04。就绪后转 W-02 |
| 进程维护者 | [W-04](#w-04) 对照 HOST10 D4，核对已有未启动与真实 127 用例和隔离 I3 | 受管与无命令两种工作区的启动、终态、清理矩阵，D4 未过不合入 I3 |
| 模型与工具维护者 | [AI-01](#ai-01)、[AI-03](#ai-03) 分别核旧证据，满足前置后转 AI-02、AG-02 | 可沿用和待补格、绑定指纹与交付次数。把 AG-02 移交 H-01，AI-02 移交 H-04 |

- [ ] HR25.1 读取[原始交接](../reviews/harness/invocation-recovery.md)和 HR24、AP09。核 D3 适用性，把现有 [journal](../../src/harness/model_input/journal.rs)、[gate](../../src/harness/model_input/gate.rs) 和 [示例](../../examples/invocation_recovery.rs) 逐项对齐。变化涉及公开语义则先退设计。
- [ ] HR25.2 对照 I-A、I-B 核双根、损坏、配额、写入和同步失败、强退读回、异常交还、取消后再等及迟到回调。检查 [重启用例](../../tests/invocation_restart.rs) 与 [错误用例](../../tests/invocation_errors.rs) 的实跑版本和退出状态，只补缺失证据。
- [ ] HR25.3 按 I-C 核对重复、复杂度、覆盖率遗漏和关键变异。把正式设计、使用说明、测试、示例与实跑记录一起冻结，实施五份通过前保留候选，不向依赖者放行。
- [ ] HR25.4 I-D 由宿主与 Coding 在 H-07、APP-02 汇合时签收。在已产生副作用但回执未落盘处中断，对照从未启动，重开检查原执行次数、原件独立保管、控制代次、旧写者权限和待核实项。未知不重做。此项不反向阻塞局部验证。

**第一次展示给用户的结果**以 [APP-01](#app-01) 为准。给出普通项目打开、私有状态排除、本人会话重开三份前后对照。并行准备 [APP-02](#app-02) 的甲乙交接及 [C-04](#c-04) 的签收对照。卡号顺序不构成全局串行。只有具体依赖成立才能执行相应步骤。

## 02 如何派下一张卡

- 编号沿用六包整改表，P0 优先，P1 仍必交。“限定通过”等字样只描述所链接的历史材料。首轮保守地以所有已用前置卡的本地放行记录为准，不等下游回验。按依赖满足情况重排，数据与授权、误签收优先。每次优先从可派集合领取一张卡，主责人分配冲突文件的写入次序。各卡标题是唯一任务号，卡内从上到下用 .1、.2、.3、.4 标识具体动作。
- **.1 复现与设计** 按[上游路径](../baseline/system/upstream-scopes.md)和[用户操作](../baseline/system/practice.md)更新模块基线，禁用 Python 测试与示例和废弃 Rust。冻结正反例，先跑黑盒原型、独立断言与仅用公开接口的示例。原型与正式实现两轮均用干净下游查依赖、误引上层、替换、异常、恢复和释放。确认设计五份通过后勾选。已存在实现须逐项论证保留或整改。
- **.2 实现** 在卡内给出的文件查找入口，修改范围以设计为准。涉及已承诺行为、顶层职责或产品规则的变化先列备选、影响和迁移交用户确认。用 ub-mode 回查，覆盖率缺失不可推算。**.3 本地放行** 按同一契约实跑测试和示例，干净下游验最小依赖、误引上层、替换、失败与释放，补文档及实施五份结论。只使用本地契约所需的实证。**.4 联调** 下一消费者独立核验，记录实际入口、异常、重开及原始结果，必要的跨包评审通过后才勾。列表中的多位消费者均要有去向。不把 .4 用作自己下游的开工前置。
- 设计、实现分批。每轮由作者先自评，再派全新独立 Codex A/B/C/D，三席先行、空位补第四席，四人都核全部范围。完整行区间、决策、UI 实操和问题处置追溯到同版五份回执。补审、失效和旧制沿用按规范第 4 节。表内“核对起点”不是放行凭证。受影响的上游重开时同步撤回下游适用结论。
- 以下验证入口均为已有材料，**不代表新增断言已存在**。Rust 测试按需使用 `cargo test -p loushang --test 目标名`，示例用 `cargo run -p loushang --example 名称`。例如 W-04 只补启动分类时可选 `cargo test -p loushang --test hosting_process non_launch_and_genuine_exit_127_are_distinct -- --exact`。核对实际运行测试数、退出码和业务结果。UI、安装和终验按各卡实操，代码测试不能替代。日常只补风险缺口，模块汇合才跑该模块全量与跨包集成，工作区汇合及终验按规范全量。核对后按完成范围本地提交，不推送。
- **记录示例**　APP-02.1 · 待核对 · 00a284021 · 甲备注被记到乙，原确认未解锁乙 · 本机 R2/F02-product/logs/v1/stale.log 第 166–174 行 · 下一步核 AP02 与甲乙身份契约。每次交接另附责任人、版本摘要、已过前置、评审链接、复验命令或实操记录及尚缺项。

**本机实测定位**　相对 R2 归档根，W-01/APP-01 取 F04-product/README.md 与 verify.log，W-02 取 F01-product/matrix.md 与 logs/run-first.jsonl，APP-02 取 F02-product/logs/v1/control.log 和 stale.log。源树 00a284021，离线合成观察，未证明真实网络外发或旧确认解锁新项。缺件或版本变化重新取证。每张卡在责任包的 docs/reviews 下按卡号关联原节点、实际变更和独立回执，状态页只留入口。

## 03 逐项实施卡

- AI　[AI-01](#ai-01) · [AI-03](#ai-03) · [AI-02](#ai-02)
- Agent　[AG-02](#ag-02) · [AG-01](#ag-01) · [AG-03](#ag-03)
- Harness　[H-01](#h-01) · [H-04](#h-04) · [H-02](#h-02) · [H-03](#h-03) · [H-05](#h-05) · [H-06](#h-06) · [H-07](#h-07)
- Hosting　[W-01](#w-01) · [W-04](#w-04) · [W-02](#w-02) · [W-03](#w-03) · [W-05](#w-05)
- Production　[C-04](#c-04) · [C-05](#c-05) · [C-01](#c-01) · [C-02](#c-02) · [C-03](#c-03) · [C-06](#c-06) · [C-07](#c-07)
- 客户端　[CL-01](#cl-01) · [CL-02](#cl-02) · [CL-03](#cl-03) · [CL-04](#cl-04)
- AppHost　[APP-01](#app-01) · [APP-02](#app-02) · [APP-03](#app-03) · [APP-04](#app-04)
- 发行　[REL-01](#rel-01) · [REL-02](#rel-02) · [REL-03](#rel-03)

### W-01

**内部状态排除规则和执行前复核**　P0 · F04 · P03.2 · J18 J20 · 责任人 Hosting 维护者

前置 无表内依赖　｜　核对起点 [限定通过](../reviews/hosting/private-state.md)　｜　[src/hosting/workspace/roots.rs](../../src/hosting/workspace/roots.rs)、[src/hosting/workspace.rs](../../src/hosting/workspace.rs)

- [ ] 按 HOST09 区分已保护的 SDK 与仍用普通 open 的启动器。把根目录分离、相同、两向嵌套、打开后替换分别做成夹具。
- [ ] 在 Hosting 统一项目文件与私有根的准入和使用前复查。保留无命令、撤权、释放和重新绑定路径。
- [ ] 根绑定分离时普通读写成功，重叠时拒绝准入，替换后旧实例拒绝。命令实跑与授权会话重开留给 .4。参考测试 [private_state](../../tests/private_state.rs)、[launcher](../../tests/launcher.rs)，示例 [private_state](../../examples/private_state.rs)。
- [ ] 交给 W-02、W-04、APP-01，分别核对写入差异、实际命令副本和授权会话重开。

### W-04

**可证明的启动状态、命令终态和清理**　P0 · F03、F12 · P03.2 · J08 J23 · 责任人 Hosting 维护者

前置 无表内依赖　｜　核对起点 [重开设计](../reviews/hosting/command-start.md)　｜　[src/hosting/check.rs](../../src/hosting/check.rs)、[src/hosting/isolation.rs](../../src/hosting/isolation.rs)

- [ ] 保留 HOST10 I2 否决和 I3 隔离修补。D4 对照受管绑定与无命令工作区，冻结启动事实、观察中断和清理契约。
- [ ] 按 D4 区分未启动、设施故障、真正退出 127、检查失败和通过。跟踪超时、撤权、主进程退出后的后代清理。
- [ ] 用可计数子进程对照零次与一次启动。无启动证明不能登记项目失败，未收回进程不能签收。本地验证使用独立工作区。参考测试 [hosting_process](../../tests/hosting_process.rs)、[lifetime](../../tests/lifetime.rs)，示例 [check_wait](../../examples/check_wait.rs)。
- [ ] 交给 H-03、C-04、W-05。与 W-01、APP-01 联测真实命令副本排除私有状态，分开记录准入与实际启动。

### AI-01

**拒绝错误形状，原目录仍可用**　P0 · F05 · P01.1 · J15 J03 · 责任人 AI 维护者

前置 无表内依赖　｜　核对起点 [限定通过](../reviews/ai/catalog-shape.md)　｜　[src/ai/catalog/load.rs](../../src/ai/catalog/load.rs)、[src/ai/catalog/layers.rs](../../src/ai/catalog/layers.rs)

- [ ] 核对四种目录加载入口和已有形状断言，标出缺少的位置诊断及回退路径。
- [ ] 保留已覆盖的具名对象约束，只补遗漏的根、默认项、定价、绑定、重复键与追加失败处理。
- [ ] 分别加载正确列表、错位数组和末行错误。原位置可查且不回显敏感值，旧目录和在途请求不变。拔掉项目来源回到用户再回内置。参考测试 [catalog_shape](../../tests/catalog_shape.rs)、[catalog_composition](../../tests/catalog_composition.rs)，示例 [catalog_refresh](../../examples/catalog_refresh.rs)。
- [ ] 交给 AI-02、APP-01，登记实证与未过项。

### AI-03

**可预测的输入和回填预算、拒绝后的调用计数**　P1 · F12 · P01.2 · J23 · 责任人 AI 维护者

前置 无表内依赖　｜　核对起点 [限定通过](../reviews/ai/roundtrip.md)　｜　[src/ai/invoke/validate.rs](../../src/ai/invoke/validate.rs)、[src/ai/invoke/assemble.rs](../../src/ai/invoke/assemble.rs)

- [ ] 固定两轮相同工具，重算 65532 附近和两侧各一档的参数、结果、回填预算。
- [ ] 把各阶段限制及剩余可用量暴露给调用者。若预检拒绝，记录零次执行。另造已执行且回填超限历史。
- [ ] SDK 独立下游比对预检、实际收发和计数工具。边界内可继续，超限有明确阶段，重建请求时能核对原结果，持久恢复交 .4。参考测试 [usage_queue](../../tests/usage_queue.rs)、[request_preflight](../../tests/request_preflight.rs)，示例 [tool_roundtrip](../../examples/tool_roundtrip.rs)。
- [ ] 交给 AG-02、H-05，核恢复不重复执行。

### AI-02

**协议能力表、冻结绑定及迁移边界**　P1 · F09 · P01.2–3 · J03 J15 J16 J17 · 责任人 AI 维护者

前置 [AI-01](#ai-01)　｜　核对起点 [待联验](../reviews/ai/wire-matrix.md)　｜　[src/ai/http.rs](../../src/ai/http.rs)、[src/ai/invoke/transport.rs](../../src/ai/invoke/transport.rs)

- [ ] 按 Chat、Responses、Messages 列认证、普通、流、工具、结构化、推理、用量、终态矩阵，核查 Messages 结构化当前支持边界。
- [ ] 补齐承诺组合及非法响应拒绝。冻结目的地、账号和协议，刷新后在途不漂移，切换不转凭证。未支持的拒绝不得填为成功。
- [ ] 受控回环核实际请求，截断零可执行调用、终态唯一。真实服务另列。公开支持范围冲突退设计，未解决的必交格保持开放。参考测试 [outbound](../../tests/outbound.rs)、[routes](../../tests/routes.rs)、[history_binding](../../tests/history_binding.rs)，示例 [sdk](../../examples/sdk.rs)。
- [ ] 交给 AG-01、H-04、C-01，登记实证与未过项。

### AG-02

**工具整批确认、身份及部分失败规则**　P1 · F10b、F12 · P02.1 · J23 J26 · 责任人 Agent 维护者

前置 [AI-03](#ai-03)　｜　核对起点 [限定通过](../reviews/agent/tool-batch.md)　｜　[src/agent/drive.rs](../../src/agent/drive.rs)、[src/agent/mod.rs](../../src/agent/mod.rs)

- [ ] 冻结同批重复、同 ID 异参、跨会话同 ID、第二项失联四组调用次序。
- [ ] 明确 Agent 批内核对和宿主跨批去重。整批不合格不释放前缀，已提交批次按顺序交付。
- [ ] 第一项成功、第二项未知时保留第一项且第三项不执行。独立会话互不占用，拒绝时零交付。参考测试 [agent_batch](../../tests/agent_batch.rs)、[agent_admission](../../tests/agent_admission.rs)，示例 [agent_batch](../../examples/agent_batch.rs)。
- [ ] 交给 H-01、AG-03，登记实证与未过项。

### AG-01

**各阶段取消责任与收尾结果**　P1 · F10a · P02.1 · J24 · 责任人 Agent 维护者

前置 [AI-02](#ai-02)　｜　核对起点 [限定通过](../reviews/agent/prepare-cancellation.md)　｜　[src/agent/drive.rs](../../src/agent/drive.rs)、[src/agent/monitor.rs](../../src/agent/monitor.rs)

- [ ] 在准备、采样、提交和工具运行四处停住，分别送取消和正常放行。
- [ ] 对照 AG07、AG10 核对协作唤醒、已进入执行后的结清、迟到结果和资源回收。
- [ ] 未启动操作无副作用，已启动保留结果或未知，已取消不再采样。区分取消信号与实际资源退出。参考测试 [agent_cancel](../../tests/agent_cancel.rs)、[agent_preparation](../../tests/agent_preparation.rs)，示例 [agent_cancel](../../examples/agent_cancel.rs)。
- [ ] 交给 AG-03、H-03，登记实证与未过项。

### AG-03

**补充与后续队列、多角色共享驱动及事件契约**　P1 · P02.1 · SYS.2 · J02 J24 J26 · 责任人 Agent 维护者

前置 [AG-01](#ag-01)、[AG-02](#ag-02)　｜　核对起点 [待联验](../reviews/agent/continuous-delivery.md)　｜　[src/agent/monitor.rs](../../src/agent/monitor.rs)、[src/agent/drive.rs](../../src/agent/drive.rs)

- [ ] 逆序编号提交两条补充、一条后续，覆盖等待审批、执行中和收尾边界。
- [ ] 明确本轮接收、下轮消费、未消费队列和观察者断线行为。两角色复用唯一循环。
- [ ] 按确认顺序核实每轮上下文、角色、预算和消费回执。重放通知与断流都不重复消费。参考测试 [agent_inputs](../../tests/agent_inputs.rs)、[agent_delivery](../../tests/agent_delivery.rs)，示例 [agent_roles](../../examples/agent_roles.rs)。
- [ ] 交给 H-05、C-02，登记实证与未过项。

### H-01

**稳定提交身份、重复检测与崩溃恢复**　P0 · F02、F10b · P03.1 · J23 · 责任人 Harness 维护者

前置 [AG-02](#ag-02)　｜　核对起点 [待联验](../reviews/harness/settlement-lineage.md)　｜　[src/harness/session/calls.rs](../../src/harness/session/calls.rs)、[src/harness/session/identity_checks.rs](../../src/harness/session/identity_checks.rs)

- [ ] 沿真实 Driver 记录第一次批准、调用参数、执行号、回执号和会话身份，核对低层回执有无执行权。
- [ ] 将重复提交与同号异参分开处理，分别在意图写入、执行、结果保存之间中断重开。
- [ ] 同一请求只查回原事实，异参冲突，失联不产生第二次执行权，独立会话可用同名调用。参考测试 [resolve_identity](../../tests/resolve_identity.rs)、[writer_identity](../../tests/writer_identity.rs)，示例 [resolve_identity](../../examples/resolve_identity.rs)。
- [ ] 交给 H-02、H-04，登记实证与未过项。

### H-04

**发送前授权、历史隔离及重开规则**　P0 · F09 · P01.3 · J16 J17 J20 · 责任人 Harness 维护者

前置 [AI-02](#ai-02)、[H-01](#h-01)　｜　核对起点 [待联验](../reviews/harness/history-authority.md)　｜　[src/harness/model_input.rs](../../src/harness/model_input.rs)、[src/harness/runtime.rs](../../src/harness/runtime.rs)

- [ ] 保持模型名不变，分别替换地址、账号、工作区、来源，区分查看、新发和转发旧摘录的许可。
- [ ] 采样前按实际绑定重建允许的上下文，排队后换源、撤权后重开都重新核权。
- [ ] 拒绝时 prepare、Recorder、send 均为零。仅准新输入时无旧正文。授权摘录逐条匹配，排除私有推理和密钥。参考测试 [input_privacy](../../tests/input_privacy.rs)、[history_binding](../../tests/history_binding.rs)，示例 [history_binding](../../examples/history_binding.rs)。
- [ ] 交给 APP-01、H-05，登记实证与未过项。

### APP-01

**启动、重开与切换均受真实授权约束**　P0 · F04、F09 · P01.3、P07.1 · J03 J15 J16 J17 J18 J21 · 责任人 AppHost 维护者

前置 [H-04](#h-04)、[W-01](#w-01)　｜　核对起点 [已复现](../reviews/apphost/guarded-turn.md)　｜　[src/launcher.rs](../../src/launcher.rs)、[src/apphost/mod.rs](../../src/apphost/mod.rs)、[src/production/coding.rs](../../src/production/coding.rs)

- [ ] 隔离证据齐备前只用合成数据。以 F04 合成旧会话对照启动器和受保护组合。列出 Workspace::open、Session::open、App::open 的实际装配顺序及释放者。
- [ ] 接通受保护工作区、会话与产品服务。先用独立服务消费者和最小托管适配核首次启动、重开、模型切换、撤权，禁止失败后降级到普通路径。
- [ ] 正常项目可读且自己的会话可重开。重叠目录有可理解错误，旧会话不进入工具、差异、命令输入清单和离线请求。本地先核受管输入集合，真实命令另在 .4 与 W-04 汇合，缺证不得整体销项。参考测试 [launcher](../../tests/launcher.rs)、[private_state](../../tests/private_state.rs)、[session_switch](../../tests/session_switch.rs)，示例 [private_state](../../examples/private_state.rs)。
- [ ] 交给 APP-03，内嵌与完整托管入口分别实测。在启动器运行中替换目录，核拒绝、错误指引、安全退出和恢复正确配置后重新启动成功。挂接四端启动回归与 W-04 命令副本证据。

### H-02

**只核实指定意图，确认与回执可重查**　P0 · F02 · SYS.2 · J22 J23 · 责任人 Harness 维护者

前置 [H-01](#h-01)　｜　核对起点 [待补审](../reviews/harness/settlement-recheck.md)　｜　[src/harness/session/settlement.rs](../../src/harness/session/settlement.rs)、[src/harness/session/recovery.rs](../../src/harness/session/recovery.rs)

- [ ] 对照 HR04 和旧备注实验，区分执行方核实、普通备注和只读查询，分别登记甲乙原件。
- [ ] 绑定原意图与确认操作，重查原确认不改变新项，不从当前选中项推断目标。旧协议兼容先审。
- [ ] 甲结案再让乙未决。甲确认重放不解锁乙，乙原执行者确认后丢回执仍可按原号查到唯一结果。参考测试 [session](../../tests/session.rs)、[resolve_identity](../../tests/resolve_identity.rs)，示例 [execution_recovery](../../examples/execution_recovery.rs)。
- [ ] 交给 H-03、H-05、APP-02，登记实证与未过项。

### H-03

**授权、撤销、子任务和清理的闭环**　P0 · F01、F12 · P03.2 · J07 J08 J26 · 责任人 Harness 维护者

前置 [AG-01](#ag-01)、[H-02](#h-02)、[W-04](#w-04)　｜　核对起点 [待联验](../reviews/harness/child-control.md)　｜　[src/harness/governance.rs](../../src/harness/governance.rs)、[src/harness/children.rs](../../src/harness/children.rs)

- [ ] 列父子两级权限、启动、撤权、在途运行、退出与回收的事件顺序。
- [ ] 限制子角色权限和沙箱范围，撤权拦截新启动，已启动由原执行者结清，清理不明保留占位。
- [ ] 真实命令计数及进程退出证据与会话对账。子任务不能扩权，撤权后无新执行，清理未确认不恢复。参考测试 [governance_binding](../../tests/governance_binding.rs)、[children](../../tests/children.rs)、[revoke](../../tests/revoke.rs)，示例 [children](../../examples/children.rs)。
- [ ] 交给 H-06、W-05、APP-02，登记实证与未过项。

### APP-02

**稳定操作身份、失联核实和控制权交接**　P0 · F02 · P07.2 · J22 J23 · 责任人 AppHost 维护者

前置 [H-02](#h-02)、[H-03](#h-03)　｜　核对起点 [已复现](../reviews/apphost/note-handoff.md)　｜　[src/apphost/interaction.rs](../../src/apphost/interaction.rs)、[src/apphost/service.rs](../../src/apphost/service.rs)、[src/clients/mod.rs](../../src/clients/mod.rs)

- [ ] 保留 F02 正常与错项两份日志，核对 AP02 备注交接设计。对无目标旧命令定义明确诊断与兼容路径。
- [ ] 在服务核实会话、原意图、操作身份和控制代次。切换写者，分别重发旧备注和原确认，重启再查。
- [ ] 两次真实写入各一次。乙能留下自己的备注，重开仍属乙，旧写者无权。仅原执行方可结清，执行方失联时保留未知。参考测试 [apphost](../../tests/apphost.rs)、[resolve_identity](../../tests/resolve_identity.rs)，示例 [apphost](../../examples/apphost.rs)。
- [ ] 交给 APP-03、CLI 和 Web，登记实证与未过项。

### W-02

**协作写者提交互斥与可复现冲突**　P0 · F01 · P03.2 · J27 · 责任人 Hosting 维护者

前置 [W-01](#w-01)　｜　核对起点 [已复现](../reviews/hosting/write-lock.md)　｜　[src/hosting/workspace/write.rs](../../src/hosting/workspace/write.rs)、[src/hosting/workspace.rs](../../src/hosting/workspace.rs)

- [ ] 保留 F01 三类仅显示 denied 的场景。对照 HOST11 与 HOST14，分别构造同进程、双进程和独立目标。
- [ ] 让写入前复核、协作互斥和冲突分类贯穿 Hosting 到实际消费者。另列非协作编辑最后窗口的保证与限制。
- [ ] 同版竞争一成一明确冲突，外部先改两旧提案均拒且内容保留，独立目标均成。比对磁盘、索引、回执与锁释放。参考测试 [workspace_identity](../../tests/workspace_identity.rs)、[workspace_edit](../../tests/workspace_edit.rs)，示例 [workspace_identity](../../examples/workspace_identity.rs)。
- [ ] 交给 W-03、C-06、APP-04，登记实证与未过项。

### W-03

**由获批输入和变更得出的输出凭据**　P0 · F08 · P06.1 · J27 J31 · 责任人 Hosting 维护者

前置 [W-02](#w-02)　｜　核对起点 [待实施核对](../reviews/hosting/write-proof.md)　｜　[src/hosting/workspace/write.rs](../../src/hosting/workspace/write.rs)、[src/hosting/workspace/edit.rs](../../src/hosting/workspace/edit.rs)

- [ ] 核 HOST08 D5 的前置，固定批准前输入集合、精确修改和预期输出。
- [ ] 从获批输入推导写入结果并交给调用者，禁止用任意事后重读现场代替获批输出。
- [ ] 无干预时推导结果等于实际文件。目标、其他输入或脚本另改时不能形成相同的完整签收依据。参考测试 [workspace_edit](../../tests/workspace_edit.rs)、[git_snapshot](../../tests/git_snapshot.rs)，示例 [workspace_edit](../../examples/workspace_edit.rs)。
- [ ] 交给 C-04、W-05，登记实证与未过项。

### C-04

**失败基线、变更和复测可独立对账**　P0 · F03、F08 · P06.2 · J31 J35 · 责任人 Production 维护者

前置 [W-03](#w-03)、[W-04](#w-04)　｜　核对起点 [待补审](../reviews/production/repair-binding.md)　｜　[src/production/coding.rs](../../src/production/coding.rs)、[src/production/coding/projection.rs](../../src/production/coding/projection.rs)

- [ ] 合看 CP02、CP06、CP07 的签收边界，补齐设计及前置。保存真实失败、未启动和检查通过三组基线。
- [ ] 将命令确实启动、变更归属、复测结果、检查定义与同版产物关联，取消与缺证不得签收。
- [ ] 分别在写后替换目标、其他输入、脚本，三次均不 Verified。另验真实修好可重开签收，程序未启动不作失败基线。参考测试 [coding](../../tests/coding.rs)、[worktree_review](../../tests/worktree_review.rs)，示例 [worktree_review](../../examples/worktree_review.rs)。
- [ ] 交给 C-05、C-06，登记实证与未过项。

### C-05

**示例按实际终态判定成败**　P1 · F06 · P06.1 · J36 J40 · 责任人 Production 维护者

前置 [C-04](#c-04)　｜　核对起点 [待补审](../reviews/production/honest-example.md)　｜　[src/production/coding.rs](../../src/production/coding.rs)、[examples/coding.rs](../../examples/coding.rs)

- [ ] 核 CP05，记录正确修复、拒绝、设施错误和提前结束四条示例出口。
- [ ] 让示例根据实际领域终态、复测结果和清理结果判定退出，不以固定模型回复作为成功条件。
- [ ] 独立执行示例并核验文件和退出码。预期成功才报成功，异常、缺证和意外分支可被外部脚本识别。参考测试 [coding](../../tests/coding.rs)，示例 [coding](../../examples/coding.rs)。
- [ ] 交给 CL-01、REL-01，登记实证与未过项。

### H-05

**会话管理、持久队列、压缩和超限恢复**　P1 · F12 · P03.1 · J02 J04 J05 J06 J09 J10 J19 J20 · 责任人 Harness 维护者

前置 [AG-03](#ag-03)、[H-02](#h-02)、[H-04](#h-04)　｜　核对起点 [待联验](../reviews/harness/input-resume.md)　｜　[src/harness/session.rs](../../src/harness/session.rs)、[src/harness/context.rs](../../src/harness/context.rs)、[src/harness/storage.rs](../../src/harness/storage.rs)

- [ ] 列新建、列表、命名、分支、预览、恢复、导出、删除的权限与状态表。锁定短中长会话的耗时和内存预算。
- [ ] 接持久队列与压缩，入队、采样及结果提交后分别强退重开。分支不继承原批准，历史缺失保持只读。
- [ ] 工具结果配对及未消费输入不丢不重。超限已做工具仍为一次。导出无密钥，清理保留被引用事实的可解释状态。参考测试 [session_branch](../../tests/session_branch.rs)、[session_export](../../tests/session_export.rs)、[harness_input_resume](../../tests/harness_input_resume.rs)，示例 [session_resume](../../examples/session_resume.rs)。
- [ ] 交给 H-07、APP-03，登记实证与未过项。

### H-06

**本地插件注册、代次、撤销与失败隔离**　P1 · F07 · P04.1 · J07 J12 J13 J25 · 责任人 Harness 维护者

前置 [H-03](#h-03)　｜　核对起点 [待补审](../reviews/plugins/registry-lifetime.md)　｜　[src/harness/plugins.rs](../../src/harness/plugins.rs)、[src/harness/plugins/instances.rs](../../src/harness/plugins/instances.rs)

- [ ] 按 PL07–10 清点本地发现、清单、依赖、代次、Skill 和生命周期的未审部分。
- [ ] 接真实装载、启停、换代与移除，注入重名、依赖环、缺项、版本或作用域不符和半途失败。
- [ ] 失败保留旧代可调，成功后旧句柄与批准不能启动，原在途调用按原代收尾且只释放一次。插件不能自授权。参考测试 [plugin_instances](../../tests/plugin_instances.rs)、[plugin_skills_conflicts](../../tests/plugin_skills_conflicts.rs)，示例 [plugin_reload](../../examples/plugin_reload.rs)。
- [ ] 交给 C-01、C-03，登记实证与未过项。

### C-01

**最终工具集与模型约束一致**　P1 · F07 · P04.1–2 · J07 J13 J25 · 责任人 Production 维护者

前置 [AI-02](#ai-02)、[H-06](#h-06)　｜　核对起点 [待补审](../reviews/production/publish.md)　｜　[src/production/coding/extensions.rs](../../src/production/coding/extensions.rs)、[src/harness/plugins/assembly.rs](../../src/harness/plugins/assembly.rs)

- [ ] 核 CP01，用本地贡献叠加内置工具到 128、129、131 个模型请求定义，另设更低的模型限额。
- [ ] 按最终有效工具集和实际模型上限在发布前预检，Registry 不依赖厂商，失败保持旧装配。
- [ ] 当前 128 上限夹具中仅首组可发布，超额后旧工具仍可调用一次，停用再重载时旧审批不复活。参考测试 [plugin_assembly](../../tests/plugin_assembly.rs)、[plugin_host](../../tests/plugin_host.rs)，示例 [plugin_assembly](../../examples/plugin_assembly.rs)。
- [ ] 交给 C-02、P04 实调，登记实证与未过项。

### C-02

**可选方法、角色及可调整的计划**　P1 · P05.1 · J11 J28 J29 · 责任人 Production 维护者

前置 [AG-03](#ag-03)、[C-01](#c-01)　｜　核对起点 [待补审](../reviews/production/method-choice.md)　｜　[src/method/validation.rs](../../src/method/validation.rs)、[src/harnesswork/goal.rs](../../src/harnesswork/goal.rs)、[src/production/coding.rs](../../src/production/coding.rs)

- [ ] 核 CP03。分别从内置和本地包选方法，列角色、阶段、约束、检查者、门槛与产物。
- [ ] 让用户从目标生成候选计划，修订再确认。版本变化保留旧记录，实施者不能给自己独立签收。
- [ ] 内置与本地两种方法来源运行同一计划校验，环、缺角色和旧版批准均拒绝。重新选择后按新门槛执行。参考测试 [method_definition](../../tests/method_definition.rs)、[goal_planning](../../tests/goal_planning.rs)，示例 [method_revision](../../examples/method_revision.rs)。
- [ ] 交给 H-07、C-03，登记实证与未过项。

### H-07

**跨轮履约、独立来源和重建判定**　P1 · P05.2 · SYS.3 · J28 J30 J32 J33 · 责任人 Harness 维护者

前置 [H-05](#h-05)、[C-02](#c-02)　｜　核对起点 [待补审](../reviews/harnesswork/source-binding.md)　｜　[src/harnesswork/ledger.rs](../../src/harnesswork/ledger.rs)、[src/harnesswork/rebuild.rs](../../src/harnesswork/rebuild.rs)、[src/harnesswork/goal.rs](../../src/harnesswork/goal.rs)

- [ ] 核 HW07、HW08 和 HR25 I-D，固定 WorkId、目标版本、分支、方法、角色及原始记录引用。
- [ ] 不引入 Coding 重建暂停、继续、重规划、取消和交付，恢复沿用原工作，重做创建新工作。回执未存时核实真实副作用。
- [ ] 移除派生视图再冷启动，零模型调用且进展一致。跨目标、旧产物、自检均不能签收，丢回执不重做，未知与失败分开。参考测试 [work_rebuild](../../tests/work_rebuild.rs)、[work_restart](../../tests/work_restart.rs)、[work_evidence](../../tests/work_evidence.rs)，示例 [work_handoff](../../examples/work_handoff.rs)。
- [ ] 交给 C-03、C-06、APP-03，登记实证与未过项。

### C-03

**第二产品共用同一真实扩展**　P1 · P04.2 回验 · J12 J13 J25 J34 · 责任人 Production 维护者

前置 [C-02](#c-02)、[H-07](#h-07)　｜　核对起点 [待补审](../reviews/production/shared-contribution.md)　｜　[src/production/mod.rs](../../src/production/mod.rs)、[src/production/coding/extensions.rs](../../src/production/coding/extensions.rs)、[src/harness/plugins.rs](../../src/harness/plugins.rs)

- [ ] 核 CP04，分别登记工具、命令、资源、提示、Skill、角色和方法的可调用路径及限制。
- [ ] 让 Coding 和非 Coding 两种真实装配消费同一本地贡献，分别启用与禁用 Goal，切换、撤权、停用和卸载。
- [ ] 两边均能独立调用，权限与状态不串用，卸载后旧引用不可调。核心无领域特判，新宿主不要求 Coding。参考测试 [plugin_host](../../tests/plugin_host.rs)、[plugin_resources](../../tests/plugin_resources.rs)，示例 [reading_room](../../examples/reading_room.rs)。
- [ ] 交给 C-07、任务 C，登记实证与未过项。

### W-05

**普通仓库发现、创建、检查和定向撤销**　P1 · P06.1 · J27 · 责任人 Hosting 维护者

前置 [W-03](#w-03)、[W-04](#w-04)、[H-03](#h-03)　｜　核对起点 [待联验](../reviews/hosting/discovery.md)　｜　[src/hosting/workspace/discovery.rs](../../src/hosting/workspace/discovery.rs)、[src/hosting/workspace/create.rs](../../src/hosting/workspace/create.rs)、[src/hosting/workspace/git.rs](../../src/hosting/workspace/git.rs)

- [ ] 准备含暂存、未暂存、未跟踪和同文件用户修改的普通仓库。不预列每个文件，记录初始三类差异。
- [ ] 按授权发现、检索、读、精准编辑、新建、查看 Git 差异和定向撤销。排除私有目录，复核外部变化。
- [ ] 可从需求找到目标，独立副本撤销后原用户修改和索引逐项相同。外部变化引起冲突，不覆盖或误删。参考测试 [workspace_discovery](../../tests/workspace_discovery.rs)、[workspace_create](../../tests/workspace_create.rs)、[git_snapshot](../../tests/git_snapshot.rs)，示例 [workspace_discovery](../../examples/workspace_discovery.rs)。
- [ ] 交给 C-06、任务 A，登记实证与未过项。

### C-06

**已有仓库定位、精确修改、新建及撤销**　P1 · P06.1 · J14 J27 J31 · 责任人 Production 维护者

前置 [W-05](#w-05)、[C-04](#c-04)、[H-07](#h-07)　｜　核对起点 [待联验](../reviews/production/worktree-review.md)　｜　[src/production/coding.rs](../../src/production/coding.rs)、[src/production/handoff.rs](../../src/production/handoff.rs)、[src/hosting/workspace.rs](../../src/hosting/workspace.rs)

- [ ] 用真实已有仓库登记回归和跨文件功能两题，先锁定能区分旧版和正确结果的独立检查。
- [ ] 将发现、定位、诊断、编辑、新建、命令审批、复测、差异和撤销接入领域工具。核对 LSP 与代码结构查询的实际范围。
- [ ] 先拒绝再修订重批，只执行获准变化，新增测试旧版失败而修复后通过。外部抢改可定位，用户内容保留。参考测试 [coding](../../tests/coding.rs)、[workspace_files](../../tests/workspace_files.rs)、[worktree_review](../../tests/worktree_review.rs)，示例 [coding](../../examples/coding.rs)。
- [ ] 交给 C-07、任务 A 和 B，登记实证与未过项。

### C-07

**失败重规划、多产物检查和只读交付**　P1 · P05.2、P06.2 · J30 J31 J32 J33 · 责任人 Production 维护者

前置 [C-03](#c-03)、[C-06](#c-06)　｜　核对起点 [待联验](../reviews/production/repair-proof.md)　｜　[src/production/handoff.rs](../../src/production/handoff.rs)、[src/production/coding/projection.rs](../../src/production/coding/projection.rs)、[src/harnesswork/lifecycle.rs](../../src/harnesswork/lifecycle.rs)

- [ ] 固定多产物要求和独立检查角色，另建两个只读目标，保存目标和来源版本。
- [ ] 失败后引用原始证据调整计划，支持撤权暂停、换人恢复、检查拒绝和只读交付。完成前重新比对当前要求。
- [ ] 干净副本应用差异后通过。过期产物、漏项或自检不签收。只读分析来源可反查，双目标不串用且仓库零写。参考测试 [work_lifecycle](../../tests/work_lifecycle.rs)、[work_evidence](../../tests/work_evidence.rs)，示例 [work_review](../../examples/work_review.rs)。
- [ ] 交给 APP-03、任务 B 和 C，登记实证与未过项。

### APP-03

**两种部署共用服务，支持多工作区与会话**　P1 · P07.1–2 · J01 J18 J21 J22 J23 J24 · 责任人 AppHost 维护者

前置 [APP-01](#app-01)、[APP-02](#app-02)、[H-05](#h-05)、[C-07](#c-07)　｜　核对起点 [待补审](../reviews/apphost/subscription.md)　｜　[src/apphost/mod.rs](../../src/apphost/mod.rs)、[src/apphost/service.rs](../../src/apphost/service.rs)、[src/surface.rs](../../src/surface.rs)

- [ ] 核 AP03。给内嵌和托管列命令发现、首条受理、查询、订阅、控制、断连与清理对照。
- [ ] 在相同服务契约接多工作区和会话。分别验证 Channel 关联、AppServer 编解码、AppService 附着、AppHost 路由。漏事件重取。
- [ ] 相同命令重连后回到同一目标，断线不重执行。观察者不可写，换代后旧写者失效，切换、释放可查。参考测试 [apphost](../../tests/apphost.rs)、[app_pairing](../../tests/app_pairing.rs)、[lifecycle](../../tests/lifecycle.rs)，示例 [apphost](../../examples/apphost.rs)。
- [ ] 交给 APP-04、四端，登记实证与未过项。

### APP-04

**类型化工作状态、运行中可查与一致投影**　P1 · F11 · SYS.3 · J01 J10 J23 J24 · 责任人 AppHost 维护者

前置 [APP-03](#app-03)　｜　核对起点 [待补审](../reviews/apphost/live-projection.md)　｜　[src/result_status.rs](../../src/result_status.rs)、[src/apphost/interaction.rs](../../src/apphost/interaction.rs)、[src/apphost/service.rs](../../src/apphost/service.rs)

- [ ] 核 AP04。列会话退出、运行终态、工作签收和产物证据四列真值表，加入拒绝、取消、未启动及未知。
- [ ] 给四端同源的状态、待处理动作和诊断，断线或漏通知后可从权威记录重建，约定 CLI 退出兼容。
- [ ] 用独立消费者调用公开服务，逐格核对运行中查询、重开投影和独立事实。拒绝写入后原测试仍失败，服务不能报告已修复。本地放行不依赖四端实现。参考测试 [result_status](../../tests/result_status.rs)、[client](../../tests/client.rs)、[controls](../../tests/controls.rs)，示例 [result_status](../../examples/result_status.rs)。
- [ ] 交给 CL-01、CL-02、CL-03、CL-04 和 REL-01。各端回交真值表、实际画面或终端记录与后端事实，发行方核对安装版。任一端误报则本项不勾，退回对应端。若服务结果本身错误，撤回 .3 并重核下游。

### CL-01

**CLI 任务 A 与退出契约**　P1 · F11 · P08.1 · J36 · 责任人 客户端 维护者

前置 [APP-04](#app-04)、[C-05](#c-05)　｜　核对起点 [待实操](../reviews/apphost/02-clients.md)　｜　[src/main.rs](../../src/main.rs)、[src/clients/mod.rs](../../src/clients/mod.rs)、[scripts/acceptance/cli.py](../../scripts/acceptance/cli.py)

- [ ] 从帮助发现模型、会话、审批、工具和恢复入口。核对旧版脚本依赖，不以演练结果验收。
- [ ] 补普通入口的任务 A 全程，分别操作无色窄终端、EOF、配置错误、拒绝、取消和续接。
- [ ] 记录输入、输出、退出码、后端事实与仓库差异。拒绝无副作用，能解释如何重试，任务失败不被退出成功掩盖。参考测试 [client](../../tests/client.rs)、[launcher](../../tests/launcher.rs)，示例 [client](../../examples/client.rs)。
- [ ] 交给 REL-02 A/CLI，登记实证与未过项。

### CL-02

**TUI 任务 B 与键盘操作**　P1 · F11 · P08.2 · J37 · 责任人 客户端 维护者

前置 [APP-04](#app-04)　｜　核对起点 [待实操](../reviews/apphost/draft-limits.md)　｜　[src/terminal.rs](../../src/terminal.rs)、[src/terminal](../../src/terminal)、[scripts/acceptance/tui.py](../../scripts/acceptance/tui.py)

- [ ] 从真实终端键盘选会话和方法，进入任务 B，准备长历史和多行粘贴。
- [ ] 补焦点、滚动、窄屏无色、撤权、重启和跨端接回。分别从输入和审批区域取消。
- [ ] 粘贴不批准、焦点恢复正确、历史和完整差异可阅。原 TUI 接回并独立检查同一工作，保存操作和画面。参考测试 [client](../../tests/client.rs)、[controls](../../tests/controls.rs)，示例 [client](../../examples/client.rs)。
- [ ] 交给 REL-02 B/TUI，登记实证与未过项。

### CL-03

**Web 任务 B 与断线重连**　P1 · F02、F11 · P08.3 · J38 · 责任人 客户端 维护者

前置 [APP-04](#app-04)　｜　核对起点 [待实操](../reviews/apphost/03-web.md)　｜　[src/surface/http.rs](../../src/surface/http.rs)、[web/app.mjs](../../web/app.mjs)、[web/actions.mjs](../../web/actions.mjs)、[web/style.css](../../web/style.css)、[scripts/acceptance/web.cjs](../../scripts/acceptance/web.cjs)

- [ ] 用浏览器从普通入口开始 B，记录鼠标键盘两条路径、窗口尺寸和缩放。
- [ ] 补审批中断连、刷新、重连、重复点击、返回旧页面与跨端接回。查焦点、读屏名称及对比度。
- [ ] 旧页面无控制权，双击只执行一次。长内容可查，原 Web 接回并独立检查，保留实际画面与服务事件。参考测试 [client](../../tests/client.rs)、[apphost](../../tests/apphost.rs)，示例 [client](../../examples/client.rs)。
- [ ] 交给 REL-02 B/Web，登记实证与未过项。

### CL-04

**桌面 GUI 任务 A 与窗口恢复**　P1 · F02、F11 · P08.4 · J39 · 责任人 客户端 维护者

前置 [APP-04](#app-04)　｜　核对起点 [待实操](../reviews/apphost/03-web.md)　｜　[src/surface/desktop.rs](../../src/surface/desktop.rs)、[web/index.html](../../web/index.html)、[web/style.css](../../web/style.css)、[scripts/acceptance/desktop.py](../../scripts/acceptance/desktop.py)

- [ ] 启用 desktop 特性，安装后从桌面窗口打开 A，记录平台依赖、窗口和输入方式。
- [ ] 分别验证关闭视图与停止工作、审批中关窗重开、缩放、键盘焦点、读屏与长差异，核对共享 Web 视图和原生生命周期。
- [ ] 重开不误批、不重复执行，鼠标键盘均可完成，能确认结果与撤销，提交独立桌面画面和后端记录。参考测试 [client](../../tests/client.rs)、[apphost](../../tests/apphost.rs)，示例 [client](../../examples/client.rs)。
- [ ] 交给 REL-02 A/桌面，登记实证与未过项。

### REL-01

**可安装制品、依赖清单与独立回归**　P1 · SYS.1、P09.1、F12 · J40 · 责任人 发行 维护者

前置 [APP-04](#app-04)、[C-05](#c-05)　｜　核对起点 [待交付](../reviews/system/build-isolation.md)　｜　[Cargo.toml](../../Cargo.toml)、[Cargo.lock](../../Cargo.lock)、[scripts/check-workspace.sh](../../scripts/check-workspace.sh)、[README.md](../../README.md)

- [ ] 按 QA02 核同版构建隔离，列 Linux x86_64 支持环境、桌面依赖、构建参数、安装位置和用户数据约定。
- [ ] 在干净源码与无开发机配置环境生成并安装制品，核升级或首次重装、不支持版本拒绝、卸载与数据保留。逐例实际运行。
- [ ] 记录可执行文件与锁文件摘要、退出码和业务结果。无开发目录和预热缓存也可按文档启动，卸载数据符合约定。参考测试 [sdk](../../tests/sdk.rs)，示例 [sdk](../../examples/sdk.rs)。
- [ ] 交给 REL-02、四端安装复验，登记实证与未过项。

### REL-02

**同版真实项目 A/B/C、四端与接管证据**　P1 · SYS.2–4、P09.2 · J35 J36 J37 J38 J39 J40 · 责任人 发行 维护者

前置 [REL-01](#rel-01)、[CL-01](#cl-01)、[CL-02](#cl-02)、[CL-03](#cl-03)、[CL-04](#cl-04)　｜　核对起点 [待终验](../reviews/system/acceptance-1.3.md)　｜　[scripts/acceptance](../../scripts/acceptance)、[docs/acceptance/product.md](../../docs/acceptance/product.md)

- [ ] 锁定同一候选、四端入口、真实仓库版本、五份独立任务副本与预设失败和成功对照。旧 1.3 仅作回归。
- [ ] 按第 05 节逐项实操，至少一次真实模型从公开入口完整完成 A 或 B。另验观察者接管和旧控制权失效。
- [ ] 逐项附脱敏证据和独立复核。模拟、旧版、环境失败或缺画面不计通过。完成全工作区检查和全部交付回归。参考测试 [work_restart](../../tests/work_restart.rs)，示例 [work_handoff](../../examples/work_handoff.rs)。
- [ ] 交给 REL-03，登记实证与未过项。

### REL-03

**同版证据对账和产品终审**　P1 · P09.2 · J40 · 责任人 发行 维护者

前置 [REL-02](#rel-02)　｜　核对起点 [待终审](../reviews/system/r2.md)　｜　[docs/reviews/coverage.md](../../docs/reviews/coverage.md)、[docs/PRODUCT.md](../../docs/PRODUCT.md)、[docs/acceptance/product.md](../../docs/acceptance/product.md)

- [ ] 逐项反查未映射对象、全部 P 项、历史缺口、新增义务、非阻断限制和交接证据，核制品与源码摘要。
- [ ] 冻结目标、源码、依赖、构建、默认配置、环境、任务和结果，按现制五席同版独立终审。影响行为、构建或验收的变化退回重验。
- [ ] 全部必交闭合、终审五份明确通过，交付制品、源码、安装维护、使用说明、契约、测试示例、限制和复验索引，交付前再比摘要。
- [ ] 按 05.11 登记交付位置、版本和摘要，向用户披露已处置的非阻断限制。

## 04 表外必交与每包退出检查

各 P 组勾选前须核对所列全部覆盖行、关联卡的消费者实证及表外项。已核验的各端在对应 05 条目分别签收。这些勾选项在现有台账落证，按各卡并行补齐，不另算进 36 项。按实际版本逐条勾，未映射或有争议保留开放。SYS.4 在 REL-03 终审前做完。

- [ ] SYS.1 对照 4c08a6332、当前交付树及未提交内容，把每份自主设计、旧提案、实现、测试、示例、构建、界面与替代或删除决定映射到责任包和两轮记录。反查无依据实现、无消费者接口及无实现要求。
- [ ] SYS.2 核 [S01–24](../baseline/system/upstream-scopes.md)、[术语](../baseline/system/product-terms.md)、[J01–40](../baseline/system/practice.md) 和上游 17 个目录、77 项术语、14 项界面能力、8 个工作判据。每项写清保留、取代、差距与验收去向。新增必交建卡，写明阻塞的原卡，禁止用 36 项封顶。
- [ ] SYS.3 核 [Foundation](../reviews/foundation/json.md)、[分层验证](../../scripts/check-layers.sh)和结构化诊断。让存储、插件与服务分别读合法、错误、超限输入，位置和错误类别可用、无机密。独立构建应能发现误引上层。确认 S01–03 权威边界。
- [ ] P01.1–3、P02.1 由 AI、Agent 负责人签。核全模型来源、认证、传输矩阵、实际授权和唯一循环。独立 SDK 及真实宿主分别核多角色、断流、取消和预算耗尽，旧 AI04 原型与遗留质量问题有逐项结论。
- [ ] P03.1、P03.2、P03.2a 由 Harness 与 Hosting 签。S04–05、S18、S21 用真实子任务验证派生封锁、撤权、交接失败占位、进程回收。会话冷启动核队列、预算、原控制权和压缩前后来源，连同 HR25.4 交接。
- [ ] P04.1–2 由插件与 Production 签。S06、S20 逐类列出内置及外部贡献的安装、可见性、作用域、依赖冲突、授权、故障、回收实证。失效代次和第二产品分别独立核验。
- [ ] P05.1–2 由方法与履约负责人签。S07–10、S22 确认旧 Work 职责和本体版本、来源、投影可重建边界。移除投影后按原件重放，模型文字不得写成确认事实。旧计划不可复活，暂停继续不重置预算。
- [ ] P06.1–2 由 Coding 签。S11、S19 与上游逐项对照诊断、语言服务、架构查询的实际需要、公开操作、生命周期及缺失处理。独立仓库验证检索、定位、精准编辑、创建、检查、冲突、差异和定向撤销，任务 A/B/C 各有真实产物。
- [ ] P07.1–2 由服务负责人签。S12–15、S21–22 验协议版本、协商、丢事件重取、成员附着、命令受理和通知边界，内嵌及托管逐项对照。观察者无写权，旧控制者失效，服务投影不得生成业务事实。
- [ ] P08.1–4 由四端逐个签。S16–17、S23 按下一节分别记录实操和后端核验。共享 Web 资源不能代替桌面窗口证据。
- [ ] P09.1–2、SYS.4 由交付负责人签。S24 将前述覆盖差异、历史回执、新增要求、全部集成和实际制品对账。终审前核范围及回归，REL-03.3 过后才签交付。

## 05 五个最低验收实例与交付勾选

CL 各卡 .3 是开发版本的端侧放行，桌面先用独立开发安装包。REL-01 准备可安装候选后做安装回验。REL-02 的前置取各卡 .3，以下 05.1–10 是 REL-02 的必交证据，05.11 是 REL-03 的交付核对。REL 三卡的 .1–.3 分别指方案、执行和该项放行，.4 只记向下一责任方移交。REL-03.1 只要求前置的本地放行及实证，REL-02.4 移交和终审签字不作为 REL-03.1 的前置。REL-03 的 .4 为交付记录，不要求用户回信。

- [ ] 05.1 锁定真实已有项目、初始提交、补丁、权限、用户需求原话、故障点、独立核验人、命令、预期与环境。五个实例使用独立副本，C 另隔离两个目标。先证明检查能区分错误和正确结果，禁止向模型预告文件或解法。
- [ ] 05.2 CLI · A。从帮助定位入口，在同文件有用户修改的仓库复现、拒绝、修订、重批、复测、撤销。另验写前冲突。核暂存、未暂存、未跟踪数据和退出状态。
- [ ] 05.3 安装后桌面 GUI · A。独立完成 05.2 的修复与冲突全程，另在审批时关窗，重开核原工作、焦点和差异。
- [ ] 05.4 TUI · B。装入本地方法和工具，分离实施与检查，跨文件新增功能及测试。失败、撤权、暂停、重启、换端、核实、重新授权、调整计划，原端接回。旧版不过新增检查，干净副本应用差异后通过。
- [ ] 05.5 Web · B。用另一份仓库完成 05.4 全程。另验刷新、断线重连、重复点击、后退和原端接回，独立核执行次数。
- [ ] 05.6 公开入口 · C。两个目标分别核来源版本，注入插件冲突、断流和工具回执丢失，再停用、卸载、重开。零仓库写入、零串用，旧能力不可调，未知不得报成功。
- [ ] 05.7 在同版安装制品上按四端 × J01–40 逐格登记适用性、入口、实际结果和证据。不适用写明理由，补未触达操作。逐端核模型、会话、目标、权限、插件、方法、历史、差异和交付。覆盖初用、空态、加载、误操作、拒绝、失败、取消、重试、恢复、接管。核观察者与写者交接，同目标、同审批、同产物，旧写者无权。
- [ ] 05.8 逐端登记版本、输入方式、尺寸、可发现性和错误定位。终端核无色窄屏、滚动、键盘。Web 和桌面核键鼠、缩放、焦点顺序、长内容、对比度、语义名与屏幕阅读器。留脱敏操作前后画面或终端记录和后端事实。不能复核实际画面时留缺口。
- [ ] 05.9 至少一个真实模型经产品公开入口完整完成 A 或 B。记录模型、协议、配置、授权、调用、差异与独立核验。服务失败保留证据，重试或换能力相符的模型，不用离线回放抵扣。
- [ ] 05.10 核同一候选安装、升级或首次发行重装与卸载。干净源码按规范执行 fmt、check、clippy、test、跨包、全部示例实跑和最终全面回归。核对退出码、结果和制品身份。
- [ ] 05.11 终审前对账 04 所有范围与未决项，锁定版本及证据。REL-03 同版五席通过后核摘要和交付清单，签 P09、SYS.4 及交付记录。

**汇报模板**　实际新增可用操作及证据／仍不能完成的操作／本地放行卡数和消费者闭合卡数分别列出／新增与重开项／P 组逐项结果／五个实例与其他终验要求／下个可派编号及阻断。只统计有当前证据的条目。旧的主观百分比、打勾数量、提交量均不折算项目百分比。
