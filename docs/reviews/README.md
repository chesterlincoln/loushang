# 完整产品重新评审与交付记录

> **评审方式变更**　自 AI16-D1 重新送审起至 2026 年 12 月 26 日恢复外部评审前，采用 Codex 和两位独立 agent。**下表是历史导航，标为通过的节点仍须核对五份回执。** 旧记录只代表当时的范围和参与方。现按 [AGENTS.md 第 4 节](../../AGENTS.md) 并行补审，逐行、逐决策、逐界面核对作者自评、独立 Codex 评审 A、B、DeepSeek 和 Kimi 各自的回执与复验结果。尚未完成全量覆盖核对，任何旧结论均不能单独作为交付依据。

[持续目标](../GOAL.md) · [产品能力](../PRODUCT.md) · [状态](../STATUS.md)

以 2bb906bb1 为历史分界。原来的评审结论不自动转为本轮通过。表中每行须逐项核实设计、实现、测试、示例、使用文档、真实任务及各轮专家意见。明确记录来源、范围、尝试、修订和复验。未闭合项进入开发，重审结束后继续推进实现和交付。

[并行模块与汇合条件](parallel.md) · [用户工作差距](../baseline/system/practice.md) · [上游职责核查](../baseline/system/upstream-scopes.md)

| 范围 | 重审与实践核对 | 历史设计结论 | 历史实现及实操结论 |
| --- | --- | --- | --- |
| [整体架构与公共协议](system/r2.md) | 事实归属、层间依赖、可演进性与装配 | SYS.1–3 通过 | 七组分层及共同协议通过，真实消费者与 SYS.4 待验 |
| [Foundation](foundation/json.md) | 有界 JSON 值、跨层观察与诊断 | F01 通过 | F01 通过，消费者和诊断待验 |
| [AI](ai/README.md) | 身份、来源、调用、协议、流、成本、认证与上下文隔离 | SDK、AI27–29 通过 | [SDK](ai/26-package.md)、[发送前输入核对](ai/27-input.md)、[目录对象](ai/catalog-shape.md)和[跨轮预算](ai/roundtrip.md)通过，待 P01.3、P07、P08 和产品实测 |
| [Agent](agent/r2-loop.md) | 唯一循环、流事件、控制、连续输入、取消与执行次数 | AG01–05 通过 | [连续输入](agent/inputs.md)、[运行观察](agent/observation.md)、[独立 SDK 和角色交接](agent/package.md)及[等待与结清](agent/wait.md)通过，真实执行者、并发差异与持久宿主待验 |
| Harness | 会话、上下文、权限、运行、子任务与恢复 | H01-R2a、H02–03-R2、H04–10、HIN01、H02b、HC01–02、HM01–05、HR01 通过 | [只读核对](harness/inspection.md)、[有效写者](harness/writer.md)、[占用释放](harness/release.md)、[执行方确认](harness/settlement.md)、[发现与选择](harness/discovery.md)、[标题操作](harness/naming.md)、[核实后接管](harness/resume.md)、[脱敏导出](harness/export.md)、[只新建](harness/creation.md)、[分支](harness/branches.md)、[连续输入受理](harness/queue.md)、[清理收尾](harness/retirement.md)、[上下文装配](harness/packing.md)、[单批缩减](harness/reduction.md)、[采样绑定](harness/sampling.md)、[输入核对](harness/model-input.md)、[增量归档](harness/input-archive.md)、[本机确认](harness/input-journal.md)、[发送前的持久确认](harness/preparation-gate.md)和[工具批身份](harness/resolve-identity.md)通过，生产授权、持久关联与治理待验 |
| Hosting | 访问范围、进程、隔离、真实项目命令与文件冲突 | HOST01–07 通过 | [命令持有与回收](hosting/lifetime.md)、[工作区身份与并发写入](hosting/identity.md)、[局部 Git 差异](hosting/git.md)、[只读查找](hosting/discovery.md)、[精准编辑](hosting/edit.md)、[单文件新建](hosting/create.md)和[错误分类](hosting/read-fault.md)通过，真实仓库联调待验 |
| 能力与插件 | 装配、授权、资源、真正的贡献、更新与释放 | PL01-R2a、PL02、PL02-H.1、PL03–05、PL05-R1 通过 | [本地发现和预检](plugins/manifest.md)、[声明整组发布](plugins/assembly.md)、[只读别名宿主](plugins/host.md)、[受信同步实例](plugins/instances.md)、[提示与 Skill](plugins/resources.md)、[原生 Skill 发现](plugins/skills.md)和[逐根核准](plugins/skill-roots.md)通过，服务接入与异步资源回收待验 |
| Goal、Method、HarnessWork | 规划、调整、事实、交付与重建 | M01、HW01–06、GO01–02 通过 | [方法静态编译](method/definition.md)、[工作受理与引用](harnesswork/ledger.md)、[首批规划](goal/planning.md)、[尝试与检查](harnesswork/attempts.md)、[派发与终局](harnesswork/lifecycle.md)、[多批目标](goal/series.md)、[只读重建](harnesswork/rebuild.md)、[单工作保管](harnesswork/custody.md)和[单工作续写](harnesswork/resume.md)通过，目标恢复与真实产品干预待验 |
| Production/Coding | 领域角色、仓库工作与验收、独立产品复用 | 待审 | 待审 |
| AppHost 与服务 | 产品选择、命令、状态、订阅、生命周期和接管 | 待审 | 待审 |
| CLI、TUI、Web、桌面 GUI | 各端单列真实任务，切端与异常恢复 | 待审 | 待审 |
| 工程与交付 | 独立调用、依赖、安装、变更兼容、CI 和整体验收 | 待审 | 待审 |

[AI30 账号与传输矩阵](ai/wire-matrix.md)通过两轮五份评审，限 W1–4 的离线证据。真实账号、撤权、计费及线上模型由 P01、P03 与 P07 联验。

[HA01 原写者核验](harness/authority-start.md)通过 H-03a 两轮限定评审。尚待实际执行方交付、在途撤权和跨端结清。

[HC03 短会话窗口](harness/review-window.md)通过受信本机只读复核的两轮评审。模型输入压缩与跨进程恢复另验。

[AP05 单项交付查询](apphost/result-status.md)两轮限定通过。产品签收、并发读取和展示另验。

[AG10 撤回后核实](agent/late-outcome.md)两轮限定通过。独立下游保留原回执，实际设备和跨端恢复待验。

[AG11 采样准入](agent/sample-admission.md) D1 与 I2 五方通过独立 Agent SDK。已消除首次轮询前的调度间隔，受管宿主、重试和原写权仍待联调。

## 设计已通过，等待实施汇合

[AP07 本地访问资格](apphost/local-binding.md) D2 通过。I2 原执行者缺少真实受管路径的结清凭据，转 HA05。

[AP08 受管模型调用](apphost/guarded-turn.md) D1 通过。I2 退避与竞态已复验，T3 依赖未通过的 G3。

[HOST08 已写现场](hosting/write-proof.md)的 D5 已完成五份限定评审。正式合入前核实 W-01、W-02，另审 Coding 的签收路径。F08 仍为交付阻断。

[HOST10 检查结局](hosting/command-start.md)的 D3 已完成五份限定评审。I1 实测监督失败后仍会把零退出当作通过。I2 须验证首次决定、监督连续性和逐项释放，W-04 仍未完成。

[HOST11 协作保存](hosting/write-lock.md)的 D3 五份限定通过。W-01、非协作编辑保全与真实双会话仍待验证。

[HOST14 协作保存边界](hosting/save-lifetime.md) D1 仅通过受信目录设计。末次复读与普通项目编辑保护待验。

## 等待补审的设计

| 记录 | 已验证范围 | 尚缺 |
| --- | --- | --- |
| [QA02 构建隔离](system/build-isolation.md) | D1 复现测试程序新编却命中另一份库 | 七项已定向复验，仍缺两份外评及正式执行器 |
| [AI31 事件边界](ai/event-decoding.md) | D3 五方通过隔离 SDK 的控制帧与标注规则，I2 合版限定通过 | 存量质量、真实路由及产品集成 |
| [AI32 回环接收期限](ai/loopback.md) | D3 与 I1 限定通过，合入 AI30 后的私有回环测试 | 真实授权、网络与产品期限另验 |
| [AI40 目录与账号切换](ai/session-switch.md) | D2、I1 单进程串行离线消费限定通过 | 真实工作区、持久授权、网络与多写者 |
| [AI33 内置绑定](ai/provider-readiness.md) | D1 核对 44 条绑定与 1,460 格离线请求 | 两份外评、实际出站、认证及真实响应 |
| [AI34 回调前授权](ai/attempt-guard.md) | D4、I1 受信宿主撤回与限时收尾离线通过 | 真实传输、录制与身份装配 |
| [AI35 响应恢复](ai/response-matrix.md) | D2 和 I1 五方通过三协议离线恢复与独立消费 | 并行、真实传输和工具审批验收 |
| [AI36 同流交错](ai/message-frames.md) | D2 五方限定通过，正文、推理和工具分片交错，I2 合版限定通过 | 存量质量、真实路由及产品集成 |
| [AI37 交错确认](ai/response-events.md) | D2 五方通过身份、交错和整批拒绝设计，I2 合版限定通过 | 存量质量、真实路由及产品集成 |
| [AI38 控制事件](ai/control-frames.md) | D1 五方通过保活、进度、标注与工具预览设计，I2 合版限定通过 | 存量质量、真实路由及产品集成 |
| [AG06 工具批](agent/tool-batch.md) | D2、I1 串行 SDK 消费与门禁限定通过 | 生产授权、持久化交接与恢复 |
| [AG07 准备时停止](agent/prepare-cancellation.md) | D1、I1 独立 SDK 核对运行取消、错误优先与释放 | 真实资源期限、授权与进程恢复 |
| [AG08 连续输入](agent/continuous-delivery.md) | D1、I1 通过隔离宿主的续接、竞争、角色和错误 | 持久会话、动态授权与真实邮箱 |
| [AG09 邮箱交付](agent/mailbox.md) | D1、I1 通过空查、两类消息、单侧撤回和迟到结果 | 命令代次、真实回收与持久交付 |
| [HR02 首条输入](harness/frozen-input.md) | D3 受信单写者的完整身份、版本与接管检查 | 两份外评、Run 和真实产品迁移 |
| [HR03 运行准入](harness/run-admission.md) | D2 重复提交、策略变化与首条通知后失联 | 两份外评、HR02、真实控制者与发送授权 |
| [HR04 中断核实](harness/settlement-recheck.md) | D1 核对旧意图、迟到备注和重查权限 | 两份外评、执行凭据、H-01 和 AppHost 汇合 |
| [HR05 超限恢复](harness/limit-recovery.md) | D2 工具计数、重开核对、严格重名拒绝和本地预检 | 两份外评、真实续调与跨文件恢复 |
| [HR06 会话状态机](harness/transition-quality.md) | D2 复核审批、发布顺序、独立构建及覆盖文件归属 | 两份外评、统一覆盖口径和正式汇合 |
| [HR07 会话增长](harness/session-growth.md) | D1 对照 8、32、128 轮的写入与恢复 | 两份外评、写入超限、回退保护和替换验证 |
| [HR08 持久记录](harness/receipt-storage.md) | D3 同步、可信位置、构建隔离与写入和活动体积 | 两份外评、真实存储故障和会话替换 |
| [HR09 追加与接管](harness/input-commit.md) | D4 单条本地提交、持锁核对已知前缀、拒绝补写标记及写锁释放 | 两份外评、迁移、真实投影与发送 |
| [HR10 迟到备注](harness/note-target.md) | D2 原意图、重查和异祖先拒绝 | 两份外评、结案凭据和服务交接 |
| [HR11 执行来源](harness/settlement-lineage.md) | D2 全部祖先、重开和已确认时的原件检查 | 两份外评、长历史代价、耐久性与真实执行清理 |
| [HR12 持久取件](harness/staging.md) | D1 顺序、撤回、重演、已取未送和异常退出 | 两份外评、消息提交与清退 |
| [HR13 上下文补充](harness/steering-context.md) | D3 同一选择的接管前后状态、队列后缀、回复编号 | 两份外评、可持久接管与所有历史消费者 |
| [HA02 会话配对](harness/pairing-policy.md) | D1 直接调用时拒绝冲突配置、原号重试和历史重开 | 两份外评、应用装配和写者治理 |
| [HA03 指定历史摘录](harness/history-authority.md) | D3 本地授权、错票与路由漂移、未知交付 | 两份外评、正式重试保护、持久授权与四端 |
| [HA04 子任务撤权](harness/child-scope.md) | D1 父子许可、同步启动和释放 | 两份外评、真实子进程与持久接管 |
| [HOST09 私有状态](hosting/private-state.md) | D7 设计与 I4 独立 SDK 限定通过，保留根、撤权与回收 | 正式接入、类型化结果、真实部署和持久恢复 |
| [AP06 本地交互结束](apphost/interaction-end.md) | D1、I2 本地四端退出限定通过 | 等 AP07、AP08、HOST09 合版及界面复验 |
| [HOST12 单文件撤销](hosting/undo.md) | D2 反向替换与结果不明时的现场保护 | 两份外评、竞争、权限、多文件与真实恢复 |
| [HOST13 文件工作区](hosting/file-access.md) | D2 与 I1 限定通过，无命令实例可读写且拒绝检查 | 私有根汇合、真实授权和 W-05 |
| [PL06 Skill 扫描](plugins/skill-scan.md) | D1 独立原型范围、资源上限与复杂度 | 两份外评、其余高分函数和正式复验 |
| [PL07 Skill 选择](plugins/skill-selection.md) | D2 三套构建的同根绑定、预览和拒绝，局部复杂度复算 | 两份外评、正式装配和真实代次验证 |
| [PL08 索引换代](plugins/generation.md) | D1 旧查询收尾、撤下与释放 | 两份外评、票据主体、真实装载与异步清理 |
| [PL09 技能刷新](plugins/skill-walk.md) | D2 目录复核、超额时停止和旧组保护 | 两份外评、真实宿主权限与 PL07 汇合 |
| [PL10 实例换代](plugins/registry-lifetime.md) | D2 分辨跨代查询、撤下与已复制结果释放 | 两份外评、真实核权与异步释放 |
| [HW07 单工作索引](harnesswork/index-quality.md) | D2 深表、截点、分组核对和变异归因 | 两份外评、独立覆盖与最大合法历史 |
| [HW08 工作来源](harnesswork/source-binding.md) | D2 全部交接、原始 Begin 与取样顺序 | 两份外评、宿主原关联持久化、混合报告和真实恢复 |
| [CP01 工具整组切换](production/publish.md) | D1 真实读取、超限保留原表、换代收回旧批准 | 两份外评、真实授权、命令与写入 |
| [CP02 修复证据](production/repair-proof.md) | D4 前缀、终止条件和结案可信度 | 两份外评、F08、执行凭据与实际独立验收 |
| [CP03 方法与检查](production/method-choice.md) | D2 两种来源、调整门槛与历史实施者隔离 | 两份外评、角色与工具实装、恢复与交付 |
| [CP04 共享读取扩展](production/shared-contribution.md) | D1 两个产品独立装配、停用与释放 | 两份外评、其余贡献、运行中撤权和真实职责装配 |
| [CP05 示例退出](production/honest-example.md) | D3 核对首个失败、终态、现场、清理和退出 | 两份外评、C-04 和审批预览写失败实测 |
| [CP06 写后归属](production/repair-binding.md) | D2 旧日志拒绝、首次缺证停止和三项漂移 | DeepSeek 送审受阻、取消与正式路径 F08 |
| [CP07 取消与签收](production/repair-cancellation.md) | D2 最后复测与签收边界、收据保管 | 两份外评、正式 F08 和真实失联恢复 |
| [CP08 逐项复核](production/worktree-review.md) | D2 和 I1 限定通过，合成仓库写后核查与取消 | 真实仓库、持久归因及在途依赖汇合 |
| [AP01 应用配对准入](apphost/option-admission.md) | D1 装配前拒绝、合法更正和旧操作核对 | 两份外评、HA02 联调、托管恢复和四端 |
| [AP02 备注交接](apphost/note-handoff.md) | D2 控制代、只读重查与取消确认 | 两份外评、执行竞态、持久恢复和客户端 |
| [AP03 重新订阅](apphost/subscription.md) | D1 同名会话、旧信号与恢复全量观察 | 两份外评、托管与跨端切换 |
| [AP04 实时进展](apphost/live-projection.md) | D2 观察隔离、确定未执行和未知结果 | 两份外评、日志领先、故障重开与正式入口 |
| [UX01 草稿与输入](apphost/draft-limits.md) | D5 核对专用终端的跨窗前缀与拒绝恢复 | 新版两份外评、正式接入和四端实操 |

## R2 每轮如何判定

按[覆盖清单](coverage.md)为每个节点在本目录对应模块下记录以下内容。上表只作导航。设计、实现和终审分别记录，严禁相互借用结论。

- **对象与依据**　节点编号、责任包、契约版本、上游路径与提交、Rust 设计与差异、用户实践缺口、消费者、验收任务、测试、示例及未决项。
- **独立输入**　先留存 Codex 作者自评，再向两名新建且不继承对话的独立 Codex 评审 agent 及经各自 MCP 调用的 DeepSeek 和 Kimi 并行提供同一组材料和问题，不含任何一方意见。三方均按 AGENTS.md 五个视角审查，界面另查交互与视觉。已提交材料列提交与路径，其他材料和验证结果列 SHA-256。
- **逐次尝试**　记录轮次、快照、评审方、时间、输入摘要、实际返回或错误、覆盖与缺失、阻断项及结论。脱敏后保留可回查的请求和回执。不虚构服务端元数据。仅有转述、缺回执、停止、失败、超时、截断、覆盖不全、含糊或附未决条件均记未通过。
- **重试与分片**　原快照重试不覆盖失败记录。连续失败时检查材料与服务，必要时按同一清单拆分。逐片核对原件与上述五份记录各自的覆盖并集，另送跨片关系及合并结果确认。更换材料必须标新版本并让三方复核。仍无法完成时保留阻断和恢复入口，转做无依赖工作，禁止换评审方或按多数通过。
- **处理与复验**　逐项记录意见、依据、采纳或不采纳理由、修订、复验命令与结果。有效阻断不得以延期销项。分歧须核实后交回确认。严格执行 [AGENTS.md 第 4 节](../../AGENTS.md) 的通过判据。每次恢复列明当前阶段、最近证据、待联调消费者和下一动作。

- **当前放行依据**　逐节点以[工作规范](../../AGENTS.md)第 4 节为准。上方历史导航不能作当前通过清单。新工作与补审均只按同阶段合批，每节点单列五份回执和前置状态。设计缺证时实现保持未通过，汇总意见不得复用。

### 最小评审索引

每条由节点、阶段、材料版本、尝试编号和实际评审方唯一定位。分别记录作者、A、B 的 agent 身份、独立性依据、冻结原件位置及两条 MCP 路径，核对身份互异、评审独立和五份明确结论。按下表记录，可引用有摘要的清单、归档和回执，必须能从评审对象和评审回执双向查回。不得仅保存转述或通过标记。

| 索引项 | 最小字段 |
| --- | --- |
| 对象 | 提交或快照、文件路径和 SHA-256、完整行区间列表，决策编号和文档段落，端与页面、组件、状态、操作路径和关联源码。标明不适用项及理由 |
| 请求 | UTC 时间、实际角色和通道、请求原件与 SHA-256、分片对应对象和上下文、跨片组合 |
| 回执 | UTC 时间、实际回执原件与 SHA-256、各角色意见、实读范围与遗漏、实际视觉输入方式、失败详情或明确结论 |
| 处理 | 问题编号、依据与取舍、变更和影响范围、复审与实测证据位置及 SHA-256、已验证修复或保留限制、每方覆盖并集、遗漏、片间行为核对结果和最终判定 |
| 可用性 | 持久归档位置、归档内相对路径和索引、完整性核验方式与结果。在汇合、清理后和交付前实际打开核验，失效即撤回相应通过状态 |

请求和回执按实际保留的脱敏原件字节计算摘要。归档只向获授权的维护与审查人员开放，按清单逐文件核验，并在归档外保留归档整体摘要。超过保留期后核实无追溯义务再清理。

以当前候选文件摘要为准，分别计算每方在当前版本的完整覆盖并集。变更使受影响的行、决策、界面和上下游行为的旧结论失效。沿用未变部分时，须保留新旧版本与区间映射、内容相同及适用条件未变的证据，将映射和影响分析交各方确认。不能证明时重新评审。任一方的当前覆盖有缺口则未通过。

例如仅改第 90 行，三方复审第 80–100 行及全部受影响调用方，确认其他区间的沿用依据，并集覆盖新版全部行时，满足代码覆盖要求。漏掉第 90 行、缺少一方回执、遗漏受影响消费者或无法取回归档均须判定未通过。

反查一个界面错误状态时，须能找到触发操作、对应实现、后端事实与三方各自覆盖的证据。CLI 和 TUI 留真实终端记录，涉及视觉布局另留画面。Web 和桌面 GUI 必须提供实际画面。只读文字说明不能认定视觉已审。交付前分别选取一项真实代码变更和一个真实 UI 状态双向核验索引。正常对照应通过，缺行、缺回执、缺视觉证据、遗漏调用方和归档失效副本必须逐一被拒绝，保留检漏输出。

## 历史证据审计

对 2bb906bb1 的 docs/reviews 中 137 个送审标识与本次工作会话保留的工具返回值逐一配对。DeepSeek 均有文本返回。Kimi 有 102 份文本、32 个超时、3 个 HTTP 500。统计按标识保留的返回值，不是全部请求次数，也不把有文本当成评审通过。以往部分重试仅在文档里有摘要，未覆盖保存的失败返回。不能据此断言所有重试失败，也不能据此证明每份原材料均已获同版本完整复核。模型服务中断与产品运行时的账户配额是两件事。

以下为保留错误返回的 35 组。每项所属模块进入全量重审，其余有文本的模块也须重审。旧版的分组编号沿用原档，不与新产品编号混用。

| 原送审标识 | Kimi 记录 |
| --- | --- |
| `Agent01-I` | HTTP 500 |
| `AI01-D` | 超时 |
| `AI01-I` | 超时 |
| `AI02-D2` | 超时 |
| `AI02-Ib` | 超时 |
| `AI02-Ib1` | 超时 |
| `AI02-Ib2` | 超时 |
| `AI02-Ib5` | HTTP 500 |
| `AI03-Ia` | 超时 |
| `AI03-Ic` | HTTP 500 |
| `AI03-I2c` | 超时 |
| `H01-D` | 超时 |
| `H01-D2` | 超时 |
| `H01-D3a` | 超时 |
| `H01-I` | 超时 |
| `H01-I2a` | 超时 |
| `H01-I2b` | 超时 |
| `H02-D` | 超时 |
| `H02-D2` | 超时 |
| `H02-D3` | 超时 |
| `H02-D4a` | 超时 |
| `H02-D5` | 超时 |
| `H02-I1` | 超时 |
| `H02-I3` | 超时 |
| `W01-D2` | 超时 |
| `W01-I` | 超时 |
| `W01-I2a` | 超时 |
| `W01-I2b` | 超时 |
| `W01-R-fs2` | 超时 |
| `W01-R-proc` | 超时 |
| `P01-D` | 超时 |
| `P01-I` | 超时 |
| `P01-R-plugins` | 超时 |
| `C01-D1` | 超时 |
| `A1` | 超时 |
