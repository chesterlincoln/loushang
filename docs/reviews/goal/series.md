# GO02 · 目标跨批推进评审

[现状](../../baseline/goal/series.md) · [黑盒契约](../../proposals/goal-series.md)

## GO02-D1 设计轮

2026-12-26 09:25 UTC。证据根下 `R2/GO02-D1/`。主仓 rust/main 基准 `0ab05fbf668b36663f141197c18ae94b7b1fb582`。已按提交、工作树和隔离副本核实 21 个原始依赖。原型对四份已有文件的差异见 changes.txt，原型全文、既有契约测试、两批新示例、基线和提案、依赖设计及运行结果随卷。35 个正文块均已从卷内回读并逐字节比较。

作者 Codex 已自评，待两位不继承对话的独立 Codex 评审及集成核验。未调用 DeepSeek 或 Kimi。未通过设计前不做正式实现。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `4aa1a181304f76830f7da1364d7288c872763b8e1e491a8dbc9462dae724b491` |
| `files.sha256` | `4ade91e4be7e5e20f4a593bda072c4d937b6b819674c98ceba749a6a615aa231` |
| `self.md` | `2f134aeeb73a4cb5d1da738eb9d5226c09fe2a274992fda5c876aed567e142f1` |
| `scope.txt` | `eccb1e5d254c10e4b4eedbfccb87b51f46baa243358052a397425dbe581c9267` |
| `docs/baseline/goal/series.md` | `a0dbd61fd075dd22a9a350d18b4e5310e20b041bdad641cc1da251c4938bf558` |
| `docs/proposals/goal-series.md` | `4ce9ffe4bf1177f90d7b696f32be5a798679dde15602ec549a9a13e48e9d9917` |
| `base.sha256` | `ce16e59e45c1558f42a9bbdd8c6b0053609307dd0a2aa6bf719b4300ebd276bb` |
| `changes.txt` | `d622bedb305feb8940880fd262ae4cf942ece8ad23e590ee86bdd05b98cea088` |
| `prototype/src/harnesswork/goal/series.rs` | `73c9ac6e2827ba3d9cc4d2e2a38f2c0ee031a0d73fa3fcec4ff9b77dad0e6fd0` |
| `prototype/tests/goal_series.rs` | `0960ba3a8326f179082fbd9e4a7297e297d401189ab0ddb14c2fff4bb2a9d5ee` |
| `prototype/examples/goal_series.rs` | `36e88829f22b514463d35c7d35fb2cfb75b0ee1e0e26379b0becd797a93adcc1` |
| `results.txt` | `d4b4b63933566ab1e5ce5cb4f5f4ad58f6e0fc0294d800dde8de67fce7b0d0c5` |

### Codex 作者自评

- 产品经理。用户暂停下一批并修订要求，旧工作仍可收尾。真实拒绝依据进入下一批，换方法并再次人工确认。目标不因第二批通过自动完成。
- 架构师与 API 设计者。复用 GO01 与 HW03。受理后立即启用，失败隔离。真实授权、调整是否实质有效、会话排他和原始依据由产品保管。
- 资深 Rust 工程师。固定原账本和证据实例，同命令精确重取不再次受理或计数，保留激活与核实终局所需空间。正式实现应减少重复快照、缩小账本内部可见度并验证索引一致性。
- 测试工程师。落实 HW03 的启用失败、多个限额同时满、拒绝后产物换代及补证责任建议。独立工程初次 Clippy 提示枚举分支过大，改用装箱输入；示例编译初次误消费迭代器，已修正。离线格式、检查、Clippy、79 项测试（新增 10 项）、示例及额外 30 次连续运行通过。
- 外部使用者。保留宿主、原操作和交接位置，补证后继续核实。示例的固定身份和预留只证明本地受信装配路径。正式例应拆开装配与日常调用。真实执行、跨进程接管、目标交付、调用预算仍待另验。未做主仓代码修改和全局回归。

作者建议送独评，本轮不关闭 P05。

### D1 回执、分歧及裁决

同版请求摘要 `4aa1a181304f76830f7da1364d7288c872763b8e1e491a8dbc9462dae724b491`。时间为 2026-12-26 UTC。集成自评时间按原件写入时间。两名新独评各自按五视角通读 7756 行，核对 35 个正文块，无中断。两方均未重跑 Cargo，A 另逆向复核 21 个基准文件。

| 身份与时间 | 结果 | 原件 SHA-256 |
| --- | --- | --- |
| 集成 Codex 09:25:32 | 初评通过，复现中断后改判阻断 | integration-review.md `1294cc41d8c545f846f476c59ae780d214933d55e0401525ca63a4e6f95c951d` |
| Codex 独评 A /root/series_git_a 09:27:03–09:28:39 | 未通过，A1、A2 阻断 | agent-a.md `3d7d2a2de069f4993521c96cd57c8aef6c245835833a1ae8bdc85a916966c476` |
| Codex 独评 B /root/series_git_b 09:29:02–09:30:47 | 在常规 Result 路径下通过，同时识别两项风险 | agent-b.md `1647cb878579c1fa0556670008ebf846e524aad4692869edb40200d1c5bd21d7` |

**D1 未通过，停止进入正式实现。** 我在自评中按常规错误路径判断，遗漏了受理后回调展开以及原断言与契约不符。复核后采纳 A 的阻断判断。B 指出 panic 超出常规返回范围，但可在同一进程捕获展开后继续操作原对象。实际已经受理却未登记责任和额度，属于核心场景违约。

1. A1。仅改原用例的异账本断言为 Foreign，D1 返回 Stale。须先查账本身份，再查本工作序号，补同名、同序、异实例及原实例旧位置两种反例。
2. A2。集成探针 `R2/GO02-probe` 的 initial.log 首次在测试辅助函数的重复确认处失败。改用原始 apply 后 test.log 证实受理仍在账本，used 为 0、pending 为空，旧版本 Pause 被接受。我在 D2 临时目录用同一补丁独立复现，见 before.txt。须在 Start 前登记隔离和用量，保留同命令查询、重取与原身份核实。
3. 其余建议均采纳。说明 32 是意图上限，128 次变更与预留可先耗尽。补长期隔离规则、输入大小预检、三批历史核实与审批错位。示例分别处理受理拒绝、隔离和启用，保留已封账位置重试 Record，展示批次与变更用量。实际客户端另验。

| 集成复现材料 | SHA-256 |
| --- | --- |
| GO02-probe/initial.log | `5b19863316bf800e6c4bb3d35685ae971b9c18f72453ae207eac7dc2383b7ac4` |
| GO02-probe/change.diff | `815acc6f21658a894e73fcc2fcd47892332a52e77a2a55fd2602c2609d3becff` |
| GO02-probe/test.log | `a46d1b6e74bbf48396e4522a70dc05761ae80b09eee7624e4b59c9d5f5f39833` |

## GO02-D2 修订设计轮

2026-12-26 09:34 UTC。归档 `R2/GO02-D2/`。本轮主仓基准 `4a40c128be92008976300d4be5b1ad18e636d022`，21 个依赖仍与 D1 一致。原卷和原件保留不变。新卷含修订契约、原型、差异、原始消费测试和补丁、复现脚本、前后验证及独立工程实测。41 个块已逐项回读校验。作者自评完成，待集成及两名新独评，本轮尚未通过。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `1da2619643e30f3080e7b2cccc5c60b8510c91bbd6a9ad3bc4d9bdf8cb97cf4b` |
| `files.sha256` | `2f5a04c592e335a7154234fb28df34948b72f8c789db79f5746b12b2ce6e8045` |
| `self.md` | `0d48114f4da01f01dfb5b34262ebf67b869d53a46df6cad4c2022513c1bb5621` |
| `docs/proposals/goal-series.md` | `9f4ce97c0701e51fe6cf03d277d4676a9ab443bd815bed9f9fd8905f25ecb36d` |
| `changes.txt` | `da5ecea5e845878f1e50c53594aa447dacef3ab87b401239e03b2e458e92d712` |
| `revision.txt` | `97efda8ec0a07dd506f5e723bc78ea93e27fe870729fb2dc5ca8c84e197ac157` |
| `regression/goal_series.rs` | `0960ba3a8326f179082fbd9e4a7297e297d401189ab0ddb14c2fff4bb2a9d5ee` |
| `interrupt.diff` | `815acc6f21658a894e73fcc2fcd47892332a52e77a2a55fd2602c2609d3becff` |
| `replay.py` | `8d03763cd154b7f9a82be325700a3f78f49016760111ffff7f92e76e3f34214e` |
| `before.txt` | `f2aa4b93b8ee3013f738dfdadf438eebb92e361e34f3b2e3f910ffa34ef7edc6` |
| `after.txt` | `ac15d88dfafa4a5f55f8c41d697a7c5930d6e5c1766a7036ad1249c3fa27b459` |
| `results.txt` | `a64b2a756267abb5b591446958dc868a597dab43c3dc1cd4b71199ed85c8ca84` |
| `prototype/src/harnesswork/goal/series.rs` | `04396a79b60e11ed62a19a63e1a5763b5ff1e808c0d7a3bef85045fbac74321b` |
| `prototype/tests/goal_series.rs` | `79118a30bebc5e1b55061b2408b35259fdf923c278cc7c25740dd5282acb883a` |
| `prototype/examples/goal_series.rs` | `bc8794736c8e3d2ec595588056cdaea4185c2436943d780f8da0a9f302e9fd54` |

### 修正、复验与作者自评

- 产品经理。回调中断后保留原归属与额度。展示目标变更容量和累计批次，实测 31 批结清后第 32 批可在分配前受 Capacity 限制。
- 架构师与 API 设计者。A1 按原实例、工作、位置顺序核对。相同工作同序号的异账本回执返回 Foreign，原工作旧位置返回 Stale，均未改写历史。原身份无法再次取得 Ready 时长期隔离。
- 资深 Rust 工程师。A2 先写入受理版本、命令、额度和默认隔离，才调用 Start。展开后 used 为 1、pending 仍在，旧确认版本被拒。原测试探针中 Pause 读取的是中断后的当前版本，成功后仍保留原工作。原命令重取不再次启用。显式核实时检查原绑定、原受理操作号与账本唯一位置，二次中断仍可查询。补充策略回调前输入限长。
- 测试工程师。两项原反例 D1 失败，按同一脚本在 D2 通过。补第三批前仅篡改第一批报告和审批依据错位测试。独立 fmt、check、Clippy、85 项测试（GO02 为 16 项）及示例与额外 30 次运行通过。
- 外部使用者。示例按原命令区分拒绝、隔离和启用。已封账后原库暂缺时，仅重试 Record。保留同一宿主的前提和边界已写入契约。未验证真实模型、会话排他、进程崩溃和目标交付。

作者判断两项阻断修正可送独立复审。不以局部实测替代三方结论。

### D2 回执与决定

已逐项核实 D2 原卷及 41 个材料块。日期 2026-12-26 UTC，集成自评采用文件写入时间。两位新独评各自通读同版 9169 行，复核 41 个正文块及 21 个依赖，未另跑工程。A 补读首次显示截断的 166–257 行并复查 251–270；B 辅助还原脚本首次转义有误，更正后核对成功。均未留下未读或未核验项。

| 评审身份与时间 | 结果与主要依据 | 归档 SHA-256 |
| --- | --- | --- |
| 集成 Codex 09:35:02 | 通过。先记受理再启用，回调中断仍保留责任，身份与旧位置分别处理 | integration-review.md `669ecfece3aaf23148bd807080005e6e16f5b8f7232ea1077de18002fd17901b` |
| Codex 独评 A /root/inputs_release_a 09:36:05–09:37:10 | 五视角通过。异账本、原终局及原报告的核实、额度保留及中断重取可信 | agent-a.md `4cb4a85724a32b69bb826110b38a163855c4ab5f2840b9349dd2f3948bfc81fc` |
| Codex 独评 B /root/inputs_release_b 09:36:24–09:37:28 | 五视角通过。跨批事实、连续记录、启用隔离和明确恢复成立 | agent-b.md `7a4d65beb3e772f03abccd3ec44a01168341dcd416f2df3ee3005494e8539f4e` |

D2 设计轮通过，原 D1 两项阻断关闭，允许按本版契约进入正式实现。保留三方提出的进程内原对象和可信宿主边界。采纳两位关于产品封装、私有账本字段、近限额重查与大路线、缺证后修订、两种容量同时耗尽、启用隔离独立示例的建议。文档明确原要求与当前要求、两种上限和永久隔离的区别。真实客户端呈现和跨进程恢复仍留在对应节点。

## GO02-I1 实现轮

2026-12-26 09:44 UTC。主仓 rust/main 验证基准 `4e3d4785c55113abd0c94eb61b81f33b808e92ea`。[正式设计与使用说明](../../design/harnesswork/05-series.md)。原件与验证在证据根 `R2/GO02-I1/`。工作、方法、测试及所列示例已在主仓与独立工程逐文件比对。送审卷 55 个正文块已回读，内联字节和清单相符。下表保留作者自评完成时的送审版本，独评回执与补验见本节末尾。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `2017b46d5d23d94a673d2f09cc47f0573e6a6220634408bd708256b8f55685b4` |
| `files.sha256` | `54288801cf2da637b31fcb1087a9b3995711112491b0055a55ef8ebdc4448535` |
| `self.md` | `e022773b8549eb184a72c7c40f3b840638f1b49010b010630d0785634d01cc44` |
| `docs/design/harnesswork/05-series.md` | `1da38e81532752d8e57948297f13a28927a9ddd23287124b2f9ffde9573e5a44` |
| `changes.txt` | `cd434150df5179755e7e90aa1be06764d4761ba3c7d54bb96530a7c5fb0d43a0` |
| `consumer.diff` | `46e0e68fea2d08f2f21bb92e08c1cdf02507026b6692617a10707579eec709cf` |
| `main.txt` | `2dbb44f4ac5576fe18abf6baef6fea271e3cdb824948802341d7466f32bdb602` |
| `independent.txt` | `39377bb7db7c4cd1fc41ee34b93227809dc431f4b397f58a79f1e01a2747a13d` |
| `load.txt` | `389b9594197c6013b114061ee30d05e6c0f61b9eb33ab7ccc7f0486a64a29a80` |
| `replay.py` | `84d94273dfcb597c9b9751591145631ae19b70a079b93cae2ce9feda06226bc0` |
| `before.txt` | `5a344a98820d03b9aac276e4a3c35f9ba88ac179026c621e5b743a557490cfc8` |
| `after.txt` | `3c27de99e642a8974fa71d37fb274dc9a22a915df5df07b1480d1556bd33bb37` |
| `faults.py` | `4b0844bd5522e250c4282ffa1bdccc4ea72770ad5adc0d6c1727297a8c5a8173` |
| `faults.txt` | `69ff3cd7c5ca7983dc0f65db341c88d7ea0d4cdfeea946cd250b00e9771d0af6` |
| `src/harnesswork/goal.rs` | `34892d551dc52ed49dcac9f6e991f8daf0bae8b915fe4769f10fb1ca29536cda` |
| `src/harnesswork/goal/admission.rs` | `caf244e571908834be2327b8a88d8d535194a936385a2d0fc25553acb4149010` |
| `src/harnesswork/goal/changes.rs` | `a83b706db40e10e14cfbe1c79314bd3ef3bf02e8671cdbfa5e95903e9cb8cab8` |
| `src/harnesswork/goal/series.rs` | `d1e419a68aef1e710aaf25c5f51cf1cf8532fcf8b2eb735e00ce827217aa5294` |
| `src/harnesswork/goal/series/admission.rs` | `b7f4c147249fed5c6df223a68e102bb76a6921c01df6eb44d74cf650cceb0003` |
| `src/harnesswork/goal/series/evidence.rs` | `e0eba06540f9cd081eb0c12f1e81085ae4c039d73f4ef16d31cb3f7603c25c67` |
| `src/harnesswork/goal/series/tests.rs` | `dfd1c1d2d15565e57b3d01805dcb5d34a6fd21a554d99afba8b7b4d9669afdab` |
| `src/harnesswork/ledger.rs` | `fa2e10d5178c142ea4452fa45f8c6d5998acc05b6c96b08baea04a29c27146e5` |
| `src/harnesswork/ledger/attempts.rs` | `57acb13fc5017b90b1d121fc993195763c1f824371ffceb0f9a9667117e2d80b` |
| `tests/goal_series.rs` | `42b4431ac245b35f78fce815002f8cdbdcdd72f3d9d40bf65f073472f6c5c037` |
| `examples/goal_series.rs` | `bc8794736c8e3d2ec595588056cdaea4185c2436943d780f8da0a9f302e9fd54` |
| `examples/goal_activate.rs` | `c824ce871071f8ee15148563e76bc6e0561909a3ca84061e1935b280534aa8b2` |

### 作者自评与 D2 意见落实

- 产品经理。旧要求与当前要求、单工作和目标交付分别保留。批次余额不能抵扣变更预留。补证期间修订后，按新目标版本登记旧工作终局，结果仍归原修订。
- 架构与 API。账本字段保持私有，仅增模块内原身份和历史报告核实函数。受理与启用按原顺序隔离，未经核实不能继续。原宿主封装、长期隔离和真实权限责任已写入正式说明。
- 资深 Rust 工程师。内部测试核对中断后两条有序历史、用量和共享要求引用。31 批每批 128 次尝试、128 个来源、双步骤长摘要，准备和分配时累计 119040 次原报告读取，精确重取不重新取证。三次独立测试二进制运行整体耗时 1.85–3.01 秒，进程峰值 36840–37012 KiB。不能推断线上性能。
- 测试工程师。主仓定向 88 项、独立 89 项测试和各 5 个示例均通过，格式、check、Clippy 及独立 Rustdoc 通过。原样复跑 D2 的 16 项公开测试和示例。D1 两项原反例在旧版失败、正式版通过。另测 16903 条工作记录和目标第 128 次变更叠加，缺证后只登记一次。四项临时故障副本分别触发失败并在还原后通过。
- 外部使用者。保留原两批示例，新增 goal_activate，区分重取、显式激活、尚未执行和已取消。示例是受信进程内合成样本，真实授权、跨进程恢复、目标交付与在线模型待另验。并行期间未跑主仓全工作区回归。

### I1 回执与裁决

**实现轮通过。** 2026-12-26，Codex 先自评，再由两名未继承对话的新 Codex agent 分别完成五视角独评，均明确通过。未调用 DeepSeek 或 Kimi。限于同一进程、原受信宿主独占的新建目标多批推进。真实装配、跨进程恢复与目标交付仍需另验。

| 身份与时间（UTC） | 原件 | SHA-256 |
| --- | --- | --- |
| Codex 集成自评 `/root`，09:45 | `integration-review.md` | `51968292def43e5f169a895f6f53e0ef83592b98e9c1020906b6f0e2ca58a7a2` |
| Codex 独评 A `/root/goal_impl_a`，09:45:48–09:47:27 | `agent-a.md` | `108f98f73216b7c8f4a93bf74f576090c538683bf044561f829d74f705f72315` |
| Codex 独评 B `/root/release_goal_b`，09:46:24–09:47:32 | `agent-b.md` | `632e0dda8d36ee0ba2ff450eb54316ce5ce666036b0ae117dc8e84d22ea6704c` |

三份回执对应上表同一 `request.txt`。两名独评各核对 426097 字节、10922 行及首尾词 `GO02-I1-清风-38` 和 `GO02-I1-云川-72`，55/55 块一致。逆向核对基准 21/21、D2 原 16 项测试摘要 `79118a30bebc5e1b55061b2408b35259fdf923c278cc7c25740dd5282acb883a` 及原示例一致。A 无中断。B 读取 3177–4474 行时显示截断 412 tokens，补读 3770–3865 行覆盖遗漏。两人均按卷内验证资料判断，未自行重跑。

- 集成自评核实先登记隔离与额度再调用启用回调，原工作可追查，工作收尾与目标交付分开。A、B 均认可原修订归属、显式启用、回查原报告和预留收尾位置，无阻断分歧。
- 采纳 A 的准备前余量提示和 B 的两代要求并列呈现，文档同时提示人工确认前核算两项额度。采纳双方对历史 started 的澄清，补测显式启用后查旧命令、拒绝重复启用和跨批追查原终局。
- 接受双方对宿主写入口的约束。真实产品装配时验证普通调用者和旧身份均不能绕过 pending，保留同一宿主排他持有账本的前提。此节点只有受信合成宿主，不能据此宣称实际授权已验。
- 保留每次核实原报告的语义。采纳 A 的独占段外准备材料及提前筛查不可执行路线建议，按两方意见补测大候选。B 建议共享不可变大字段，列为后续工程优化。须另验历史不变、精确重取和新旧峰值差异，本次未改已审代码。
- 采纳 A 的额度与非法审批标识反例、B 的末格 Record 单点变异。I1 原全局容量变异在 Assign 即失败，隔离变异只证实错误分类退化，底层仍以 Stale 拒绝。以下补验单独核实末格登记。

### I1 后的隔离补验

2026-12-26 09:50:30–09:50:39 UTC。证据根 `R2/GO02-supplement/`。按 I1 清单核对 55 项，另建临时工程复制 23 项输入。主仓工作与方法源码、所列测试及示例 31 项与原卷一致。补验只在临时副本拼接附加测试或注入故障。首次通过后改进命令参数的路径脱敏，完整重跑并留存后一次结果。

1. 每个进程同一目标连续 Prepare 128 次，每次精确重取，新号第 129 次为 Capacity，批次用量仍为零。每条路线 128 个来源，每步两段各 2048 字节。两步与 128 步各运行三个独立测试进程，峰值 RSS 分别为 18948–19204 KiB 和 290092–290216 KiB。后者耗时 1.80–1.87 秒，候选、变更、命令、批准四处任务正文共 268435456 字节。包含夹具、断言和重取，排除编译。只测准备，128 步不属可分配路线。
2. 仅在目标下一序号为 128 时让 Record 多预留一格。原版两项通过，变异版均退出 101。原 `tests/goal_series.rs` 第 514 行直接登记误报 Capacity，第 868 行双账本边界的缺证被 Capacity 掩盖。还原并逐文件核对后两项再通过。
3. 额度 0 和 33 均为 Invalid。空审批标识触发 Changed，无登记、无受理、无扣额，修正后只消耗一次。另验 Busy 后 Activate 成功，历史 Assign 的 started 仍空，当前同一受理已有序号 1。重复 Activate 被 Phase 拒绝，Record 后转入下一批仍可定位原终局。

| 补验或文档 | SHA-256 |
| --- | --- |
| `files.sha256`（含脚本、附加测试、输入清单、差异和日志） | `694c67ce3f0ab35f5253fc8ec4c182c7c9c46eeb41c80eba25fa870fae932c3b` |
| `results.txt` | `be1ecfaa2048b88fea4f06b082225489fb8be83d41c6b9c5a4a3a19856717de7` |
| `mutation.txt` | `1be078961d334bdd8357530a4ff0e85ef0dfe0523947816716543768201661cc` |
| `05-series.diff` | `ebb0a283978f36143e8b2107c2c2a19aef84c684d1720f7d3471ddd80be6cbd5` |
| 澄清后的 `docs/design/harnesswork/05-series.md` | `7f397bebea8dc31d1c3d1b43cc8329baa72dd719a3aae830b007e4a376df40d9` |
