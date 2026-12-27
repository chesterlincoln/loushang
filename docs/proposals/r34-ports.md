# R34-B 补充设计 · 在受管调用中交接报告责任

[现状](../baseline/harness/r34-ports.md) · [原契约 D1–5](r34b.md) · [接口原型](../../prototypes/r34-ports/custody.rs) · [受信装配示例](../../prototypes/r34-ports/archive.rs) · [契约](../../prototypes/r34-ports/contract.rs)

D60 修订 D56，只补 D53 的两个边界，明确谁能装配并进入一次受管投递，以及原执行服务怎样登记其亲自核实的事实。保持 D53 的清理条件、查询和签认签名，保留原有 Run、控制票和同进程凭据的行为。以下是拟加入 `loushang::harness::custody` 的公开契约，限定受信本机单笔作业。

## P1　按原单装配

宿主先核实账号、原会话、实际项目和私有根，持有登记根租约，保证相关身份、授权和受控操作串行。每笔作业持久预留独占原号和专属存储，先获 [R33](../design/harness/43-control.md) 的 gate.begin，再装配。输入都来自可信登记，不能由客户端、插件、模型或查询结果自行提供。

- Site 有五个 PathBuf。project 指项目根，sessions 指原会话目录，registry 和 depot 分别为本单独占的宿主登记目录与原执行方保管目录，owner 是预先登记的原执行服务身份文件。目录稳定、相互隔离，后三类私有材料须在项目可见区之外，路径不能改指。宿主须独立确认实际对象与原登记，不以路径字符串、同名文件或单独的摘要认证。持有 owner 的原文件描述符只证明受信本机上的登记对象，不能代替主体认证。私有路径和描述符不下发。
- Job 的 base 是 [R21](../design/harness/42-continuation.md) 的 Head。冻结在本次 Assistant 工具请求已提交、本项 Propose 之前，含原控制代、完整绑定、祖先和主历史进度、准确队列进度或从未启用的证明。其余四个 String 是 id、executor、plan、call，按 [R34-A](r34.md) 校验。call 为完整调用键。plan 必须不可改指，含审批与执行两份参数、实际目标及能力版本。新批准后才确认本单原号归属并留存包含批准在内的 Order。重开仍提交同一份初始 Job，另查当前确切进度和当前权限。
- Proposal 是受信宿主从该 plan 指向的私有原件取得的固定提案，含上述 Job 类型的 job、公开的 summary 和 version 两个 String，以及完整的 [Impact](../../src/harness/governance/approval.rs)。job.call 绑定原始调用参数与能力版本。version 指本次审批和执行版本，Impact 载明动作、目标、包括另行解析值的实际参数、权限和后果。宿主在预留前独立核实三者对应同一不可改指的执行计划，不能从本次临时询问反填。原件缺失、描述不完整或无法保证执行参数与版本对应时停止装配。真实效果仍由原服务在启动入口复核。
- 准入只借用这份提案，持续至本次 handle 结束或准入被丢弃。只给保管登记写入 Job 的选择条件，原始参数与私有详情不进入登记、主历史、诊断和公开文案。summary、version 和选择条件本身必须可安全留存。只有获准的本次详细审批按既有规则展示私有内容。不要把凭证放入审批材料。
- access 是宿主提供的本地、短时、不重入的 `Fn(Right) -> bool + Send + Sync + 'static`，闭包绑定本单、已认证控制主体与原执行服务，按权项分别核实。Admit 核准原代投递，Read 核准当前操作者看投影，Record 核准原执行服务查写自身事实，Settle 核准原服务维护该会话。Record 与 Settle 另核服务描述符。撤权须与各次读写和结果交付串行。失权后旧句柄重新检查而非使用缓存，只有原服务恢复授权后才可续报。控制权切换一律使旧 Admit 永久失效，不能授出 Record 或 Settle。

| 操作 | 结果与边界 |
| --- | --- |
| `Custody::reserve(site, &proposal, &gate, access)` | `Result<(Custody, Admission<'_>), Error>`。须有 Admit、Record 和原门 Execute。在询问前独占本单。已有登记拒绝新建，同号同参数改走 open。 |
| `Custody::open(site, job, access)` | `Result<Custody, Error>`。至少有 Read、Record、Settle 中一项，核原件和本单。没有准入、重发、重建或覆盖入口。 |
| `custody.recorder(owner: File)` | `Result<Recorder<'_>, Error>`。核 Record 和同一原执行服务。允许执行服务在发起受管调用前取得此口，批准前无事实可写。 |
| `custody.observer()` 与 `custody.executor(owner: File)` | 分别承接 D53 的 Observer 和 `Result<Executor<'_>, Error>`。lookup 逐次核 Read，settle 逐次核 Settle 和原服务身份。二者不接收执行方事实。 |

Custody、Admission 和 Recorder 不可克隆或持久编码。Site、Job 是可复制的选择条件，不承载权限。多次取得同一主体的 Recorder 只指向同一条受串行保护的执行档，不创建新报告责任。独占通过同一登记、唯一执行原件与单写者保证。协作宿主保证同一门只装配本单一次，不能用另一目录给同一门另建作业。重开原号不能重建准入。释放内存句柄不撤销责任。

## P2　消费一次准入

受信装配者调用 `Admission::handle(self, run: &mut Run<'_>, call: &ToolCall, cancel: &Cancellation) -> Result<Outcome, Failure>` 并等待完成。Admission 借用本次 ExecutionGate。除受管运行与授权交互外，不向产品提供门、控制权、记录口或会话写者。

1. 核原代、完整调用、活写者实际来源及主历史和队列精确进度。拒绝同一写者还注册内存收取口。在写 Propose 或询问之前，核对 Run 实际取得的调用键、摘要、审批版本和经校验的整个 Impact 与固定提案逐项相等。仅接受有完整影响说明的批准动作。首次内容不符报 Policy，零询问、零批准、零投递，保留 Run 既有的失败收尾。沿用 Run 的交互、期限和取消。回答后批准落盘前用 current_plan 复核同一份已匹配的实际提案。没有新批准不能留存报告资格。拒绝仍返回 Run 的拒绝结果，未执行。
2. 新批准成功后，在向交互端发布前把唯一 Execution 按值交予保管方。先完成 D53 的持久交接，再发布决定。发布之后、投递之前再次用 current_plan 全量核对该提案，内容变动报 Unresolved，保留原责任且禁止交付。另核实原写者、队列、权限、执行方与取消，旧代不得启动。任何批准或移交失答均按原号核对，禁止按错误重试工具。
3. 在 R33 的 dispatch 临界区只做有界的本机交付，不在门锁内等待、同步目录或运行插件。执行方收到的唯一请求在可靠登记前不得实际启动，跨界失答不得推断已启动或未启动。交付与持久记录间存在缺口时必须冻结，不能仅凭最后的 Reserved 报告未投递。正式实施须在进入临界区前可靠留存可能交付的意图，区分尚未进入、跨界待核和证实已交付，核实未投递需有独立的封锁和未交付依据。未能排除交付时拒绝 not_delivered，向调用者报告 Stale 或保留原 Io，不对外报告已核实的未投递。取消和撤销发生在交付之后由原方收尾。实际效果入口还要在本地复核授权、目标与取消。
4. 在线 Product 返回只能提供候选结果。实际执行端须已记录终态并清理，成功且仅成功对应 failed 为假。缺清理或不符时返回 Unresolved，不写 Result。正式在线结果须用 D53 原号并取得独立持久回执。未证实终态、发布或同步的失败保持责任。只在核实确实没有批准责任，或者 D53 已确认原号和清理回执时，受信持有人才可执行 gate.finish。审批中断、结果失答和丢弃 future 都不会自动解锁责任。

## P3　由原执行端按顺序记录

只有原服务持有 Recorder。原服务负责根据独立执行证据选择操作，须进一步核对同一作业、原资源与实际事实，不能接受控制者转述的事实。记录口无权签认。所有写入均为 `&self` 上的 `Result<(), Error>`，每次验证原身份、当前 Record、原件及完整顺序。保管方独占前两步 Reserved 和 Dispatched。

| 方法 | 允许的上一步和必需事实 | 追加事实 |
| --- | --- | --- |
| not_delivered() | Reserved，原写者已退，旧投递已封锁，另有确实未交付的证明 | Finished(NotStarted) |
| rejected() | Dispatched，实际执行方明确拒收并证实未启动 | Finished(NotStarted) |
| started() | Dispatched，有实际启动证明，允许迟到 | Started |
| finished(d) | Started，确认终止，d 仅限 Succeeded、Failed 或 Cancelled | Finished(d) |
| cleaned() | 任一种 Finished，所有准备与执行资源均已核清 | Cleaned |

`facts(&self) -> Result<Vec<Fact>, Error>` 仅读本单，给原服务核对原始顺序与迟到报告，最多五项。尚未登记批准时返回 State。无整档导入、改写、撤销、自动推进或任意追加 Fact 的入口。重复或逆序报 State，不增加记录。finished(NotStarted) 报 Invalid。失答先查原序列，已确认则沿用。没有独立持久证据时继续核查，不能只看文件可见就重签。发现双方原件有矛盾按 D53 冻结。观察方不持此口，签认仍由 D53 按原号重读全部材料，不能传入 facts 的结果。

无授权报 Denied，不透露本单是否存在。占用报 Busy，重建登记报 Conflict，原件或选择差异报 Stale。其他存储错误按 D53 处置。调用进入 Run 后沿用 Failure，准入前权限或计划失效可为 Policy、写者或队列失配可为 Storage，批准后的交接或投递不确定为 Unresolved。不得仅凭错误类别判断有无效果。

## P4　选择与验证

计划名和调用键不能证明权限说明未变。给 reserve 借用完整 Proposal 可以复用 Run 的原有键、Impact 相等判断和投递前复核，无需另存详情或引入可自证的摘要。D56 试验消费者将 reserve 的 Job 实参改成 &Proposal，open 仍只取 Job。已交付 API 和存量档案不变。

把记录权交给 Product 会让返回内容的一方自证资源清理。只交给 Session 的新控制者也不能认证执行事实。通过独立服务端口限制谁能逐步登记，保留单独的结清权限。无须公开新的执行循环、可序列化资格或通用日志写入 trait。如果未来需要异机服务或并发多单，先重审身份、原件唯一性、收件回执与调用方隔离。

在基线仓库根执行 `sh prototypes/r34-ports/check.sh`，环境同 D53。[脚本](../../prototypes/r34-ports/check.sh)与[接点](../../prototypes/r34-ports/attach.py)只在隔离 SDK 中为 Run 加入试验参数。实际运行详细审批、取件、受控投递、队列核对与在线结果门。下游 [host](../../prototypes/r34-ports/host.rs) 只用公开入口，固定测试答案与本机回调代替原执行服务。示例完成后删除临时环境，无真实归档。D53 的原号查询与签认另按原契约复用，不在增量中重建第二套。

本原型用有序记录模拟 D53 持久保管。仅在一个受信进程中重连，执行证据和权限来自受控夹具。试验登记不抗篡改、回滚或断电，不可作为正式凭据。I57 须在同一生产路径上验证 D53、P1–P3，含跨进程、登记失答和目录同步断点、实际队列、独立原件与原号签认。尤其要注入跨界后记录失答，重启时即使只见 Reserved 且旧锁已退也须冻结，禁止报告未交付、重派或结清。R40–41 另证真实执行事实。生产身份与四端操作仍按原计划交接。
