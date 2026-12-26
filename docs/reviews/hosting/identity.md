# HOST02 · 工作区身份与并发写入评审

[基准](../../baseline/hosting/identity.md) · [契约](../../proposals/workspace-identity.md) · [HOST01](lifetime.md) · [台账](../README.md)

## HOST02-D1 · 设计轮未通过

P03.2，J18/J20/J27 的文件操作前提，另查 J08/J22–24/J31 的联调边界。Linux x86_64。在 Rust `d7264b9da2de52df4f31c5b9f10f21e08c76c5dc` 的 `src/hosting/` 及 `Cargo.toml`、`Cargo.lock` 基础上制备离线独立工程。上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，取舍见基准。未修改主仓正式实现。

工作区外证据目录 `R2/HOST02-D1/`。送审单卷 59,237 字节，1,181 行。清单含主仓两份待审文档的副本、W01、独立工程本次审查源码及差异、公开测试和示例、两份脱敏日志。补充材料仅供复现。两工程已核对相同的依赖、锁、单一公开入口和测试。其余未修改 Hosting 依赖与基线逐字节核对。

| 文件 | SHA-256 |
| --- | --- |
| request.txt | `636c01ca03eee12d6b5be81258175f49ba707f7fae4867e9d064fa9386e18767` |
| files.sha256 · 13 块正文清单 | `00a7adae0600bf026350f41694ce5b0cd8a849adec3240d2fbfeef002369155d` |
| extra.sha256 · 26 项复现补充索引 | `58d3cf1226865ff32b9b801f420f60f0ce86f34379c67732c5be516e72c876d9` |
| old-test.log | `7c10ff37584a024a6c3b992f4a43869010442ca4fdfba551819b35fa219a524b` |
| prototype-test.log | `84aa60e0c645e8c2083b6d68a78cf0293985d3000285072959626baa50b7a995` |
| self.md | `533d9ca3df34baa3079da50f64929476fa1f72332ed5063ab2ac09e85591325f` |

- `bash verify.sh` 使用独立构建目录。首批六项在旧版失败两项，原型通过六项。追加权限及链接变化、写入中换根两项后再跑同一套八项。旧版 `cargo test --frozen --test workspace_identity` 返回 101，同目标竞争与读写重叠两项实际得到 Written，期望 Conflict。其余六项通过。
- 原型 `cargo fmt --all -- --check`、`cargo check --frozen --all-targets`、`cargo clippy --frozen --all-targets -- -D warnings` 和同批八项测试通过。`cargo run --frozen --example workspace_identity` 展示两份差异，发生冲突且保留第一项修改。未运行主仓回归、真实命令、独立进程互斥或产品实操。
- 2026-12-26 08:49:13 至 08:49:37 UTC。Codex 设计作者 `/root/workspace_author` 完成五视角自评，通过设计。保留原身份与指纹契约，按本次写目标与全部输入的重叠关系判定冲突。正式实现须补验新旧对象交接、跨进程、占用失败和释放。Coding 补读指纹可能已包含后续修改，P06 仍需验证本次产物对应关系。
- Codex 集成自评也初判通过，两个独立评审均阻断。三方均未使用外部模型。保留原始归档及回执，不沿用初判。

| 同版回执及独立实测 | SHA-256 |
| --- | --- |
| HOST02-D1/integration-review.md | `c6a2b70def0d80340cdfc466dc7ee3bd959140b76b7f42032734259accd7f60a` |
| HOST02-D1/attempts | `db396cb94376caac5412501568b53420315c2ae778f7ee9cb6a1a8fbe1bc85e0` |
| HOST02-D1/agent-a.md | `b11b880ee5fa9d593146714697753c562610ba9f06aaf4d155c95f51aa08e1d6` |
| HOST02-D1/agent-b.md | `55370346ba7cd4f7f5b4dc7734eceac625ade9554a781fdda76156da9bc61125` |
| HOST02-ancestor/tests/ancestor.rs | `8ae1da99a626179d699aa5670583d7e60f8465cf5d59a666b79b1e53a706aaa8` |
| HOST02-ancestor/red.log | `5d7a1c33f3588a0a50bf005f1677d78e6c35047feefd904e1c9905c821684678` |

两位新 Codex agent 均覆盖同一卷 13/13 块和五视角，回执时间均为 2026-12-26 UTC。A `/root/wsid_a` 08:50:28–08:51:46 和 B `/root/wsid_b` 08:53:44–08:54:25 均指出祖先目录换为链接后旧计划仍可跟到新位置。静态推演的 A1、B1 合并采纳。集成方用 D1 源码副本独立复现，读、指纹和执行全部成功，迁移后文件实为 new contents。自评误把末段保护当成路径全段保护，增加逐段核对和回归测试后重新送审。

同时采纳两方的示例建议，补充两项均 Conflict 的处理，说明不能凭随后读取归属修改。采纳 A 对可写但非本次目标的共同输入并行验证。两方关于多进程争用、同步前后新旧对象交接、失败和部分取得清理的建议归入正式实现验收，现阶段 Fake 不足以证明这些行为。

## HOST02-D2 · 设计复审通过

同一 Rust 基线及上游版本。D1 否决后按重大变更重新制备整卷，目录 `R2/HOST02-D2/`。单卷 96,072 字节、1,939 行，含 19 块正文，不含自评与独立回执。44 项补充材料另列。

| 文件 | SHA-256 |
| --- | --- |
| request.txt | `55e5a3e1fef99362235cec0bea3ce8c2bace4a5e77c36344159c3f215812ab14` |
| files.sha256 | `32208d289bebe5dc88b417b3253c432181ecc21275842675781ac98ec4284ed0` |
| extra.sha256 | `543c0d34974189762228b363e243fbe48a77f450d7e65134b151100de07ddd12` |
| self.md | `7deb65c4581f4573ec102ea4bacc3e883f542d621434251d854d62f105947e42` |
| old-test.log | `d5cdb6f29afca23a736edbf0989f1d0a7ea478021a4a67e52807dcb8c612bc26` |
| prior-test.log | `ea3a300b78a5cfab13a6a58173cdbb4152fcf75dd702b9dadb681a3600825688` |
| prior-serial.log | `66ad757c856a8a96983219f256ec3e8512558919ca40e6cfcb61b1add788610e` |
| probe.log | `758dbb283504ab26e855cf751aec11f9d930b4e1daa6c1318f2fc4dbaae21187` |
| prototype-test.log | `55958e27315d95cf7def4dc29b4be650fac11b42ff2bc077e324f0e79a982fde` |
| repeat.log | `981abf9231fb0b92e4d9d50dc7592d51c395d51286e431659ac395db9b0bf40d` |

- 阻断修订。首次打开保留可信祖先别名，拒绝直接根链接及尾斜线、尾点变体。以后每次从绝对路径起点逐段复核规范位置及根身份。原 D1 八项及逐字节复现函数保留，新增首次准入、深层祖先重定向、暂停期间迁移及取消、还原重开、过期计划和可写共同输入。旧句柄访问及审批后写入均拒绝，搬迁后的原文件不变。另验显式选取新址可用。
- 三套工程的 13 项测试文件相同。`bash checks.sh old` 在已提交基线 7 过 6 败。`bash checks.sh prior` 在 D1 副本 8 过 5 败，`bash rerun.sh` 串行 9 过 4 败。三次退出 101 均保留。D1 并行另一次未到取消点，缺直接原因记录。`bash probe.sh` 独立观察到 D1 文件被删除后编号立即复用，另一个新文件误报 Conflict。D2 在占用期间保留输入句柄，本机连续 256 次分配未见复用。此探针不能反推前次失败的唯一原因。
- `bash run.sh` 在 D2 原型使用同一批格式、全目标检查、严格 Clippy、13 项测试及示例命令，全部通过。实跑一次成功、一次冲突。`bash repeat.sh` 以 13 个测试线程再跑 20 轮均通过。完整日志保留，送审 repeat.log 摘取结果行。仍未验证跨进程锁、新对象替换保护及真实产品联调。
- 2026-12-26 08:58:52 至 08:59:17 UTC，Codex 设计作者 `/root/workspace_author` 完成五视角自评，设计通过。集成自评与两位新独立评审均通过同版黑盒设计。

| D2 同版回执 | SHA-256 |
| --- | --- |
| integration-review.md | `31e1f69c7d42e1086ecb4591b14450decf93ecd5a36db4221fcd244bb354a5f3` |
| agent-a.md | `a9c4e22fa8c27f34d9f585078c779a7b0ea89abf5c40fb8b522aae1bf1679b8d` |
| agent-b.md | `4222854a24c32c1bb6f634f198d1fbdd481ace63e36ad4d0e6ae4a29007f1be9` |

- 集成 Codex 核对 D1 反例、首次准入与后续位置、提交取消、三种身份依据。回执未单列起止时间。两位新 Codex agent 均覆盖同卷 19/19 块与五个视角。UTC 2026-12-26，A `/root/workspace_queue_a` 09:00:15–09:01:33，B `/root/workspace_queue_b` 09:00:21–09:01:11。两方首次拆分均误把尾词纳入末块，修正后按原卷完整复核。A 另修正回执脚本转义错误。评审均未中断，未调用外部模型。设计轮通过。
- 采纳 A、B 对新旧对象同时保护、同步前进程争用、部分释放、进程退出和搜索权限的要求。采纳 A 的权限复核与冲突后新提案建议，B 的写入摘要与展示区分、文件描述符及同步读取预算建议。已通过的 13 项断言保持不变，原示例先原样复验再扩充。P06 写入回执归属、脏仓库及索引保护，P07 恢复授权、重新选根与核实未知结果仍归上层验收。

## HOST02-I1 · 正式实现待独立评审

[白盒设计和使用说明](../../design/hosting/03-identity.md) · [工作区](../../../src/hosting/workspace.rs) · [内部与进程测试](../../../src/hosting/workspace/tests.rs) · [契约测试](../../../tests/workspace_identity.rs) · [示例](../../../examples/workspace_identity.rs)

Rust 基线 `097d757ee60c12d43be20820b0dcf12bc54c7671`。Hosting 和依赖清单相对 D2 选用的已提交基线无变化。D2 基准、使用契约和 13 项公开测试逐字节保留。工作区外 `R2/HOST02-I1/` 含 125,124 字节、2,522 行送审单卷，按 20 块正文与 39 项依赖及复现补充材料分别核对。单卷不含评审意见。主仓与独立工程本节点交付文件一致。

| 材料 | SHA-256 |
| --- | --- |
| request.txt | `dee90b6d7f02cd2cf380a7c34b3b7c67123fdebd90cc93b78015123ad99c1af0` |
| files.sha256 | `5e4151a66b2bfa8987d913bf8ea06959fea8c6832a1c79c454bc9017d73ec090` |
| extra.sha256 | `6b08979f2318fb47fbb0af27437f9779e5bd8a160257afae6e0663946c0b7338` |
| self.md | `0bcdb2ae896a6ffae976bbdbb865162640df2e23b33a30dac63c7fdb3b44a472` |
| history.log | `d5016a779342ee2d854fcdc3fd5c809ab849f3fbf2e756c7a80afe308e69d26d` |
| main.log | `93c26e1641a489a439673f743b0ec82465e4c407b96caba85f8138f86de0f8b0` |
| isolated.log | `4e4a18656c058479a688a79f317ab9fd3b894f1167c3feb3ba1fbfdc8c168e91` |
| resource.log | `cb72546779d49bc8939b6863c0fa3259b499c5545f5e89a979ae54cb1d7ac127` |
| stress.log | `3fe2d5208b0b71fe2befcf1f4a3a1cffed50761148c3454c4e583a4bd501991f` |

- 落实 D2 建议。规范根逐级复核，锁住全部实际输入对象并保护新旧文件到目录同步结局。仅从获准版本取模式位，重新验证后才复制普通权限。独立进程在提交前和替换后同步前分别打开嵌套目标及共享输入，能看到相应内容但重叠写入冲突，其他写入可继续。另验部分取得失败、同步失败 Unknown、迟到取消、无析构进程退出和仅有搜索权限的祖先。
- 先按 D2 原样复验 13 项及示例，再扩展示例显示成功方摘要、当前文本和待重新批准的预览。初次工作区进程测试中 6 项因环境返回 Isolation，经许可在本机重跑，17 项全过。初版并行运行在权限变化和部分失败后分别发生一次立即重锁 WouldBlock。未直接观测持有者，已用描述符副本验证仅关闭原句柄仍可阻塞，改为锁守卫显式解锁并保留立即重锁断言。
- Linux x86_64、Rust 1.100.1、bubblewrap 0.12.0。独立工程格式、全目标检查、严格 Clippy、59 项测试和 workspace_identity、workspace、check_wait 三个示例通过。主仓对本节点做格式检查、编译检查和严格 Clippy，定向 67 项通过，另运行上述三个示例及 coding。另有五次独立进程验证和 24 轮各 7 项并发复跑全部通过。未在本节点做主仓全面回归。
- 额外资源试验用 64 个输入共 4 MiB。描述符上限 96 时暂停点多持有 64 个描述符，成功写入后数目恢复。上限 32 时最初返回 Denied，现区分资源不足为 Io，原文保持且可立即重锁。仅在独立工程运行，未将临时探针作为主仓示例。
- 2026-12-26 09:11:44–09:12:02 UTC，Codex 实现作者 `/root/workspace_author` 五视角自评通过。实现轮尚待两名全新独立评审及汇总。非协作写者最终竞争窗口、进程崩溃后的意图与临时文件核实、P06 的提交归属及 P07 的接管与权限恢复仍按基准处理。

```text
Codex 新独立 agent /root/workspace_input_i_a，开始于 2026-12-26 09:13:48 UTC。首词 Plum64，尾词 Moss73。实测整卷 SHA-256 为 dee90b6d7f02cd2cf380a7c34b3b7c67123fdebd90cc93b78015123ad99c1af0。仅分段通读本卷 1–2522 行，逐块按原字节核验清单，20/20 相符。覆盖基准、D2、W01、正式设计、独立工程清单与入口、公开类型、检查槽、工作区、内部和公开测试、示例及其差异、消费摘录、资源探针和五份日志。无评审失败或漏读。遵守卷首限制，实测结果取自送审日志，未独立执行工程，未核验卷外文件。
结束于 2026-12-26 09:14:35 UTC。
Codex 新独立 agent `/root/workspace_input_i_b`，未继承父对话。UTC 开始 2026-12-26 09:14:01。首词 Plum64，尾词 Moss73。实测整卷 SHA-256 为 `dee90b6d7f02cd2cf380a7c34b3b7c67123fdebd90cc93b78015123ad99c1af0`。125124 字节，2522 行。按块头及额外换行还原后清单 20/20 一致。
UTC 结束 2026-12-26 09:14:50。
dee90b6d7f02cd2cf380a7c34b3b7c67123fdebd90cc93b78015123ad99c1af0  request.txt
19467168328ecd9ef9ab2dbd026551eca36880550109bae8b65671f24022738b  agent-a.md
b7ea0acdd37d627837b19db2974bc19faafa87e20413fb9bf329bf2234b6dc83  agent-b.md
0bcdb2ae896a6ffae976bbdbb865162640df2e23b33a30dac63c7fdb3b44a472  self.md
e6cf320bc3f0f3dcd961d01f7525d43faed712baf825decdea49f9e293928c3a  integration-review.md
5e4151a66b2bfa8987d913bf8ea06959fea8c6832a1c79c454bc9017d73ec090  files.sha256
6b08979f2318fb47fbb0af27437f9779e5bd8a160257afae6e0663946c0b7338  extra.sha256
cb72546779d49bc8939b6863c0fa3259b499c5545f5e89a979ae54cb1d7ac127  resource.log
3fe2d5208b0b71fe2befcf1f4a3a1cffed50761148c3454c4e583a4bd501991f  stress.log
```

I1 两位独立评审通过。低描述符探针实际限制为 32，保留原件的检查通过。暂停时计数不等于峰值，保留资源限制试验。P06 须在后续写者已经插入时核实首笔提交依据，不能以后读结果认领。P08 仍需验证渲染转义。普通编辑器不遵循锁时最后一次核对与替换之间的窗口仍存在，真实脏仓库联合验证不得省略。
