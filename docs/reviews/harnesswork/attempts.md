# HW02 · 步骤尝试与独立检查

[现状与范围](../../baseline/harnesswork/attempts.md) · [黑盒提案](../../proposals/work-attempts.md) · [HW01](ledger.md) · [GO01](../goal/planning.md)

## 第一轮 HW02-D1

2026-12-26 05:39 UTC，Codex 模块作者自评通过。两名独立评审均通过，设计轮完成。遵从当前用户指令暂停 DeepSeek 与 Kimi，不计外部模型通过。

证据目录 R2/HW02-D1。上游 lane/gui `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，仅参照架构与交付记录。主工程 rust/main `778bff359de674136fca6f6ebba7a0130f4138bb`，15 份实际源码、测试及示例依赖摘要见 base.sha256。原型扩展 HW01 的部分见 changes.txt。未改主工程源码。送审材料共 30 块，正文反解核对全部通过。self.md 单独归档。

独立原型在 Linux x86_64、Rust 1.100.1 验证格式、冻结依赖全目标检查、严格 Clippy、测试及两个示例。5 个内部、15 个 GO01、14 个 HW01、11 个 HW02 测试共 45 项通过。work_review 与 work_pending 实际运行退出 0。未调用模型或运行上游、主工程。日志已替换本地工程路径。

| 视角 | 自评结论与遗留 |
| --- | --- |
| 产品 | 区分执行失败、明确拒绝、当前通过和产物过期。收尾未核实不能启动新尝试。保留原始失败与修正前依据。 |
| 架构与 API | 原工作单序列，身份取自受理和回执。原材料、真实独立性、权限及全部检查条件由受信产品核实。无终局或工作执行接口。 |
| Rust | 预检与读取不发布中间变更。精确重取不重新执行。实现轮补并发、容量及来源读取异常验证，避免不必要历史扫描。 |
| 测试 | 覆盖历史与当前不一致、借用身份、错材料、失联重取、同一版本新报告、既往生产者自查和第 128 次报告。沿用原三组公开契约。 |
| 使用者 | 示例通过 M01 及 GO01 受理首批，实际比较固定 CSV 样本，明确资料与人的决定为合成。可查看会话来源，不能由此推断交付。 |

主库原始记录桥接、真实执行、取消收尾、持久恢复、多产物与后续批次重规划尚未验证。

### 材料摘要

```text
e07f5e039609526c1291642f4b70831eeb4c8c7a46589a2200f22f75f606b731  request.txt
28bc978d44bd930b8932d360c2ab3dc5dbb2c3d6a5bcacfcbe72f34c921b99c7  files.sha256
15f9709f66616d2089c4d295ba880709702061580b5dfffc852cd48e6bdc8d26  self.md
212986ff6fcecc9e8e0a7be1511d39cd97c7ddc3eeb04400060a91e4e6e07cd9  scope.txt
ed2f88b5cf4be8c2d6c34739837d242d97a12b2c08d59b5f09fc32f5afce69b6  docs/baseline/harnesswork/attempts.md
cfd72dcb27e830ac3be55db36d80b025b11880838c808a27e9fbbf1fe065763a  docs/proposals/work-attempts.md
b656bb223a48c75561e2c5a72299fc0c9960d9b4448998303e1c67475de24f5a  base.sha256
97d1fef937a5c7a5a96d13627a2d359d6b41de785dd9f1281118c63f6ac866b8  changes.txt
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  prototype/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  prototype/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  prototype/src/lib.rs
57361af2bd12eb68782d0579c32a24f9ee8429d0285be223dbf9fef1d63dbd37  prototype/src/harnesswork/mod.rs
45cb6059f5bd1499bb65c7311cbbcfc116f7897267d4b0eba52596bf419f60a9  prototype/src/harnesswork/attempts.rs
2daf922c6610a87fef7e8d05551c0ad1f17ad53cf54938b5113f96b77dcb5dd7  prototype/src/harnesswork/ledger/attempts.rs
fa8d8f4cfe9129101eb08d129cf73d3e3c7eebc828e079b9ac768a0062c0aee1  prototype/src/harnesswork/ledger.rs
1a794461d1e077fb72f0f6dfa452b483b5c1c2fcd7c4494bd882cb45fd489c7b  prototype/src/harnesswork/view.rs
a4950f30bee0c6046001751a4df148b39f80608319c6a80cbf48bcb552fc5d27  prototype/src/harnesswork/ledger/tests.rs
4b5c5b7ffe886c19446e2ae80c972320c5edb544dfc9551bd183478615994362  prototype/src/harnesswork/goal.rs
8141616faf3cca10abf16f5dc79f8221ccbe8a03582640db81f28338dd273e0d  prototype/src/harnesswork/goal/changes.rs
6e3642d63094c9195c97f4edec77c50353a9edb87acc83c9aa08859ff904f60f  prototype/src/harnesswork/goal/admission.rs
3a919083efebeed071d930eab45d4ef2d0986e2efb4747949335dfd7a02ccdd9  prototype/src/harnesswork/goal/tests.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  prototype/src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  prototype/src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  prototype/src/method/graph.rs
88629a32d2bd9e40d9b86467b67d8e66ad5d8607d657985004fabee550675a34  prototype/tests/work_attempts.rs
e0d647d03c630f0b8aaeb37acd0aa504a20baae89d468d46bb5f9607bf8e6cfa  prototype/tests/work_ledger.rs
a12f1a72975b8ce5ea8c3a27fef7c371d8e8bc30366fdbe924db79c7f30db60b  prototype/tests/work_limits.rs
8187720fbe59a6cde769fd11f77c2fec61932ee6eb7cddbbb7fa215cd8ae813c  prototype/tests/goal_planning.rs
a6521ff145d28935e5fdcd355320c2c9f5758b0e39c928573678ab9b49df521c  prototype/examples/work_review.rs
6bfabd7fcdf26522866f77f77084f4fda091db113892185550c952b547425de5  prototype/examples/work_pending.rs
5c8cebf56dd8d18e5b4edf16ceb2646d5d9ef6e8873fe6f122b8fea8e0a0ef4c  prototype/examples/work_support/mod.rs
122e160fc37703bc33d78ea672d6e7102596478109ca6ab13a6e3b20f7efae4e  prototype/examples/goal_support/mod.rs
ad9c4a991063d4e882ccabc2ff4237e67b51549a6d9571cd1027021d5ebc91c2  results.txt
```

### 同版独评与处理

2026-12-26 UTC，两位新 Codex 评审各自读完 4972 行并核对卷首、卷尾、原请求 SHA-256 与 30/30 正文块，按差异反推基准 15/15 相符。B 首次解析尾词使用了另一版分隔符，按实际标记重做全量校验成功。两方各完成五视角审核，均依据卷内运行记录，无阻断。

| 回执 | 身份与 UTC | SHA-256 |
| --- | --- | --- |
| integration-review.md | Codex 集成自评，文件时间 05:39:35 | `b9ac0881b5b10a2f41e870225be4629a95a724d54da1d3f9797a618825c0eda4` |
| agent-a.md | Codex discovery_a，05:41:13–05:42:10 | `e14e16525260cd8b2deeb19293ee004f784917c290a475b2b939aca473ed7edd` |
| agent-b.md | Codex discovery_b，05:42:07–05:43:04 | `1a09cf12eb9eee16c0da0249ab1ea87939783a7dd793954e8fd4bc3f2a868969` |

集成自评建议核实恶意错配、最大记录量、容量和重取。A、B 都要求把全局交接预留落实到唯一宿主，明确 Reader 对原绑定、工作、产物与代次的核验，以及交错事件下的原回执使用。A 另建议展示检查反查、丢回执重取、来源先后顺序并修正旧上限注释。B 补充检查拒绝后的索引、读取器替换和早期失败依据丢失。全部采纳。继续按已审契约由宿主管理在途预留，不更改 HW01 的通用交接语义。

## 第二轮 HW02-I1

2026-12-26 05:49 UTC，Codex 作者自评通过。两名独立评审待回执，实现轮未完成。[正式说明](../../design/harnesswork/03-attempts.md)。R2/HW02-I1 的 request.txt 共 39 块，反解正文并核对原始摘要通过。主工程仍以 `778bff359de674136fca6f6ebba7a0130f4138bb` 为基准。独立工程与主仓的相关源码、测试、示例逐字节一致。未改已审公开语义。

| 视角 | 实现与验证 |
| --- | --- |
| 产品 | 按检查报告定位生产者、检查人、操作和原会话。执行失败、独立拒绝、待核实、过期分开呈现。 |
| 架构与 API | 唯一宿主管理预留。实测 16383 个已用位置下，一份在途预留挡住另一工作和普通交接，结果交接后满额仍可确认报告。绕过预留被抢占时保持 Pending，不能自动重试。仅支持每次一份结果来源的示例装配。 |
| Rust | 仅为意图与报告索引有序位置。工作历史到 16641 项，核验恰读 128 份原报告。拒绝不绑定读取器、不占副作用键，核对索引与预留容量。 |
| 测试 | 覆盖交错前驱、并发、异读取器、错工作与错产物、回滚换代和早期失败证据缺失。临时副本分别去掉预留计数、产物身份比对和完整重查，三处均触发对应失败，逐项还原后通过。 |
| 使用者 | 两例接入统一宿主，保存并重用原提交前驱，示范当前样本与冻结方法的关联核验。实际权限、完整方法、人员隔离及底层证明由受信产品负责。 |

独立工程 6 个单元、48 个集成和 3 个装配测试共 57 项通过。主仓定向 5 个单元、同套集成和装配测试共 56 项通过。两处均通过格式、check、严格 Clippy、两个示例实跑，另验独立 Rustdoc。D1 原 11 项及两个示例在正式代码的独立副本原样复跑成功。日志已替换本地路径。主仓并行变更未做全局回归。无真实授权、执行或持久恢复验证。

### 实现材料与自评摘要

```text
17e43ea880da63f7b7d5140972cff23ea382aa1eef4ac01c5d748810efcaf4b1  request.txt
66d03b2eb9530741e4bda2d5ae3447e222dc29ce668e99512025a88c09407fc9  files.sha256
430b47ea85efde1b2fa4dc286014050a243b8dc6b1497e462360b70ebc36a76e  self.md
212986ff6fcecc9e8e0a7be1511d39cd97c7ddc3eeb04400060a91e4e6e07cd9  scope.txt
ed2f88b5cf4be8c2d6c34739837d242d97a12b2c08d59b5f09fc32f5afce69b6  docs/baseline/harnesswork/attempts.md
cfd72dcb27e830ac3be55db36d80b025b11880838c808a27e9fbbf1fe065763a  docs/proposals/work-attempts.md
c182dc4268898323d3b8c83cebec6ce2716c3eaaffc943b2ca3e03029a5cde12  docs/design/harnesswork/03-attempts.md
b656bb223a48c75561e2c5a72299fc0c9960d9b4448998303e1c67475de24f5a  base.sha256
e8e3ee2ca27905682345e5822c641d97d3724e1b99d0d709dd9a200889e56a64  comparison.txt
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
4a6e9252caa41cb92156d635d1fc47815128d0ef67879a57b3c4f1f378398297  src/lib.rs
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  independent/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  independent/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  independent/src/lib.rs
d357eaaeb96e9e1c61121d30fac0f8e94fa6ddd0c3854b370d4b6eebf997022a  src/harnesswork/mod.rs
effae1aef18b84853aadfb81e1d4437a306a4e8492bc56d28205325c4b5d4d6b  src/harnesswork/attempts.rs
c4c58bf1cad9eab746fdb27cfe2bcc9ce817a1752e58801e6fe897565bb33ac7  src/harnesswork/ledger/attempts.rs
7c0071a2ba94d7566a6e93427b30b923c93a0a4872d695b2412cd78992c27dc9  src/harnesswork/ledger.rs
57ff6c3ac63b2b021727a0a024dcf9283433e8103552746c3124a0ce2802cd40  src/harnesswork/view.rs
cea829ac0079666eabf7855f898bcaa9fd55da6916610db28d82ebd751cd0bf9  src/harnesswork/ledger/tests.rs
4b5c5b7ffe886c19446e2ae80c972320c5edb544dfc9551bd183478615994362  src/harnesswork/goal.rs
8141616faf3cca10abf16f5dc79f8221ccbe8a03582640db81f28338dd273e0d  src/harnesswork/goal/changes.rs
6e3642d63094c9195c97f4edec77c50353a9edb87acc83c9aa08859ff904f60f  src/harnesswork/goal/admission.rs
3a919083efebeed071d930eab45d4ef2d0986e2efb4747949335dfd7a02ccdd9  src/harnesswork/goal/tests.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  src/method/graph.rs
b951e045e8b8503a2f438ab235a48de1255326a47777d8dfe830cfde18d5df87  tests/work_attempts.rs
e0d647d03c630f0b8aaeb37acd0aa504a20baae89d468d46bb5f9607bf8e6cfa  tests/work_ledger.rs
a12f1a72975b8ce5ea8c3a27fef7c371d8e8bc30366fdbe924db79c7f30db60b  tests/work_limits.rs
8187720fbe59a6cde769fd11f77c2fec61932ee6eb7cddbbb7fa215cd8ae813c  tests/goal_planning.rs
f21d1dada2d284656da7996d04df51a16e798a9765705d744ec1e6d7048cd381  examples/work_review.rs
6974ab51f23e13a778c0a16ff11bbe27e2dc52a4fe62f483f292bc8ad89099b3  examples/work_pending.rs
85b5de8cf66545d02d5473c9fbff1f750cab06f15d78a71122fdb84871228adf  examples/work_support/mod.rs
2d9be14c43e09748978ab7e179d2d6a4b93bf430afcb7183b709c86e01ae7e78  examples/work_support/host.rs
1d8a96ef78b65047c237c311adce15137dc1092b2beb0de9337baeb69b5b6684  examples/work_support/tests.rs
122e160fc37703bc33d78ea672d6e7102596478109ca6ab13a6e3b20f7efae4e  examples/goal_support/mod.rs
9c813337854cc499d242c68cca1f2852b486eacb00c8913d2b365b7c26ba47f5  verify.py
d4b9bcf08558660da9eaa8017dc60dc17be49c38a6050106999ff0058fc98e7b  independent.txt
79c3ea8a26a344675e2d2c34cfedd674176dd2c849d99fadd58bc4d08580a03d  main.txt
35069bac86f348abce2d6a43c60b6692d097dc2aa14ff433461088b09f691feb  regression.py
eaaa29ab52407c1e44c280b984e6c3ecc36361dd6e1fa10d4f0ff3288b1356ab  regression.txt
```

```text
身份为 Codex 新 agent /root/batch_a。开始 UTC 2026-12-26 05:51:10。首尾校验词 HW02-I1-玉桂-39 / HW02-I1-冬青-63。实算 request.txt SHA-256 为 `17e43ea880da63f7b7d5140972cff23ea382aa1eef4ac01c5d748810efcaf4b1`。按清单路径、顺序、原字节和追加换行规则复核 39/39 项全部相符。另比对 base.sha256 的 15 项，变化仅为 harnesswork 的 mod.rs、ledger.rs、ledger/tests.rs、view.rs，符合 comparison.txt 所述。
评审结束 UTC 2026-12-26 05:51:59
Codex 新建独立 agent /root/batch_b，未继承对话。
UTC 2026-12-26T05:51:11Z 至 2026-12-26T05:52:03Z。
17e43ea880da63f7b7d5140972cff23ea382aa1eef4ac01c5d748810efcaf4b1  request.txt
1311007130a36a43b4a21555c6971d78b06089fc74a884d736d10ebc227a46c3  agent-a.md
e2ed42983614d20b80840d488bd39ba4368815a4ad849c2b2dd726b802b107cf  agent-b.md
430b47ea85efde1b2fa4dc286014050a243b8dc6b1497e462360b70ebc36a76e  self.md
4b304cbd2eab773ed12ce3863c98456f4264173cfdc6273571ca67b9d4ea6841  integration-review.md
66d03b2eb9530741e4bda2d5ae3447e222dc29ce668e99512025a88c09407fc9  files.sha256
b656bb223a48c75561e2c5a72299fc0c9960d9b4448998303e1c67475de24f5a  base.sha256
79c3ea8a26a344675e2d2c34cfedd674176dd2c849d99fadd58bc4d08580a03d  main.txt
d4b9bcf08558660da9eaa8017dc60dc17be49c38a6050106999ff0058fc98e7b  independent.txt
eaaa29ab52407c1e44c280b984e6c3ecc36361dd6e1fa10d4f0ff3288b1356ab  regression.txt
```

### HW02-I2 示例复核

2026-12-26 UTC，HW02-I1 两方及集成自评均已明确通过，保留上节全部原回执。采纳两条示例改进意见，限制预留使用入口，验证同账本多工作同序号下的操作号分配。I2 在 05:54:06 核对前版与准备独立工程后中断，未产生送审卷或发起评审。08:38:11 恢复，核对原 39 块摘要及工作树相关模块和示例，未发现内容变化。验证使用 R2/HW02-I2 下的临时目录。仅复核示例，库契约和实现保持不变。

2026-12-26 08:42 UTC，模块作者自评通过，等待 I2 独立复核。[示例说明](../../design/harnesswork/03-attempts.md)。材料位置 R2/HW02-I2。主工程 rust/main `d7264b9da2de52df4f31c5b9f10f21e08c76c5dc` 与 I1 已审的工作模块内容一致。I2 保留前版五个示例文件与使用说明对照。送审卷 38/38 块反向核对通过。

| 视角 | 示例层处理及验证 |
| --- | --- |
| 产品 | 展示历史检查和当前过期状态。普通记录穿插后仍能查到原产物与检查位置。待核实的原尝试确认后只重取回执。 |
| 架构与 API | 采纳 A 的独立通路建议。宿主不向普通记录开放预留身份。结果交接从受理、冻结绑定和已认领意图确定工作、主体及步骤。宿主和合成产品共同完成，库与协议未变。 |
| Rust | 采纳 B 的全账编号建议。交接和报告使用专用前缀与全账有界编号。共享来源分支按成功交接递增。失败不扣减预留，重取复用早先的来源和操作。 |
| 测试 | 同一工作同一步前后均插入普通记录。两项工作各自第一个尝试的本地序号相同，反序提交结果，四个操作号不同且各可重取。保留末位争用、重复认领、错误材料、失败阻断及回滚检查。隔离恢复旧编号、忽略预留、放松异参检查时均能发现故障，逐项恢复成功。 |
| 使用者 | 提供两个可运行示例和当前末尾、原交接、原前驱的区别。原库位置由示例模拟，真实材料、权限与身份仍归产品。 |

两处均通过格式、check、严格 Clippy、两例与其配套测试。主仓定向 19 个工作尝试契约，独立工程 54 个库及契约测试。两处各自另有 6 个不同装配场景，5 个共享场景在两个目标各运行一次。未跑主仓全局回归、真实授权、执行或持久恢复。

#### I2 复核摘要

```text
6d945625d7734a6cba7a4d9f64a6ae3400bc0d12fd6ce6b3dcd341ae265910e3  request.txt
fb1a66e66b20043774aa5ddfd6ca2d20c5d3aa2a7215c85effdf0eac08390ba1  files.sha256
ae39d82d89cfa37989494c7c24fbcd8e30decc21dd3336d9a2b65ed718294136  self.md
ffde2b588f38fb49d218521c6cc1761ac13a87c799b950cdfdc74ffef63a518c  scope.txt
ed2f88b5cf4be8c2d6c34739837d242d97a12b2c08d59b5f09fc32f5afce69b6  docs/baseline/harnesswork/attempts.md
cfd72dcb27e830ac3be55db36d80b025b11880838c808a27e9fbbf1fe065763a  docs/proposals/work-attempts.md
9d6b61d877de095482f43d7f8f7e1e8a926621b9e8fc5880ca34d76825cfe0c5  docs/design/harnesswork/03-attempts.md
c182dc4268898323d3b8c83cebec6ce2716c3eaaffc943b2ca3e03029a5cde12  prior/docs/design/harnesswork/03-attempts.md
f21d1dada2d284656da7996d04df51a16e798a9765705d744ec1e6d7048cd381  prior/examples/work_review.rs
6974ab51f23e13a778c0a16ff11bbe27e2dc52a4fe62f483f292bc8ad89099b3  prior/examples/work_pending.rs
85b5de8cf66545d02d5473c9fbff1f750cab06f15d78a71122fdb84871228adf  prior/examples/work_support/mod.rs
2d9be14c43e09748978ab7e179d2d6a4b93bf430afcb7183b709c86e01ae7e78  prior/examples/work_support/host.rs
1d8a96ef78b65047c237c311adce15137dc1092b2beb0de9337baeb69b5b6684  prior/examples/work_support/tests.rs
90562e56e3e2575b8e56458300a88685f2c488fbcf37e16bc76063b59798eaa2  examples/work_review.rs
90cecbf75ae09856eb054fc15fb97c9bfdb69e7b22cab19dd93741f7e2e36ccf  examples/work_pending.rs
11d5ae4e1b2a409bd708d178e3c3bb92ce3066585c8734bbac1cd8b4b74174aa  examples/work_support/mod.rs
b95d74fa75110110bd11d2e1eb31e7659d17d1e80c1989abe50950f03c487400  examples/work_support/host.rs
72c89dceef57cacb65fd04a2eb6b6c29caba54015561cf3ff0a68d0496aa0899  examples/work_support/tests.rs
122e160fc37703bc33d78ea672d6e7102596478109ca6ab13a6e3b20f7efae4e  examples/goal_support/mod.rs
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
4a6e9252caa41cb92156d635d1fc47815128d0ef67879a57b3c4f1f378398297  src/lib.rs
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  independent/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  independent/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  independent/src/lib.rs
d357eaaeb96e9e1c61121d30fac0f8e94fa6ddd0c3854b370d4b6eebf997022a  src/harnesswork/mod.rs
effae1aef18b84853aadfb81e1d4437a306a4e8492bc56d28205325c4b5d4d6b  src/harnesswork/attempts.rs
c4c58bf1cad9eab746fdb27cfe2bcc9ce817a1752e58801e6fe897565bb33ac7  src/harnesswork/ledger/attempts.rs
7c0071a2ba94d7566a6e93427b30b923c93a0a4872d695b2412cd78992c27dc9  src/harnesswork/ledger.rs
57ff6c3ac63b2b021727a0a024dcf9283433e8103552746c3124a0ce2802cd40  src/harnesswork/view.rs
4b5c5b7ffe886c19446e2ae80c972320c5edb544dfc9551bd183478615994362  src/harnesswork/goal.rs
8141616faf3cca10abf16f5dc79f8221ccbe8a03582640db81f28338dd273e0d  src/harnesswork/goal/changes.rs
6e3642d63094c9195c97f4edec77c50353a9edb87acc83c9aa08859ff904f60f  src/harnesswork/goal/admission.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  src/method/graph.rs
b951e045e8b8503a2f438ab235a48de1255326a47777d8dfe830cfde18d5df87  tests/work_attempts.rs
431777fa17792b5b9d6f739108672dd74a8104d735591e895c154eff7006cc12  verify.py
f599bb86f82e145dff23bd278601de3d39c4ada3ca05471bdf056dc3f19c729d  independent.txt
0a8cc9acea40b0c83ee096f256c6a315cc1889b596eab21d39d09c5e1f15943f  main.txt
ddeac9bcca50c99010776742ecadc9901e4e62043d52ea893aff3f4291a8ed83  faults.py
ec9d0b6e60dcb5319923c66d6d5473ef4af1cc87739593056706a5dce795db79  faults.txt
```

```text
Codex 独立 agent /root/integrate_a，开始 UTC 2026-12-26T08:44:46Z。**通过**本轮受信合成示例、装配测试与使用说明的实现复核，无阻断项。结论限于 HW02-I2。
结束 UTC 2026-12-26T08:46:03Z
Codex 新独立 agent /root/integrate_b，开始于 2026-12-26 08:45:13 UTC。首部 HW02-I2-映雪-61，尾部 HW02-I2-归舟-29。实算 request.txt 209568 字节，SHA-256 为 6d945625d7734a6cba7a4d9f64a6ae3400bc0d12fd6ce6b3dcd341ae265910e3。逐块按正文原字节复核，清单 38/38 相符。通读 1–5112 行，包括范围、基线、提案、前后说明、prior 全部旧例及装配、新例及装配、Goal 适配、两种工程入口、Work、Goal 和 Method 源码、契约测试、验证与注入脚本及全部日志。本次阅读和核验无遗漏、失败或中断。未读取卷外参考件、其他回执或调用外部模型。运行结果为卷内证据，未自行运行代码。
评审结束于 2026-12-26 08:46:09 UTC。
6d945625d7734a6cba7a4d9f64a6ae3400bc0d12fd6ce6b3dcd341ae265910e3  request.txt
7f94d2570b33360d29230ede6e195dc6240f827ff7b8441c680e9494a08ede3c  agent-a.md
c92bb2c4ddca93ad97140b530b299d6e3bde198e406f3724b9676cf159111265  agent-b.md
ae39d82d89cfa37989494c7c24fbcd8e30decc21dd3336d9a2b65ed718294136  self.md
3eb04506f422ad8b188331e8e9dce5df1d08c1cba98ccc169267cf689e24a59a  integration-review.md
fb1a66e66b20043774aa5ddfd6ca2d20c5d3aa2a7215c85effdf0eac08390ba1  files.sha256
0a8cc9acea40b0c83ee096f256c6a315cc1889b596eab21d39d09c5e1f15943f  main.txt
f599bb86f82e145dff23bd278601de3d39c4ada3ca05471bdf056dc3f19c729d  independent.txt
ec9d0b6e60dcb5319923c66d6d5473ef4af1cc87739593056706a5dce795db79  faults.txt
```

I2 示例复核双方通过，38/38 项均核对。两人指出固定样本的版本号若改由外部提供，必须在发布前按账本 ID 规则校验，否则无效版本可能在交接后报告失败而一直未决。采纳为真实产品适配条件。示例没有外部入口，当前 v1、v2、v3 均合法。按 A 建议另在隔离副本断言旧版回放仍为 v2 Passed 且报告回执等于原截点，当前已变为 v3 时不能沿用，补验通过。

```text
f88523bba17c0fa9c9fe62f894ee94fefba87e352c4e14dc26b5c0aeaeeecfbc  history_check.rs
c8df4e117efab81045631c8e98cb6ba5d49e72c8bd3ffe0caf9255f6d735eca7  history_check.log
```
