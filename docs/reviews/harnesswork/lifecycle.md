# HW03 单项工作派发控制及终局评审

[基线](../../baseline/harnesswork/lifecycle.md) · [黑盒契约](../../proposals/work-lifecycle.md)

## HW03-D1 设计轮

2026-12-26 08:56 UTC。证据根下 `R2/HW03-D1/`。按当前用户指令使用 Codex 自评和两名不继承对话的 Codex 独评。作者自评已完成，独立 A、B 及集成结论待收。设计轮未通过前不进入正式实现。未调用 DeepSeek 或 Kimi。

主仓基准 `43a05bd1c0284473f4ddfb2bf6dbfc66cc5e6d5e`。对照提交、工作树和隔离副本逐项核对 18 份原始依赖。原型只写在证据目录，六份既有文件差异见 changes.txt。送审卷 32 个正文块已从 request.txt 回读并逐字节核对。卷内含上游与 R2 依据、基线和契约、清单、原型工程、测试、示例、修订前反例及本版离线实测。自评单独归档。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `c54f816dcf5a3a27a57f72c7fd0a1d729271759547b608f0663679824aac5a5e` |
| `files.sha256` | `0c028f9b38a8485113c912e8a3a44d867c013e18c3e159a2306a8bea16a364e6` |
| `self.md` | `b7cc00e941540613f79786115e4167520684eb7ba4d8dd6bad04f4bda4285a2b` |
| `scope.txt` | `ef2aaa079f5013d42c73ea11279e06ce8d5b0084e154b7b1fcfa1b1902da50b4` |
| `docs/baseline/harnesswork/lifecycle.md` | `c9662a0729a9bde18369a91e302c6d5634c301f323591b1d740273ca0a6aa2bb` |
| `docs/proposals/work-lifecycle.md` | `b592a25479ff34f34b4920d214d2ec770f3a22420c734b2c75601a2997c2b21a` |
| `base.sha256` | `45511f6d34dc4c0e0dada60439088237925cb58cc312a5fd68c1fc6d71b8450f` |
| `changes.txt` | `2d09c33ad182d21789dcf7609e4db4dbc6afebb36c4439396c93595e5fea1379` |
| `before.txt` | `292d8c23294533701489ae57246f969dfd5d38c1c0e9acdfbdfe5c0acdce43fd` |
| `results.txt` | `2b40f00a93fa70f807e55fe4a9260659093efa0cff2da99af610b13163481ca6` |

### Codex 作者自评

- 产品经理。单工作先停派发再继续，或在途取消并等待原执行方收尾。未把目标暂停、旧副作用撤销或交付计为已完成。
- 架构师与 API 设计者。沿用原账本和证据实例。产品负责真实权限、独占短决策、冻结绑定和资源。工作负责控制顺序、未决记录和最后唯一终局。
- 资深 Rust 工程师。核对全账操作号、首次与重取、容量、终局顺序及写入拒绝。正式实现应消除逐次扫描开销，封账前准备完整批次，并复核内部索引。
- 测试工程师。开发中反例发现派发前交接可用于事后结算。收紧契约和原型，普通结果须晚于派发交接，中止证明另须晚于取消交接。修正前失败见 before.txt，修正后同例通过。独立工程离线 fmt、check、Clippy 拒绝警告、65 项测试通过，含 11 项新增。另实跑示例和 30 次连续复验。
- 外部使用者。示例从同一方法的两份独立受理，演示暂停恢复后核验单列 CSV，以及线程协作中止并回收。固定身份与合成材料只验证局部宿主责任。正式文档仍须强调丢回执后核实和不重发。

作者建议送独评。未验证主仓正式集成、跨进程恢复、真实权限或模型、目标多批控制与产品交付。本轮不据此关闭 P05 或 J29–J35。

### 设计轮回执与处理

已核对 D1 原卷、清单 32 项、原始依赖 18 项和回执。下表时间为 2026-12-26 UTC，集成记录按文件写入时间。两名新独立 Codex agent 各自通读同版 6454 行、核对 32 个正文块并反向验证 18 项基准，均未另跑 Cargo。A 首次读长段有截断，已补读 3841–4010 行。A 首次反向核对丢失末尾换行，修正切分后复核通过。无未覆盖项。三方均明确通过，允许按本版契约正式实现。

| 身份与时间 | 证据 | SHA-256 |
| --- | --- | --- |
| 集成 Codex，08:56:16 | integration-review.md | `ee08884d017d6cc2d974e5d15daf2d4deb7e9a2281bca754ee42a1d027827b15` |
| Codex 独评 A，/root/export_life_a，08:58:36–08:59:52 | agent-a.md | `84824997c951ad9cc93266969e28e18f984c74770e7bf2a80f8b210f5ffd146f` |
| Codex 独评 B，/root/export_life_b，09:00:59–09:02:11 | agent-b.md | `91008cf74cbce172d6e1bd4d54199ae505538620a8c49ebccd662d97c21e9b7b` |

- 集成自评认可意图、取消、结清和唯一终局的分离及提前交接的反例修正。采纳其约束，保留原宿主串行交接和真实核权责任。
- A、B 均认可暂停双关口、取消中保留未知、原结果和终局独立、精确重取与旧协议共存。采纳共同建议，更新 Evidence 绑定时机、用增量状态和计数代替逐次扫描、对照回放检查、将派发与取消的两种竞争顺序和不同工作换版纳入测试。
- A 建议列明证书查找依据和实际保管责任，B 要求说明隔离启用、控制前核权、容量总上界及示例暂停下登记意图的拒绝。均采纳。运行视图同时展示工作阶段及尝试结果的要求写入使用说明，实际客户端另验。

## HW03-I1 实现轮

2026-12-26 09:09 UTC。主仓 rust/main 验证基准 `097d757ee60c12d43be20820b0dcf12bc54c7671`。[正式设计](../../design/harnesswork/04-lifecycle.md) 与源码、测试、示例、工程清单和实测归档在 `R2/HW03-I1/`。两处共用文件已逐项比较，卷内 46 个正文块和清单逐字节复核。作者自评已完成，独立 A、B 和集成复核待收，尚未完成实现轮。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `5df973b111d8cebb19269e96459f38f0e54577e21f9544d8b4bbf62dfd6f06aa` |
| `files.sha256` | `c67810d6619270a806c2c1ea1e13a7c6923f0548581622f01f84d9df101b6d7b` |
| `self.md` | `76fd0eb06f33e0f804e1b790febdf6d3eff55a69b5154ba17ae42127cd9bbba4` |
| `main.txt` | `506708cbb1577451b4c8ab0e978475fd2d42ce597aa0ec22aff11fa9e20c89ba` |
| `independent.txt` | `b5e4c4cb7c9e97e04faefbacafef35a1e59b1042ff071174e0966a844cedb96e` |
| `faults.py` | `d89fd5837ecc712d3bf5e4a5cbe737fec735e4439454951caf8fef2bea6f2df6` |
| `faults.txt` | `e77e87127b646f81e2171570dbbc5080d42b71c362a0a2cac228d700d1b0fb9a` |
| `comparison.txt` | `acee769c1f4a15f5b1cb43ac371873f27b61a790e41172d4bb1cf4b4b5df5ff2` |
| `docs/design/harnesswork/04-lifecycle.md` | `507b6f7882d4489e8960edc50033438c336733f371418f1462f9824225878523` |
| `src/harnesswork/attempts.rs` | `2562f5b54e93ba29726bd0d0cce416c366ef3c6185ba0b7b9124cfd1a0e030d8` |
| `src/harnesswork/ledger.rs` | `e8f4fa381044670eaf35ffcc88e5d7ab3c9f2325b502673b2b814371ef206718` |
| `src/harnesswork/ledger/attempts.rs` | `cd6b5c4facd4fd7d1fd534488e8c1f9cd8eed0c7bd9816e70b1d5658e4f3d2e6` |
| `src/harnesswork/ledger/lifecycle.rs` | `252d81c7c3b4c6987c2c9d89b37f97bef6d6bf5960633db9670c9dc5536b5788` |
| `src/harnesswork/ledger/tests.rs` | `bf8c16f671692eb378c8bd603cbaec3d0e1f625c1108138c959cbe0d76dbc03c` |
| `src/harnesswork/lifecycle.rs` | `797a3068ef18d9a18888931ba54cc15bdf3051d17d2a6cfe07ff2964f8f3ebc7` |
| `src/harnesswork/mod.rs` | `77454ddbb4c163356c5cb8068b4bb5d7571833c7cfb1b2dfc75a4240e8ce4e0b` |
| `src/harnesswork/view.rs` | `150e96787e322a70a3ca1e1080d864aedd39933864b56067e8d49c5dbbddc8ff` |
| `tests/work_lifecycle.rs` | `60dd2387295eb0fbd3d178cd6392e908697467f32d1e166ad9634def12683896` |
| `examples/work_lifecycle.rs` | `84da74600f3cb8d5f8bbbac59eaa7b6ab91162c4d28a904466d981169fa8a737` |

### 作者自评与设计意见验证

- 产品经理。示例实际阻止准备与派发，继续重新核实，协作取消由原线程回传请求并 join 后封账。尝试结果与工作终局分开解释。
- 架构师与 API 设计者。保留 D1 契约，明确受理时隔离启用、Evidence 绑定时机、每次核权、证书及原始依据的定位和保管。单个工作的暂停不冒充目标级控制。
- 资深 Rust 工程师。普通 link 直接查控制阶段，私有索引缓存暂停次数与派发位置。封账预先构建完整批次。内部测试对照每次写入和拒绝后缓存与重放，检查同号恢复、证书保留与终局后拒绝。更新容量说明。
- 测试工程师。拆开版本替换与成功场景，回滚也验证新代次。两种派发取消顺序均查实际驱动次数。开发中抽取测试夹具时遗留测试属性触发 E0277，移除后两处复验通过。主仓定向 79 项、独立工程 80 项，均含 11 个示例单测。两处格式、检查、Clippy 及 7 个示例实跑均通过。独立工程文档拒绝警告。原版 D1 的 11 个公开测试及示例另在正式实现通过。故障注入先发现通用重取错误被启用测试拦下，再收窄至派发重取，连同暂停计数、来源顺序及版本核实共四项，分别验证故障触发和恢复后通过。
- 外部使用者。说明首次交接、凭据查找和重取只读的差异。实际身份鉴定、预算、跨进程恢复、产品交付和真实模型未验。其他模块并行，未做主仓全局回归。

```text
Codex 新独立 agent A（/root/create_lifecycle_a）。UTC 2026-12-26 09:11:35 至 2026-12-26 09:12:39。首词 HW03-I1-青松-35，尾词 HW03-I1-澄江-56。实测 request.txt 344933 字节，SHA-256 为 5df973b111d8cebb19269e96459f38f0e54577e21f9544d8b4bbf62dfd6f06aa。按块头逐一核对清单顺序、路径和原始正文摘要，46/46 均一致，卷末复算整卷一致。
Codex 独立 agent /root/create_lifecycle_b，开始于 2026-12-26 09:14:07 UTC。实算 request.txt SHA-256 为 5df973b111d8cebb19269e96459f38f0e54577e21f9544d8b4bbf62dfd6f06aa。首尾词 HW03-I1-青松-35 / HW03-I1-澄江-56。按字节剥离标头和额外换行，逐块核验路径、顺序及 SHA-256，46/46 一致。分段通读第 1–8776 行，覆盖卷首与清单、范围及上游摘录、基线与两份契约设计、基准和差异、两套工程入口与清单、全部所附工作和方法源码、五套集成测试、七例及辅助文件、主仓和独立工程日志、故障脚本与结果。无漏读、截断、超时或评审失败。按要求仅核验送审证据，未复跑工程。
结束时间 2026-12-26 09:15:22 UTC
5df973b111d8cebb19269e96459f38f0e54577e21f9544d8b4bbf62dfd6f06aa  request.txt
180499cb682ee1a4eb0004700091a1de3a6aafc53d8dae48596cbab6b6b1bcd8  agent-a.md
a5aa72bc8c97ce7edffd4a3891e5e3a6d19fc27d4886e73a0ef3822e7accf49c  agent-b.md
76fd0eb06f33e0f804e1b790febdf6d3eff55a69b5154ba17ae42127cd9bbba4  self.md
9c52182275d2fc1dfd4fbc50d31112b1741fdb18c1cdf3b25c978df027869d03  integration-review.md
c67810d6619270a806c2c1ea1e13a7c6923f0548581622f01f84d9df101b6d7b  files.sha256
acee769c1f4a15f5b1cb43ac371873f27b61a790e41172d4bb1cf4b4b5df5ff2  comparison.txt
e77e87127b646f81e2171570dbbc5080d42b71c362a0a2cac228d700d1b0fb9a  faults.txt
```

I1 两位独立评审通过。采纳产品接入时保留原账本的建议，示例是进程内一次性驱动，遇错结束，不承担跨进程恢复。真实宿主必须在未取得证据时保留账本和未决责任。已验暂停上限和身份、版本重查，多个限制同时满额、拒绝后更换版本的全链路封账须与真实宿主再验。没有将单项工作终局外推为目标或产物已交付。
