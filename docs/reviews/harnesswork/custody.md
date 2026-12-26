# HW05 · 单工作本机保管与确认评审

[现状](../../baseline/harnesswork/custody.md) · [提案](../../proposals/work-custody.md) · [前序重建](rebuild.md)

## HW05-D1 黑盒设计

2026-12-26 10:37:20 UTC。Codex 作者 method_author 自评通过。送审时两位独立评审与集成核验尚未完成，下文补录结论。未调用 DeepSeek 或 Kimi。主仓只新增节点文档。

证据根 `R2/HW05-D1/`。rust/main 基准 `8e030b9532fc2d31995889d91b9c9f39ba8ee7a4`。git archive 精选 24 份源码及原工程清单、锁共 26 项，反向恢复四处修改后逐项通过摘要，当前主仓对应文件也与基准一致。原型只在独立工程。评审卷 295441 字节、7249 行、49 块，逐字复核。首尾词 `HW05-D1-潮汐-19`、`HW05-D1-溪谷-71`。完整材料清单在卷内与 files.sha256，主要 SHA-256 如下。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `28a9413c4210a7faaea1034fe16161d1ddfb4ea8f8f39dcbbafae05a79570202` |
| `files.sha256` | `67ef64d490579b04d577d250bafd7a2a0e584219119806934bcb70136ae95953` |
| `self.md` | `7ef35c0064641438adb244fe48a53e7a0a7716db262a0d6232b78aacab43112f` |
| `scope.txt` | `94df2ee4dd31b2b82884306d035ecdfac5624428595360ff183305364175774a` |
| `docs/baseline/harnesswork/custody.md` | `8853b9010e8e6b8a1b79f42846e1f5b519b1fe4943e59790bb0b047793d637f1` |
| `docs/proposals/work-custody.md` | `264c481e17e0d4f2e9a1699762d2548356a52f3e29da4931bd6c5f69847c722d` |
| `base.sha256` | `2c18d09b3dfff01c73068a9ceb4def4f9d9e66bd403c8932d926d1b80706e82a` |
| `changes.txt` | `706db0d53744e17fd9f91af9d812f160438013b90feec30ea2705c0b06cf27ed` |
| `independent/Cargo.toml` | `f400e6897dc0f4fc81b22f80e6ec6a7980e74b6152c5f4189244f57d0efac98b` |
| `independent/Cargo.lock` | `5da9eb788668c70f84a77edc61df7f5f52952af12efd790456fefd50cd42f410` |
| `independent/src/harnesswork/custody/files.rs` | `80bd38f88667f4ad90125fb350d7dce4b8b8abc6a29719d15ab34522640902cf` |
| `independent/src/harnesswork/custody/index.rs` | `382c85cae983504a0470063a0f041fb763b020c2fc8886cfde20a2245cdfbdcc` |
| `independent/src/harnesswork/custody/mod.rs` | `aa52d47cd395c42de02369cb9c68e9009ba3bec51e98a5ccfcedf28c31afa74c` |
| `independent/src/harnesswork/custody/tests.rs` | `3fd911bb88a41be06cbb54a930ac06aa7de66530dcbc45ac773d0b1af39a2507` |
| `independent/tests/work_custody.rs` | `8f1d686979594b565cd052ee8f1a5b2b262b07f2f67f9d7e5ca959ff99ad8ca1` |
| `independent/examples/store_support/mod.rs` | `db0e02f9b1a77a77ed20fc2b9c3e2fc7f31f3c40bc2125fdd956b8fe6f70b577` |
| `independent/examples/work_disconnect.rs` | `2c617df98f4d81b166786251e1fe6676089d70892ecb7c87cddcacb4c60ed734` |
| `independent/examples/work_store.rs` | `54bac7da36086dfeed5b2d839d08913b09283994883373ac4c455fb161a399cd` |
| `run.sh` | `5ec4d4a227eb0aae1c0c498245b084c8a038f63a2b6e144370da4dc8a938e0cc` |
| `results.txt` | `4796a1bd05eb162c60b21ce32476efaf1db45f02dfc099e5f055276a26ae524a` |

### 运行证据与自评决定

原型开发中依 Clippy 调整确认行的固定长度分组。10:35:51–10:36:01 UTC 于 Linux 独立工程通过格式、全目标检查、严格 Clippy、严格 Rustdoc、10 个既有单测、4 个故障单测和 10 个公开测试。work_store、work_disconnect 分别实跑。未修改主仓源码，未跑主仓工作区回归。

- 产品经理。盘点立项、派发后断开、失败报告重新核证和终局丢确认已覆盖。保留原职责，待核实结果不能触发重发。
- 架构师与 API。一个工作只追加一份 HW04 历史。确认侧只标识位置与完整性。由产品守住原工作关联、独立根和授权。不能用同一历史恢复写权。
- Rust 工程。按增量同步事实与确认。257 笔实测事实 16786 字节、确认 20751 字节，追加合计 3030 毫秒、冷读 34348 微秒。长度受随机身份影响。同步开销要求宿主隔离调用线程，不能承诺通用性能。正式阶段补查创建中断、平台门控和资源极限。
- 测试工程师。实际子进程持锁、竞争与强制退出，换件、截断、跨实例与跨工作、联合回退与已知下界、写前及两次同步后断开均有反例。写前中断只见原历史，事实同步后缺确认拒读，确认同步后丢回执时静止历史可见原终局，原写者始终隔离。
- 外部使用者。示例提供临时私有目录和固定合成决定。未验证生产授权、真实执行、目标与会话重启、掉电或网络文件系统。可信目录整体回退且独立下界缺失时无法检测。完整边界及使用次序见提案。

### D1 回执核对和处置

2026-12-26 UTC。Codex 作者 `/root/method_author` 10:37:20 自评，Codex 集成 `/root` 10:37:38–10:37:56 复核同一卷 49/49 块，均明确通过。两位 Codex 独评未继承对话，各自仅读同一 request.txt 做静态评审，均复算卷长、摘要、首尾词、清单和正文 49/49，逆还原基准 25 项。原工程锁仅凭版本、摘要和运行记录，两位未独立取得。作者复核原件 26/26 及上述一致性。两份回执均覆盖 1–7249 行、全部五视角，未自行运行工程。

| 对象与时段 | SHA-256 | 核对 |
| --- | --- | --- |
| `integration-review.md` | `6359f41e7915f5505a4bff38cda3e96cdf1b9cf907013a83054898032a8aec27` | 同意进入正式实现，要求补核故障、并发、锁继承和容量 |
| `agent-a.md` · `/root/custody_d_a` 10:38:08–10:39:24 | `ab720468726c6794b2802e631a941c0460b4c4c073404d3529174495d341edef` | 244–642 首次截断，补读 361–384 及卷首交界。覆盖完整，明确通过 |
| `agent-b.md` · `/root/custody_d_b` 10:38:43–10:40:01 | `20d5c8df1e8ad2fc96e3c7c1f5d7b333d4e5a2ff92a18a12062d826d2d725b45` | 首次启动因席位已满未发卷，释放后重新启动。第二段截断约 60 tokens，补读 361–373。覆盖完整，明确通过 |

归并核实后，未发现阻断意见或结论分歧。第一轮设计通过，进入正式实现。决定如下。

- 采纳 A、B 的产品与架构建议。补执行已成功但报告未确认的对账和计数反例。按 Assign 被拒、启用不明、Activate、Close 后 Record 说明组合次序并实测。宿主独立保留意图、原证、效果键和确认下界。
- 采纳 A、B 的平台与可用性建议。约束设备号与 inode 稳定，说明重挂载、迁移、身份复用及整体回退限制。为辅助编码和示例加平台条件。修正派发状态注释，在 API 文档加入失败处置与下界冲突规则。B 提出的故障诊断保持公开错误契约，记录脱敏阶段和原因仅限可控内部途径，避免将路径等暴露给客户端。
- 采纳 A、B 和集成的验证建议。区分实际进程强杀与同步断点注入。补准备 256/257、创建中断、Known 重取失绑、跨工作合法位置误配、并发读取、锁继承、最大事件实测及增量与累计成本。仅承诺已测本机条件。产品全局排他、非合作进程、整体回滚和断电留给各自范围。

## HW05-I1 正式实现

[正式设计与使用](../../design/harnesswork/07-custody.md)

Codex 作者 `/root/method_author` 于 2026-12-26 10:47:52 UTC 自评。基准 rust/main `04121becd083b5c3c0a868d6e6d3536542af781d`。证据根 `R2/HW05-I1/`，原件按 files.sha256 标识。全卷 388996 字节、9422 行、72 块逐字核实，校验词 HW05-I1-寒山-33、HW05-I1-青麦-92。主仓 39 份相关文件与独立工程对应源码、测试、示例及主仓清单和锁逐一核对，逆还原五份既有源码后基准 26/26 一致。

- 产品经理。受理、派发、执行者收到、执行者成功、报告持久确认及交付分开。实跑盘点报告失联例，执行计数保持一次。保留效果键、原证和确认下界。旧报告因今日权限无法重查时仍可读旧历史。
- 架构与 API。沿用 D1 契约，产品独占所有写入口。真实 Series 的拒绝、受理后回调中断、确认零号、Activate、四项封账确认后 Record 已组合验证。只凭保管位置不能获得写权、执行权或目标恢复。
- Rust 工程。独占写者、共享静止冷读、重新相对打开独立描述、关闭跨 exec 继承和原位同步。校验独立下界与分组，真实写失信后不重试。文件元数据先限长，HW04 共用增量编码。上限 16903 条合计 16900 笔，事实 1182367 字节、确认 1352191 字节，追加总计 296839 毫秒，单次冷读 340452 微秒，测试进程峰值 53608 KiB。与其他任务并行，非性能门槛。此组上限测试在入口注释末次调整前编译，执行逻辑和测试相同。
- 测试工程师。主仓 14 个模块单测、9 组共 115 个公开测试、1 个示例测试通过，三个示例实跑。定向格式、检查与严格 Clippy 通过。独立工程全目标检查、格式、严格 Clippy 和 Rustdoc、15 个单测、16 个公开测试及 1 个示例测试通过，三例实跑。原版 D1 10 测及两例逐字复验。256/257 次准备、创建中断、Known 失绑、跨根错配和锁竞争已补。另在副本进程于封账五处强退，依次见 2、Incomplete、Incomplete、Incomplete、6。六种单点变异全部被原断言捕获。
- 外部使用者。文档及示例说明相同设备号与 inode、私有根与独立身份、确认次序、下界冲突、核实和停止路径。平台仅实测 Linux。禁止以临时示例代替长期保管。未验证真实掉电、迁移、同用户恶意改写、整域回退防护、全产品持久化以及可写恢复。未运行主仓全工作区，另有无关模块并行开发。

作者自评通过。送审时尚待同版两位独立评审及集成核验，结论补录在下文。未调用外部模型。

故障复核脚本首次发现插桩锚点重复，在运行前停止，改为包含函数名的唯一锚点。变异检验首次把事实写完却不写确认时冷读返回 Incomplete 的预期失败误判为脚本失败，改为对这一项精确核对该错误文本后重跑。均未调整产品行为及原断言。B 建议的诊断在故障实测保留脱敏阶段和原因。正式库无授权日志出口，公开语义维持分类错误和永久隔离，原始 OS 细节不外发。生产诊断接入留给受信宿主可控的记录渠道，当前接口不能恢复底层 errno。

| 材料 | SHA-256 |
| --- | --- |
| `request.txt` | `622e78906da8b95a3b7b2bcdc9dee8e7cb6b457f0ac1dfe40ea5099b05ca84ea` |
| `files.sha256` | `955159a9700aabe26b9a4f4d8d8749fb46d35766e8abf6f644faeb5fde276400` |
| `self.md` | `6fe7465bb87718103e043deabd6f58e7ff963a22357455f231cc1d47d39bde36` |
| `scope.txt` | `4f2e5a386178e3dead8bf1b8860790db7903cc87249029440c903cf614e381a8` |
| `main.sha256` | `6cd86ec75be5988a4824f10e2a9f14f0207c3d8aaf94f44051a32b967fa8a9d8` |
| `base.sha256` | `2c18d09b3dfff01c73068a9ceb4def4f9d9e66bd403c8932d926d1b80706e82a` |
| `changes.txt` | `d7cc755e630748b8348cd3e752d25d5a27ad4f68f16c05b186941652647e2dfa` |
| `docs/design/harnesswork/07-custody.md` | `805de63c7cd72c3d81e92627ba858e1bbbec5d30bb39cf5a43e823cc3a6346fb` |
| `main.txt` | `9094b6ad25d7972987d5a650e75de3d30b61424d8a8dc250dfdbaab86512fc4c` |
| `independent.txt` | `44711ac85c0aa7d26cacb52891a8c73bef2b746301531591355d22543e499457` |
| `original.txt` | `dec5ef17cf68217bb9f6939c3dae674f055e77e6c4701d25af72db9d329c0cbc` |
| `interrupt.txt` | `a4a3efb9c56ad700955eff9467dc5804e53adeffc6fc997eb81741114076a2ae` |
| `max.txt` | `01a45bb636c7f75d7154ffa64840f087ba45128db6ce342fd1c1c30ee40e61c3` |
| `counter.txt` | `31a0aaa3fa12e3e4633da7c103a127cb33ed6715f0a9d1725786c9f62136e6d1` |

### I1 回执与结论

以下时间均为 2026-12-26 UTC。Codex 作者 `/root/method_author` 10:47:52 完成五视角自评。集成和两位独评均明确通过，核验相同的 HW05-I1 卷与首尾词。两名独评各自未继承对话，仅读 request.txt，按原始字节比对 72/72 个块，通读 1–9422 行，覆盖全部五视角，无未读部分或阅读中断。均未独立重跑工程。两人复核主仓卷内 38 份原文、五份源码逆补丁及 D1 四份消费者。主仓原 Cargo.lock 按提交及摘要标识，作者和集成另核本地原件。

| 回执与身份 | 时段 | SHA-256 |
| --- | --- | --- |
| `integration-review.md` · Codex `/root` | 10:46:03–10:48:18 | `57ff07c2ad19447d318cb6c7c596befc1416bda62db35de8192b8bdaae597ca7` |
| `agent-a.md` · Codex `/root/custody_i_a` | 10:48:29–10:49:51 | `4222b9c857410df4ff7435f0c715d4cafba247298ae65cf1b94ead5e603f8e1e` |
| `agent-b.md` · Codex `/root/custody_i_b` | 10:48:35–10:50:08 | `1c0c2e45427edd5952af23a0f3495936569e176f1da11ac13767dadf890cc2d3` |

B 首次补核时误将精简工程锁与主仓锁配对，断言失败。按 scope.txt 更正配对后核验通过，无材料差异。集成确认工作记录、实际效果和当前证据分责，原权限、受信根、独立来源和确认下界持续由产品管理。两位独评均认可记录确认和实际处置可分辨，分段、所有者、异常隔离、重建、公开读取及工程实测满足本次范围。无有效阻断或未解决分歧，**第二轮通过**。仅覆盖受信 Linux 本机单工作保管，未覆盖硬件断电、真实授权与执行、目标持久化、写者接管和产品交付。

### 评审后补验与处置

证据根 `R2/HW05-supplement/`。本次仅更新主仓测试 `tests/work_custody.rs` 中一项回归和本记录。I1 卷、契约、正式库源码、原示例及历史回执保持原样。回执针对原始卷，未将补验追记为独立评审范围。主仓现有 39 项材料中核实另外 38 项不变。仅增强已有测试断言，无公开语义、职责或关键执行路径变化。

- 采纳 A、B 的继承检查建议。原测试在写者主动解锁后才观察，移除 CLOEXEC 仍通过。独立子进程在父进程持锁时直接核对两个目录和两个文件的设备号与 inode，正常继承数为 0、0、0、0，变异后为 1、1、1、1。将检查并入原测试，单独 exec 当前测试二进制，只读自己的 `/proc/self/fd`，忽略查验前已关闭的描述符。握手后核对持锁时 Busy，父进程释放写者后在子进程仍存活时完成冷读。该测试要求 Linux procfs，产品无此依赖。新回归独立运行 16 次通过，移除 CLOEXEC 则因四个描述符泄漏按预期失败。更新后主仓及独立工程均通过定向格式、严格 Clippy 和 16 个保管测试。
- 采纳 A、B 的变异证据建议。按 I1 原件重验六项单点变异，逐个核实测试名、行列、实际值和期望值，见 mutation.txt。其中四号变异首次补验预设 Corrupt，实际因误配的确认长度超过事实长度而先返回 Incomplete。保留首次记录，纠正补验脚本对变异的预期。原测试对正常实现始终要求 Foreign，未改断言。
- 采纳 A 的两次同步故障及封账分组建议。隔离副本分别让事实和确认的 sync_all 返回 EIO，两次均获 Unconfirmed，保留旧位置 2，再写 Fenced。静止后分别拒读 Incomplete 和可见位置 6。另一副本实验将同一合成工作封账拆成 3、6 两个确认截点，按原协议生成各前缀摘要和链值。原读取拒绝 Corrupt，仅移除分组核对后错误接受。以上只验证注入错误与可见性。
- 采纳 A、B 的宿主接入建议。在独立副本模拟两次同步间撤权、暂停、取消、换版或确认丢失，交接前重核本次 Applied、Stored 和现行条件，五种情形均零交接，正常对照只交接一次。封账未确认时目标保留 pending、零次 Record，正常对照一次。沿用 Series 夹具中有意触发并捕获的启用回调中断。真实产品仍须私有持有可变入口，紧邻实际执行再次核实，保管层不签发授权。
- 采纳两位的呈现及说明建议，交给产品接入和后续文档修订。分列最近确认、实际效果、当前取证时间、未决责任人。View 中“已派发意图”只指已登记派发，是否送达另核。现行正式设计已注明 Known 仅复核绑定和元数据，介质完整性仍须另查。专用线程与超时追踪限制继续有效。最大事件样本使用短标识，不能据其推断所有产品的内存与时延上限。

| 补验原件 | SHA-256 |
| --- | --- |
| `原 tests/work_custody.rs` | `476f100f53a4c23fb9865bdbb834d855e39d339b908969454cdec7e8bc345738` |
| `现 tests/work_custody.rs` | `6a4dacacaf5a577cd7ed48da45cd926a53497c95a1a01217422e131766a4c53a` |
| `files.sha256` | `22384a92d54ff050e9d83fc0ea2a821ca2aad460e4440a13ece7f1b84de9bb84` |
| `main.after.sha256` | `a22a51712915db1e097beedb353401e703be9d67781290cb963206b0d5af844b` |
| `exec.diff` | `c7b8b5102fde8a52a51094fe9398e756b9c8ee2b3cdd08be40166935a2fc9d62` |
| `exec-check.txt` | `d6aeb919e78c6bddd792cee5e1b937d1f16f5bcd57c4852029ac8c95d84fb8e8` |
| `main.txt` | `924bb48bbba6a8d590de777dd1b5291bfea3670e6d19286b1655911e335be774` |
| `independent.txt` | `74cf7c4413ed1944a1a44cdb28d7c5088e251836a928896ffd865ea1543f897f` |
| `descriptors.txt` | `d11bfc6a23e7af6cef753ed2e96dcca47fbdc90ca75ab6ce44b623b3f3418f9b` |
| `mutation.txt` | `4587e6f9876e7c00ea25d28a050146d1997a24e453f7f54ad3e567e73e3ee43e` |
| `sync.txt` | `6ffb127fa165c99e82a6ad21f2c81cfb6080c510ba74162d373661d9356e5ec8` |
| `host.txt` | `ed3ad55eb27bf2708196cac6de98797eb62176f1117ebee0a52861420b78f0b7` |
