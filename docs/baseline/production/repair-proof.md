# CP02 · 受限修复的证据连续性

[设计候选](../../proposals/repair-proof.md) · [原方法](../../design/production/02-coding.md) · C-04 见 `docs/remediation/05-production.md` · [任务 A](../../acceptance/product.md)

用户要核对一次修复是否由已批准的修改解释。即使命令最后通过，也要能区分项目原有失败、检查根本没启动、别人的修改和另一份工作留下的记录。当前仅研究已授权、固定检查、单次替换一个已有文件的修复。P06.2 的独立检查者、普通仓库和多产物验收仍开放。

## 上游依据

核对 zhnt/loushang 的 lane/gui 工作树和提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，以下路径相对 docs/internals。只查公开文档。本轮没有核实 Python 运行行为，未读其测试、示例或实现。

- strategy/strategy.md L5–17、glossary/loushang-product.md L311–315、architecture/architecture-overview.md L20–26 和 architecture/subsystem.md L401–445 将可追溯交付、领域判断和履约记录分开。Agent 执行循环，Harness 治理，Method 表示工作契约，HarnessWork 保存实际事实，Coding 判断领域证据是否足够。
- architecture/harness/workspace-execution-boundary.md L5–24 将进程执行与产品适配分开。Rust 由 Hosting 承担底层进程与文件职责，Harness 控制授权。architecture/coding/method-facts-contract.md L5–31 用结构化事实保留方法和步骤身份。
- architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md L5–11、L40–45 已接受，实施部分完成。身份、生命周期、实际结果及必要依据必须保留，读取日志不授予执行权。architecture/harnesswork/key-designs/evidence-handoff.md L5–7、L22–35 仍为未实施草案。采纳从权威位置核对身份、分离产物可读性与交付判断的思路。未发现可直接采用的“同一失败检查、单文件替换、同检查复测”判定协议。该约束来自 Rust 修复路径，不推广到 Python 其他方法。

## Rust 已有契约与待证问题

以下位置固定在 `1ea8fcbeedc01813feb72a44d4d81d6a544acf68`。按 git archive 取旧树，排除本地在途修改。docs/design/production/02-coding.md 要求真实失败、实际净修改、同一版本复测通过及正常结束。授权不得因重开恢复。写入会话的是受信适配器，模型、客户端、插件和命令输出无此权力。

1. F03。src/hosting/isolation.rs L23–36 先排除部分无法执行的程序。src/hosting/isolation/process.rs L278–317 拒绝若干监督异常、无树及未确认执行的 126、127，L172–185 的退出分类仍把非成功退出统一成 Failed。src/production/coding.rs L311–345 接受 Failed 并写入 passed=false，L149–160 允许其形成基线。单看结果缺失启动依据，无法区分程序受信退出、信号、启动器自身退出。旧环境中具体故障分类要靠实际记录，不能根据该分支预言所有缺程序都产生基线。
2. F08。src/hosting/workspace.rs L461–543 先核对并写入，再返回目标前后摘要和预览。Coding L285–310 重新取整组指纹为 output。L162–195 依赖这一值比对复测和当前版本。外部改动若进入这次扫描，仍可能满足相等关系。下列受控实验证实旧公开路径能够把他人后续修改计入 Verified。指纹含目录身份、授权、命令、元数据和内容，独立副本不能直接比 inode。
3. 来源。Coding L26–44 的信封没有独立工作、调用或执行位置。L122–184 按最近 Begin 清空，在 Result 中读取 JSON。src/harness/session.rs L201–302 另管调用与审批顺序。受信写者若给合法调用错配其他工作结果，单看信封无法排除。用错配注入检验投影边界，不能据此宣称存在客户端写入权限或真实调度故障。
4. 分工。[W-03](../../reviews/hosting/write-proof.md) HOST08-D5 与 W-04（`docs/reviews/hosting/command-start.md`） HOST10-D3 仍待外评。受信替身只能提出消费要求。H-07（`docs/remediation/03-harness.md`） 还需证明来源连续、持久重建和独立复核。C-05、C-06、C-07 和跨端验收不得沿用本原型的结果。

## F08 已在受限旧公开路径复现

2026-12-26 UTC，Linux x86_64，rustc 1.100.1。独立归档 `R2/CP02-D1` 中的 race 示例使用以上提交的完整旧库。仅在示例自己的临时目录测试。受信宿主创建工作区和会话，以 `call_key`、`inspect`、`Session::apply` 记录调用和人工预设的批准。逐项检查权限，经 `Coding::perform` 运行检查、写入和复测，原样记录结果。宿主均提交正常结束，使用 `Coding::work` 读取投影，丢弃会话句柄、从磁盘重开并比对整个 Work。无手工更改检查结果、写回执、库源码或会话文件。

每次都在独立目录设 b 为 old、只读 z 为 new。固定命令 `/usr/bin/cmp b z` 先真实失败并产生差异诊断。只批准将 b 完整替换为 almost。核对实际写入前后摘要分别是 old 和 almost 的 SHA-256。另一个线程在 b 的 inode 已改变且确认读到 almost 后才干预。另有一个只读 256 KiB 输入 a，按名字排序先被采样以延长观察窗口。所有行的写入 output 均等于干预结束后的现场指纹。

| 单次实测条件 | 复测 b 与 z | 真实复测 | 旧 Work 和重开结果 |
| --- | --- | --- | --- |
| 对照，只应用获批差异 | almost 与 new | 失败 | Changed |
| 外部替换目标 b | new 与 new | 通过 | Verified，错误归因 |
| 外部替换另一输入 z | almost 与 almost | 通过 | Verified，错误归因 |

这是一次可达性复现。干预可能发生在替换完成至后读结束间，不能由此推定锁释放时刻、发生概率或任意机器必现。这里的只读限制约束 Coding，外部线程代表本地非协作写者。未跑真实模型、完整 Agent 驱动、普通仓库、多用户或跨进程恢复。该结果只证明旧契约缺口，尚未修复或验收。原型与旧库分开运行。

首次在沙箱内调用真实命令得到 Isolation，未形成基线，程序退出 1。经授权在宿主上以相同制品、相同旧版 bwrap 隔离重验，退出 0 表示反例断言命中。另用不存在的程序核对旧版公开入口，得到 Isolation，无失败基线。更早两组注入后读的探针仅说明受信写者错配时的投影行为，不作为上表的真实竞态依据。

| 原件，相对 CP02-D1，旧库位于 old、race 同路径 | SHA-256 |
| --- | --- |
| old/src/production/coding.rs | `e6c1b7cdbb49f2a60bf4184ba588709c8d052ca712071a1b5f79084a9c07d282` |
| old/src/hosting/workspace.rs | `ec756d9bb2e6c566c943955aad69062a8556643cb7d9b5c94c493b59a5ba6ec5` |
| old/src/harness/session.rs | `3e9da0a4bf7ca5f4584460b423524aae97622a9f8bd21bae1ce1420e4cd608ae` |
| race/examples/race.rs | `6b4793f31195531811374c3a2b91e4efc83ffd167aa6e0a8908c29bfe2ac6d81` |
| runs/race/log.txt | `bc63fabbd1046f239e1e8021a5d8b222fefc764a1a9f73d70193c848264434ed` |
| runs/race/host.log | `4adc3fccd59b0bf39dc72c9f7f2779a8dc2947a0db99f634b0561e750c77a39c` |

另以 `/usr/bin/sh rule` 固定命令核实脚本变化。只读 rule 起初是 `cmp b z`。两次获批修改均只将 b 从 old 改为 almost，z 始终为 new。仅应用差异的对照仍失败，状态 Changed。外部写者观察到 b 已安装后仅把 rule 改为 `cmp b b`，真实复测通过，旧投影及重开均 Verified。沙箱内仍返回 Isolation，获准宿主复验时沿用原 bwrap，回执未改。

| 脚本组原件 | SHA-256 |
| --- | --- |
| script/examples/script.rs | `d6b6c9d8a910d07bb4224760591c8273835194c6401dafa41209cdd2b4da8b7d` |
| runs/script/log.txt | `d847fd7f06836b79a00bc2fd0a613cb60373f157bd95c79044c3965ed77e38e8` |
| runs/script/host.log | `99d1069fb2e539c36f595c0e1226e714e896b817d40e25fe6d1059b5a9e9ead5` |

`replay/tests/comparison.rs` 另读取两份宿主实测原件，在隔离接口中映射五组状态。启动依据未知时全部阻止核验。假设执行者补足受信凭据，两个对照仍因复测失败被拒，三次干预均因写后过期被拒。这一步的执行身份、版本、具体退出码和替换证明为模拟值，不能据此给旧运行增加证明。

## 停止后没有下一条记录

CP02-D1 的 `Repair` 和 `Step` 要求三次调用都有决定和结果位置。即使 complete 为假或改用 Denied 也无法省略这些字段。旧树 src/harness/session.rs L205–310 中，提议后可以拒绝或终止，拒绝无 Result，执行中断可以直接转未决，写入后也可以在复测调用前结束。真实前缀可能只有 Begin、只有提议、只有拒绝、获批后失联、写入已提交但用户取消。消费者不能凭空填入下一项结果来解释上一项。D1 还把拒绝作为无来源的状态值，无法检查它是否与原提议匹配。

D2 因而区分迄今完整的短记录和资料损坏。前者缺少下一步是事实，后者不可据此推断尚未授权。原始运行和错误投影仍以 CP02-D1 原件为准。D2 只新增独立输入形状、归属和停止语义试验。修订依据仍为上列版本，没有查阅其他 Python 资料。

### D2 复核

在 CP02-D2/original 中直接编译 D1 原库。保留前两步、写后停止和 complete=false，省略尚不存在的 retest，编译以 E0063 拒绝。见 original/consumer/examples/no_result.rs 和 runs/red/log.txt。

另在 1ea8fcbee 导出的库旁接入 D2 试验 SDK，三个临时会话均由公开 `Session::open`、`apply`、`since` 和 `state` 驱动。运行 session/examples/session_prefix.rs，结果在 runs/session/verified.log。共九次查询，每次使用当时已有的位置。第五条是检查结果，尚未提出写入。第七条有提议而无决定。三条路径的最终记录如下。

| 最后一条 | 旧 Session 状态 | D2 的写入说明 |
| --- | --- | --- |
| 第 8 条拒绝，无 Result | Running | Denied |
| 第 8 条批准，第 9 条 Interrupt | Unresolved | Unknown，需核实 |
| 第 9 条写入结果，第 10 条取消结束，无复测 | Idle | Written，缺复测且已取消 |

会话真实落账，调用、提议和决定的位置真实可达。工作编号、方法、计划标记和执行凭据由受信夹具供给，未重新执行检查或目标替换。此次只证明对短记录的表达能力，不能推断生产适配或重启恢复已成立。D1 的两组对照和三种干预保持原结论，直接复用冻结实测原件。

## 矛盾前缀不能证明没有写入

D2 以三段位置的有效性推断未授权和拒绝，执行收据来源和结束记录另查。若基线收据属于其他工作、取消记录早于提议或决定、终止位置和决定重合，仍可能出现 Denied 或 NotApproved。旧树 src/harness/session.rs L243–309 对拒绝、已执行、中断和结束有不同转换。单一 Begin 内已经结束的记录不可能再出现有效决定。即使不产生 Verified，错误提示仍可能使人跳过核实而重做。

旧版 Coding L266–281 和 workspace.rs L461–500 的写前取消或冲突也不同于审批拒绝。只有执行方能说明是否实际替换。仅凭用户取消、失败文字或重新扫描没有变化，都不足以确认未提交。D3 另试验受信执行方给出独立未提交凭据的情形，不推定 W-03 已支持此协议。

### D3 复核

同一份 consumer/tests/conflicts.rs（SHA-256 为 `8496812c858b894821b87cb50485dd0e9ad2fc0a3f681fe3589551b3650fa3d1`）分别链接 D2 原 SDK 和 D3。仅使用受信模拟输入，刻意组合的冲突不冒充会话能真实生成的事件。见 CP02-D3 的 runs/prior/log.txt 和 runs/conflicts/log.txt。

| 输入 | D2 | D3 |
| --- | --- | --- |
| 基线结果 5，未请求写入，基线收据来自其他工作，取消 6 | 已报基线来源错误，却仍为 NotApproved、Cancelled | Unknown，基线来源错误，无可信结束 |
| 写入提议 7，取消同位 | NotApproved，待决定 | Unknown，结束次序错误 |
| 写入拒绝 8，取消 6 | Denied，原因仍指拒绝 | Unknown，结束次序错误 |
| 已有可单独归属的写入结果 9，取消同位 | Written，原因指未复测 | Written，结束次序错误 |

旧版三项测试中两项失败，覆盖未请求、提议、拒绝的 24 组冲突以及单独归属的写入。六组结束缺席或合法较晚的对照原已成立。D3 三项都通过。新增写前取消、冲突与缺失凭据的对照也通过，仅证实在受信执行方能够提供这类收据时如何消费。D3 再用原 Session 独立落账并查询九次，三条合法路径的终态和写入说明与 D2 一致，见 runs/session/log.txt。没有重新跑 D1 的工具执行和竞态。

## 结束类型必须符合实际会话

旧提交 src/harness/session.rs L205–336 的 Assistant 可排入多个调用。Propose 必须命中队首，决定前该项仍在队中。拒绝或 Result 弹出一项，余项可能仍在队里。批准后进入 Executing，只有对应 Result 或 Interrupt 能直接迁出。只有 Running 与 Pending 接受 Finish，且成功必须队列为空。Interrupt 在 Running 或 Pending 后进入 Idle，在 Executing 后进入 Unresolved。Note 或 Settled 是后续核实的单独事实，不能凭空合成原 Result，也不能把 Interrupt 改作普通结束。

D3 只比较作用域和结束位置，未保留末项状态，因而对写提议 7 后的成功结束 8 和写批准 8 后无结果的成功结束 9 都会转述成功。即使有结果或拒绝，后续仍排队时也不允许成功。三处环节都受此约束。此问题涉及停止解释及恢复操作，未由此证实 D3 将上述短记录判为 Verified。

### D4 复核

18 种停止位置与 5 种结束情况组合，D3 在 90 格中错报 12 格。基线、写入、复测各有提议仍在等待却成功结束 1 格，批准后尚无结果却成功、失败或取消结束 3 格。D4 先验原状态能否这样结束，矛盾时不再宣称未批准、已拒绝或会话已成功。能单独归属的已写事实照常提示。

在 1ea8fcbee 的 Session 上另加有无其他排队调用这一维。180 次对照中 36 次结束被拒绝，查询、合法结束和矛盾判定均与冻结期望相符。另对三种结果分别改变失败位或正文，6 次不允许签收。实际日志由会话 API 生成，操作身份与执行效果由试验夹具提供。适配器仅识别固定的调用顺序和结果，未解析任意会话。试验不能关闭 F08。
