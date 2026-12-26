# HW02 · 记住一次失败和一次独立检查到底查了什么

[基线](../baseline/harnesswork/attempts.md) · [工作账本](work-ledger.md) · [目标首批](goal-planning.md) · [续接规则](continuation.md) · [评审](../reviews/harnesswork/attempts.md)

用户要知道第一次失败发生在哪一步、复查的是哪次修改、后来文件是否又变了。为此在同一 Ledger 的工作历史中追加尝试意图和有原始凭据的报告。独立日志会让使用者自行对齐受理、来源与尝试序号。沿用同一序列，可按同一截点核对。不给文本消息、宿主备注或任意调用方提供写入“已完成”的入口。

## 准备与信任边界

这是可选的首批路径。沿用 GO01 或 HW01 得到的受理，受信产品先从冻结 binding 核实该方法恰有两个有序步骤，第一步单产物、第二步独立复查该产物，两个角色不同。产品确认每一项检查条件、能力、授权、各主体的真实身份和隔离、有效预算及是否允许尝试。账本只强制核对步骤表、次序、角色区分、已知主体与版本关系。方法图的一般化、跨工作复用、交付判定仍在后续。调用者只限原写者，不向模型、插件和终端开放。

产品在受信边界实现 `harnesswork::attempts::Reader`，以 `Evidence::new(reader)` 保管一个固定来源读取器。首次登记尝试时绑定该实例，此后同工作需同一 Evidence，另建同名来源不能接管。reader() 只读借用适配器。宿主必须确保其依赖不能被替换，按权限提供同一核实截点的短时同步读，不回调账本或在持锁时等待 I/O。

- `read(&Source) -> Result<Proof, Issue>` 回查原执行或检查记录，验证授权、来源版本、完整材料、真实主体及已结束并收尾的处置。Proof 回传完整 source、目标尝试回执 attempt、actor、effect、检查对象 subject 和 finding。只有当前尝试的可验证结果才能产生该对象。普通消息、模型自述、单独的工具退出码或读取前缀不满足条件。没有会话消息时不能伪造消息，只支持已在原库提交且可由 HW01 Source 定位的记录。
- `current(&WorkId) -> Result<Artifact, Issue>` 读取该工作当前的单一产物，Artifact 含稳定 id 与不可改绑的 version（包括必要材料和受测环境代次）。回滚后不能复用失效代次。Issue 分 Missing、Denied、Busy、Corrupt、Unconfirmed。缺少收尾证明时保持 Unconfirmed。不能用新的读取器补造原结果。
- 核心保存有界关联和结论，不保存正文、路径、凭证密钥或执行句柄。读者实现及首次绑定由产品担保，Rust 不能阻止受信适配器撒谎或别名伪装。独立性仅对已记录、经产品规范化的主体成立。宿主在所有查询、重试及写入前复核权限。输入和 Debug 含内部标识，不得直接外发。

## 操作与时序

1. `ledger.attempt(&head, Attempt { operation, step, actor, effect, subject }, &evidence)?` 记录意图，返回的 Receipt 是本次尝试身份。operation 兼作尝试命令号，effect 是该账本内一次性使用的副作用键。没有在途尝试才能登记。生产尝试的 subject 为 None，立即使先前产物与检查失去当前资格，即便新尝试后来失败。只有原执行者能证明是否启动、是否收尾。不得凭意图触发盲重试。
2. 原库提交后，按 HW01 `ledger.link` 登记新来源。每次报告必须指向同工作同一步、意图之后的这条交接回执。允许其他会话来源交错。交接只证明已登记来源，不改变尝试阶段。
3. `ledger.report(&head, Report { operation, attempt, link }, &evidence)?` 只接受当前在途尝试。核对原 Proof 的每个关联字段，按步骤登记 Finding。生产返回 Produced(Artifact)，检查返回 Checked { artifact, verdict }，verdict 为 Passed 或 Rejected，二者必须明确绑定受查产物。两步均可报告 Failed(Failure)，指原执行方核实的运行失败或输入不成立，和检查明确拒绝分列。收尾不明、来源缺失或错配时不追加报告，原意图仍待核实。已登记报告保留原详情入口。实际操作失败后是否值得再试由产品判断，获准后用新尝试和新 effect。已发生的报告即使在迟到期间产物变化仍可按当时版本记录，不能借此恢复当前性。
4. 检查尝试必须指明最近有效 Produced 的**报告回执**作为 subject，不能只写相同版本字符串。提交前须重新核对全部既有报告和当前产物。任何曾登记生产意图的主体都不得检查，包括失败者。失败的检查操作可对同一报告重试。明确给出检查结论后不可挑选另一份结论覆盖，须有新生产尝试及新报告才能再查。只记录该工作内的尝试，不重开已终局工作。本节点没有取消、工作终局或批次推进接口。

## 历史与当前性

新增非穷举 Event 分支 Attempted(Attempt)、Reported(Report, Finding)。`View::replay` 仍要求恰好完整的已确认截点。latest 保持只查交接，`view.progress()` 按当时的最后一次尝试给出 Idle、Pending(意图回执) 或 Observed(报告回执, Finding)，不读取原库。查历史时以回执序号回到工作 entries，依次查 Report、Attempt、Link 及原来源。仅历史可读时不得把过去通过当成现在有效。

`ledger.inspect(&head, &evidence)` 只接受当前末尾，重读此工作全部已登记报告的原凭据，逐项与当时关联及结果比较。最近结果为 Produced 或 Checked 时还要比较当前完整产物。成功返回同型 Progress，仅表示这次取样能复核相应记录。失败、尚无尝试或在途不意味着有可用产物。新增独立检查前也核实其生产报告及当前产物。未经报告的普通来源不会驱动结论。产品必须将真实修改纳入完整版本并另查范围、要求覆盖与权限。验证后材料仍可能变化，交付前还要重新核实。

沿用 HW01 序号、错误和标识格式。每工作最多 128 次意图，每个意图至多一次报告，来源容量仍受原账本限制。需要预留足够回执空间，耗尽或原读取器丢失时不得冒称处置。所有操作号共用命名空间。精确重试同一操作、输入、读取器和原前驱只取原回执，不依赖原证据仍可读，也不表示当前核验通过。异参 Conflict，旧前驱 Stale，错账本、工作或读取器 Foreign。另有 Phase（阶段或模板不适用）、Participant（参与生产）、Mismatch（来源或结论关联不符）、Outdated（当前产物已变）、Evidence(Issue)（原库无法核实）。多错只报一处。预检与取证失败不写历史或占号。进程内串行调用，无取消驱动、持久事务或历史格式承诺。

## 原型试用

在 HW02-D1 的 prototype 内运行。示例用合成的原记录代替真实执行和权限系统。

```sh
cargo test --frozen --test work_attempts
cargo run --frozen --example work_review
cargo run --frozen --example work_pending
```

先看工作被拒绝、修正、独立复查和版本过期，再看来源暂缺时怎样只核实原提交而不启动新操作。
