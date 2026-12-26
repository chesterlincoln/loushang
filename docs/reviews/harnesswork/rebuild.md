# HW04 · 工作历史只读重建评审

[现状](../../baseline/harnesswork/rebuild.md) · [提案](../../proposals/work-rebuild.md) · [前序工作控制](lifecycle.md)

## HW04-D1 黑盒设计

2026-12-26 10:01 UTC。基准 rust/main `bfef7650a7fc77950061a055e3c6d264e8da15cb`。证据根 `R2/HW04-D1/`。送审时仅完成 Codex 作者自评。未调用 DeepSeek、Kimi，当时未在主仓实现。回执与决定见本节末尾。

送审卷 272918 字节、6570 行，首尾词 `HW04-D1-岚山-14` 和 `HW04-D1-星河-62`。41 个正文块逐字核对。独立工程覆盖方法和工作模块，反向还原两份既有源码的增量后，原始 19/19 份源码与指定提交及当时主仓一致。依赖版本、工程入口、附属文件与校验值均在 files.sha256 和卷内。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `77af9c645ffd2c81fd0b867ec9c21f4d5f3c1fc8dee3c394b68a90409275a3b8` |
| `files.sha256` | `a64a0dca4a55fedbebf8c99ee15f74d5f1c63555db3c13f3c5e5af071ead90de` |
| `self.md` | `dbbdaf2346db125d6bf56e08c64fd65851d6699492ae244793f8eef02c324901` |
| `scope.txt` | `9a6a850d1922c63303372a4268729e1159381ebe36d695d5200d3690c2c5a023` |
| `docs/baseline/harnesswork/rebuild.md` | `5ffc2bf33f1024654fe6d8381e09baf9a83eefea5689aa86d649e6b811c2399e` |
| `docs/proposals/work-rebuild.md` | `aad91f2027a26824fcd2599ec01ad5e6e76395a347f029b814dc2b6c63204785` |
| `base.sha256` | `fe93f2cb23ff6d75fa4b9414ec18d48ccc9327d75452cadbf5ab3f46c6cd1176` |
| `changes.txt` | `a339f79ac3deb3d2f1f0832f0c3dde63bd2a5d3b66cae9e024d8581bb05f5040` |
| `independent/Cargo.toml` | `c66221404ef61eb6661868c1fa21d84dbc559b4e152e46ce98087bc9d6c547fe` |
| `independent/Cargo.lock` | `98a0200e92ad015e64628b8303bf9a4a38d5f43b81ad56fb9a802f7f098f1f73` |
| `independent/src/harnesswork/rebuild.rs` | `ee58e6f289b7ce7b9bd55c6af5e5ca24f8e9051be0ce74803d60ffb4ca41cea3` |
| `independent/src/harnesswork/rebuild/check.rs` | `b7c59de9fcf225c4f157544e09ed5a7ae42139151856624122851c0b702736f0` |
| `independent/src/harnesswork/rebuild/wire.rs` | `ecfec3a4f1ad14caba96f3e95d688f3e871b476c76082de0224b154efee24f58` |
| `independent/tests/rebuild_support/mod.rs` | `a35cba4c8d0a3c9ad1b7d134035136a295d4518a1e37c7456e8f51865dfc2def` |
| `independent/tests/work_rebuild.rs` | `fe975a7a6f29e6d2f05c6bdfe5bad3f3b9a000e96aeeaaae52175e40e48a7b8a` |
| `independent/examples/work_receipt.rs` | `7e9bb2b6c05c317e7aa38c545b561630be3b94fc04b9ae6d4f5747a27bfd2467` |
| `independent/examples/work_reopen.rs` | `13a5c606eb99b9bd7802e5a504f9592df0894a57637367446ba39fb5fc51b80c` |
| `run.sh` | `80dee1324e7509d8acd2d9693967da1f2d7fca39f41f161f0da7f3f3255ffc38` |
| `results.txt` | `e08c760cf6d2c8e3117a4e82133bd29d0d67ee0758c8afdb0b843f92a90682f1` |

### 原型验证与作者自评

开发中修正了测试借用同一交接回执时的所有权、未使用的辅助函数和 Clippy 生命周期提示。最终于 10:00:13–10:00:23 UTC 在隔离工程离线运行格式、全目标检查、严格 Clippy 与 Rustdoc，8 个既有单测和 13 个新增测试均通过。GO02 的故意中断由测试捕获，结果为通过。两个外部示例实际运行。未修改主仓源码，未跑主仓工作区检查。

- 产品经理。已有交接但未知结果、失败与处置、曾经通过和当前是否可核对分别表达。冷读保持责任，不恢复权限。
- 架构与 API。受信宿主提供独立原标识，核实全历史与原来源。只能读指定截点，无法仅凭单工作帧证明最新或全账未回退。持久写入和追加失败后的确认规则须由后续共享工作机制完成。
- Rust 工程。隔离重演不触达外部执行或原库。16384 条长字段交接在独立计时进程中生成 13350100 字节，含原账本、构造、重开与断言共 4.53 秒，峰值 161164 KiB。随机标识编码长度有小幅波动。正式实现应减少重复分配，并核实连续捕获成本和随机源失败边界。
- 测试工程师。覆盖改尾、截断、相同工作名的异实例、合法摘要下的错序与缺项、错误报告引用、残缺封账、全部报告重读与各类缺证。未验证断电、恶意改写受信目录、真实存储与多写者。
- 外部使用者。短例可核对原受理。库存示例在原写者退出后由宿主独立落盘确认，新进程核实派发在途、输入失败及原件暂缺，分别比对读取前后两处目录的文件名与内容。只采用固定合成合同，原证、应用装配和真实身份仍待产品接入。

### D1 回执与决定

2026-12-26，以下均为 UTC。三方对上表同版 request.txt 明确通过，准予进入本节点实现。两名独立新 Codex agent 均仅阅原卷，实算 272918 字节、6570 行、首尾词与 SHA-256 相同，核对正文 41/41 和原源码 19/19。未自行重跑。未调用 DeepSeek、Kimi。

| 身份与时间 | 回执 | SHA-256 |
| --- | --- | --- |
| Codex 集成自评 `/root`，10:02 | `integration-review.md` | `8519169915c44a7572b9b376d0d6970a75bcf4f8d3e91017ae97f96eb398d846` |
| Codex 独评 A `/root/rebuild_d_a`，10:02:53–10:04:29 | `agent-a.md` | `1511275236f53770115e7f02929fb41d84eb2bf6b230f6b47d43034a96cfec01` |
| Codex 独评 B `/root/rebuild_d_b`，10:02:55–10:04:27 | `agent-b.md` | `3885a90db8a3a70403bb941fd628e8d97a1438595001c46384a38200ab855390` |

A 首次探测清单时误把说明中的标头当分隔，修正后两次核算一致。B 首次读取 51–275 行时显示截断，补读 130–150 行。两者均确认覆盖完整，无未解决的中断。

- 集成自评及两方均确认仅可读取已选历史，不能恢复执行权或证明最新。保留此界限，持久追加与失联确认、真实权限、跨目标重开另验。
- 采纳 A 的派发措辞、截点取样、封账前缀及终局后追加反例。采纳 B 的错误先后说明与历史完成、当前过期并列示例。双方共同建议的输入限长、跨进程文档、极限容量、Series 隔离和减少历史复制纳入实现。
- 保留已审随机标识的无错误返回接口。明确系统随机源可用前提，示例在任何效果前初始化。需要可恢复熵源失败的装配暂不可依赖这一路径。正式版复验旧样本、连续捕获和单独打开、取证成本。

## HW04-I1 实现轮

[正式设计及用法](../../design/harnesswork/06-rebuild.md)。2026-12-26 10:11 UTC，证据根 `R2/HW04-I1/`。主仓验证基准 `5042084d7634b992823548d79a71392931338290`。送审时已完成作者自评。同版回执、补验与决定见本节末尾。

送审卷 519769 字节、13193 行，首尾词 `HW04-I1-石桥-27` 和 `HW04-I1-碧水-83`。73 块按字节与 files.sha256 核对一致，保留 D1 基线、提案和四份原消费者。逆向还原两份既有源码后与原基准 19/19 相符。主仓与独立工程共用 38 份工作及方法源码、测试、示例与旧样本，另记主仓入口、清单和锁。根锁未改，按提交、路径及摘要定位。下表为重点材料，完整清单和工程脚本在原卷。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `7f917a029b1cd4bd3c3b942d8415e928c433c646f932563d49d37e4f8c1df6e1` |
| `files.sha256` | `c3f96cd8f4f5358b7659bef27e3ddb50326306ca198f252521a26e09df9ae2af` |
| `self.md` | `a2395e4b904554f5c62c4c143bf56f4e6773b4c1ddf4ef474ab756a6a0d95137` |
| `main.sha256` | `f9ba00e05e658db84ebfc700ad8f74b0088935023df913fdcc6d631c824a9420` |
| `changes.txt` | `ba137d482272d4086ac98b9e3c3ec0eb938727febef457844a65df9c280f7e21` |
| `docs/design/harnesswork/06-rebuild.md` | `76f5c6823d525639a3c07ca64b6578ef3fb4b91388cc8870a4e130c90ccb535b` |
| `independent/src/harnesswork/mod.rs` | `4841d31c2bc2e72ea85b69068db55caaeed22367ff48b1877af23e7e7ee72370` |
| `independent/src/harnesswork/ledger.rs` | `4cf5f666aa3b3bc8f5a945d4ad07a3e1213436530579be07222179aaa1472396` |
| `independent/src/harnesswork/rebuild.rs` | `274fd4628cf1613ff5b690a773704048c07a6d5a3f249ce66688a384485e74d6` |
| `independent/src/harnesswork/rebuild/check.rs` | `2e8a63bdf1e009ffa680a326311a3ddee6293d17fd3b23c87db66319c45c40b8` |
| `independent/src/harnesswork/rebuild/tests.rs` | `92d202bfd43a5141e9b05a29a8af8c92ca84d3638873be7d83f526e9faf59b24` |
| `independent/src/harnesswork/rebuild/wire.rs` | `7a36929d1c88d0f4388c51741a4bf71298e3a94e8865ad532bca67ba7874bcc3` |
| `independent/src/harnesswork/rebuild/wire/replay.rs` | `0ffed19ac07bb4c9a80f445ee5ed1a83754070f55d0c7f4ebb086cc972269688` |
| `independent/tests/rebuild_support/mod.rs` | `a35cba4c8d0a3c9ad1b7d134035136a295d4518a1e37c7456e8f51865dfc2def` |
| `independent/tests/work_rebuild.rs` | `9c6f194a67e9653775179d60381e41d5fccb03971586f5f973612d695b30a7e2` |
| `independent/tests/work_rebuild_goal.rs` | `f458a137da1fc186666302deb02ba65c9c040a0e7268fa808b5fd2b4f5dafaf8` |
| `independent/examples/work_rebuild_support/mod.rs` | `8a9a2883c8a28ed84caa78f382fde7a4c72801bcf5a1cadbc29b1a912f734ba7` |
| `independent/examples/work_receipt.rs` | `658a51f23326159ed88527b638dd4557223d27165ed47b6a62ae119c66cc1fe4` |
| `independent/examples/work_recheck.rs` | `c18c6a787005aa463c73c3a930bbec1a89ad4aff032ecccf2ccf630f34fa8d14` |
| `independent/examples/work_reopen.rs` | `9a57e8d143321af420f647cb8136961461bcd708a4f5055f68cc4a5a2e8cec92` |
| `independent/examples/work_rebuild_support/completed.v1` | `53b7251f7d99f86e46392bacdfee3b134339a37aa43aeae534a0d1dcfce7107d` |
| `main.txt` | `eb29058c6a45e636335e715362499a64bbb36100b1381b979bc2dc4b7eb41c64` |
| `independent.txt` | `1bbb16268b3e439fe684559959baf5418b2b11c8895e5d0a0015ba1247cf5e36` |
| `original.txt` | `ddb635717c1d68c97a828ca61235819aeef83787f22ca4b51dab54a58adb6ea5` |
| `load.txt` | `d32188cc18141e6a9dc3cbfc34960d32eae57af7561b90e621f3f6b1bc7c738a` |
| `faults.txt` | `14dc906617f57f17b6b195757ef382e30c6fccdbe8a964efbb7d1bca5b77f765` |

### 作者自评与设计意见落实

- 产品经理。修正派发登记措辞，分别说明收到、处置和结果未知。原型 v1 样本重开后能同时看到旧完成和本次材料过期。真实 Series 启用失败只有零号，冷读不能解除原隔离或提交 Record。
- 架构与 API。保留原始随机身份、实例回执、独立标识与只读边界。按文档明确核实取样、错误顺序和追加异常的后续责任。旧位置不代表最新，未覆盖全账、真实控制证书和目标恢复。
- 资深 Rust 工程师。惰性身份初始化需要正常系统熵源，须在效果前准备。移出历史、逐行核对。长字段综合用例单次进程峰值为 128720 KiB，D1 同场景为 161164 KiB。另组共 16903 条、终局帧 5224694 字节，六次累计输出 14724141 字节。独立打开耗时 569 毫秒，进程峰值 36712 KiB。另一进程打开后十次核实读取 1280 份报告，核实耗时 13672 微秒，进程峰值 36764 KiB。均为合成输入、含夹具的单次测试进程，不能推断线上性能。
- 测试工程师。主仓 9 个工作单测、99 个集成测试及 1 个示例限长测试通过。独立工程另有 1 个方法单测。两边格式、检查、严格 Clippy 和三个示例通过，独立工程另验严格 Rustdoc。D1 原样 13 项及两个示例另跑通过。覆盖第 16903 项及超一项、封账前缀、终局后追加、错头优先与旧样本。初次变异显示原用例同时更换两种身份，移除报告账本比较仍可被当前产物的工作错配拦下。新增仅末份报告错账本且不能再查产物的测试后，四次单点故障均命中并在还原后通过，原失败辨别不足已在 faults.txt 重现。
- 外部使用者。无参数例分别演示最短查询、限长读取与原型记录复核，独立进程比较重开前后的文件集合与内容。未跑主仓全工作区、真实产品授权、在线模型、断电与写者接管。原帧同版验证不能外推至 Python 或未来格式。

### I1 回执与决定

**HW04-I1 实现轮通过。** 2026-12-26，以下均为 UTC。Codex 作者自评、集成核实和两名未继承对话的新 Codex agent 的五视角独评均确认本切片无阻断。未调用 DeepSeek、Kimi。结论限 P05.2、J33 中独立受信位置选定的单项工作历史和原依据核对。持久写入、全账及目标恢复、真实授权与执行者接管仍待另验。

| 身份与时间 | HW04-I1 原件 | SHA-256 |
| --- | --- | --- |
| Codex 作者 `/root/method_author`，10:11 | `self.md` | `a2395e4b904554f5c62c4c143bf56f4e6773b4c1ddf4ef474ab756a6a0d95137` |
| Codex 集成自评 `/root`，10:12 | `integration-review.md` | `091f87536811071349b4c4ef7a406c2e312f05393c3c110a380bb485ac83c83d` |
| Codex 独评 A `/root/reduce_rebuild_a`，10:13:23–10:14:59 | `agent-a.md` | `98e60ba46b141f146bb185a052759746310b8eef59936b5620d30f34e097f641` |
| Codex 独评 B `/root/reduce_rebuild_b`，10:13:28–10:14:55 | `agent-b.md` | `5a5847d997055623834f5d74c064dc42873d287ec5208e77793932260efe6252` |

四份记录均对应上表同一 `request.txt`。A、B 各自实算卷摘要、首尾词和 73/73 正文块，通读 1–13193 行，逆向核对源码 19/19、主仓随卷项 40/40、D1 现状和提案、四份原消费者、旧样本及原 Mark。两人均按提交号和清单定位未随卷的主仓锁文件，未查卷外文件或重跑工程。A 合并显示有两处截断，重读 86–229 和 379–400 行补齐，部分源码显示收起了空白与行首缩进。B 无截断。两方均报告无未读部分、未解决的核验失败或评审中断。

- 产品及架构。集成自评和两名独评均确认派发登记、接收、结果及交付应分开呈现，重开无写入授权。采纳后续接入建议，客户端并列展示截点、阶段、尝试及证据覆盖，空查仍待核实。通用工作层须保留追加异常后的不可确认状态，宿主继续管理授权、原库和独立位置，另验整体回退检测。
- Rust 工程。接受 A 的资源提醒，实际宿主应在写者独占段外准备材料，按可用资源限制并发冷读。帧字节上限不能代替堆内存上限。采纳 B 对版本分支的核实建议。首次标识的系统随机源要求已明示，可恢复的失败入口涉及公开语义，留待后续持久接入另审。
- 测试与使用。A 提出的两条行长上限和 B 提出的生产意图更新、陈旧产物回退、缺失原库身份均另做隔离补验。A 指出 [01](../../design/harnesswork/01-ledger.md) 的标准库说明容易被误作当前装配要求。核对工程后确认该句只适用于当时的 HW01，当前独立工作模块使用 uuid、serde、serde_json、sha2，示例另用 tempfile。记录该澄清及 B 对缺身份时优先展示历史的建议，留待对应文档与示例更新。此次保留已审设计、代码和消费者。

### I1 后补验

2026-12-26 10:17:24–10:17:32 UTC。证据根 `R2/HW04-supplement/`。从原卷复制 41 份独立工程输入，补验前后均逐项匹配，I1 原清单 73/73 未变。离线格式、严格 Clippy、四项附加测试和独立观察者实跑通过。

1. 受理与普通事件分别填空格至 131072 和 4096 字节，重算摘要后因非规范编码返回 Corrupt。各多一个字节时分别为 Capacity。未更新原摘要的对照均先报 Corrupt。
2. 匹配摘要的裸 `HW`、`HW0`、`HW1?`、`HW01`、多出回车或非 UTF-8 后缀均为 Unsupported。非 `HW` 开头为 Corrupt。原 `HW1` 帧仍能重开。记录的是当前诊断行为。
3. 已有产出后新生产意图未派发、已派发、失败、取消停止及封账，均按序复核报告，未调用 current 回查旧产物。旧截点仍可核对原版本。两个并行读者打开同一小帧，原工作和序号相同，进程内回执不同。该检查不代表实际并发容量。
4. 原样 work_reopen 在身份文件可读时展示序号 9 的输入失败。移走 original-id 后，原读者返回 NotFound，退出码 1，未显示历史。独立观察者使用同一帧和原写者的确认信息，先显示历史失败，再报告 Evidence(Missing)，仍可查询原终局。各次读取前后文件集合及内容相同。已证实示例的展示局限，未发现库丢失历史或误报通过。

| 补验材料 | SHA-256 |
| --- | --- |
| `files.sha256`（含复现实验脚本、两个附加文件、说明和记录） | `f454ce1206e9e2851c5d19f114ec74a8520ad3724a3c1d17f6cee271f479fd1c` |
| `source.sha256`（按 HW04-I1 目录核对） | `9aafb8c8d2c11de1ca8540e880ab6287e9044d0274024dacb3620d398f0204f1` |
| `results.txt` | `57b45b4b54fa1004d0810056d176da8ee8ca68bff3155c625e013bb059b21db4` |
