# HOST06 · 精确路径的排他新建

[基准](../../baseline/hosting/create.md) · [黑盒契约](../../proposals/workspace-create.md) · [任务 B](../../acceptance/product.md) · [覆盖](../coverage.md)

## HOST06-D1 · 设计轮通过

P03.2/P06.1、J08、J27。Rust 基线 `d636270a179900479034e46e4d7e19aa8bf014d0`，上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。主仓并行推进，独立工程 R2/HOST06-D1/project 从 HOST05-I1 已审副本选取清单、锁、Hosting 和三个公开回归。所用 Hosting、三个回归、上游节选、依赖设计及 Coding 消费者节选均作字节核对。送审附原型完整改动、所依赖 Git 读取器、测试、示例、故障探针、脚本和末次运行日志。主仓只新增基准、提案和本记录，未实施正式机制。

| R2/HOST06-D1 材料 | SHA-256 |
| --- | --- |
| request.txt · 156,017 字节、3,477 行，Clover87 至 Quartz14 | `4fd2ea56040772a6b744919fa5c391f199116d7db38fac02331e20f8ebcf91e8` |
| files.sha256 · 26 块正文 | `c10abd352533a799acf2eb1a02c389304c881859f8a1e680b8355bebfe9b179a` |
| extra.sha256 · 27 项补充依据 | `44628d13737cfa0ee13d22d7481ff5b8fd1befa0d19061a88f652664259fdef7` |
| results.log | `aa078cc5c4fef26446e23a5beddf9eb6b343f82c4f009797e85ea08e76ddce0c` |
| self.md · Codex /root/workspace_author | `e4c0eb9cebdc7bb643287b675672bdea6cb36179d25d63f242457087cb06e790` |

- Linux x86_64，Rust 1.100.1、Git 2.55.0、strace 7.0。初测 2 项，扩至 13 项和 16 项，均通过。2026-12-26 11:10:14–11:10:23 UTC 在独立目录运行 `D="$PWD" bash run.sh`，格式、全目标编译和严格 Clippy 通过。workspace_create 16 项、workspace_edit 14 项、workspace_discovery 14 项、workspace_identity 13 项及工作区内部 28 项通过，共 85 项。另过滤 11 项库测试。
- 实际临时 Git 仓库覆盖保留暂存、未暂存和未跟踪内容，不复活已删除文件，拒绝并发占位、索引锁与损坏、链接、嵌套仓库和父目录替换。验证 0600 权限、空文件与精确字节、取消和一次性、两个会话竞争及同文换对象后的核实。显式批准的忽略文件仍可能新建，另证实仅大小写不同的两个名字在本机可并存。后续产品须核对忽略规则和交付清单。
- workspace_create 示例在私有项目拒绝空测试后改提，核对完整新建回执和当前匹配，重新以只读权限准入后用 GitSnapshot 核对目标。模拟批准，未执行新增测试。create_probe 另有正常对照及三次 fsync 故障注入。发布前 EIO 返回 Io，探测 Absent。发布后文件及目录同步分别失败均返回 Unknown，探测 Occupied，核对实际完整字节，未认领或重试。
- 2026-12-26 11:11:17–11:11:32 UTC，Codex 作者完成五视角自评，通过。正文 26/26 和补充依据 27 项核对完成。正式轮仍需强制发布点竞争、未领检查及锁、跨挂载、发布前后取消、同步与资源回收故障验证。Git 元数据和目录操作不构成联合事务。限已有普通仓库和明确目标，不验收产品审批、跨文件交付、持久恢复和通用撤销。W01 读取 I/O 误归 Denied 仍按 [HOST05](edit.md) 追踪。

### D1 同卷回执与处置

上表作者自评、集成自评、两位独立评审均对应 Clover87 至 Quartz14 同版整卷。两位新 Codex agent 未继承对话，分别仅通读第 1–3,477 行，实算全卷摘要和 26/26 块路径、顺序及摘要，均完成五视角。无评审中断、失败或遗漏。未另跑工程，既有依赖、锁、基线来源和运行结果据卷内说明及日志。DeepSeek 与 Kimi 仍暂停。

| R2/HOST06-D1 回执与身份 | 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| integration-review.md · Codex /root | 11:12:06–11:12:21，集成自评通过，26 项清单核对 | `f1dd146db9825a619e0b0305b157616cf25a36c4d8ce937e71daf1d54ee0a541` |
| agent-a.md · Codex /root/create_d_a | 11:12:31–11:13:30，明确通过 | `0aadae2b2ce322f5c39575aa688ff2ee73a0bfbc366e324b4186ed1083631415` |
| agent-b.md · Codex /root/create_d_b | 11:13:20–11:14:14，明确通过 | `964f2aa78f94bc07a248c291a1c98f7453037f146df161c4c6a7a241fc9e5ebd` |

- 集成方与 A、B 均认可显式单次新建、保护用户删除、发布前后分开结算。无阻断。仅通过受信宿主操作设计。保留忽略策略、产品命令准入、重新授权与撤销待办。上层须保留同一 Target，不重开重建旧审批。
- 采纳两方的 Git 示例建议。正式轮补充原清单 capture 与 base.compare 核实，另准入新清单后同时核对 staged 和 working。采纳 A 的错误分流及两方的 Busy 建议，说明原基准变化与读取器异常的不同，未领检查优先且耗用 Target。
- 采纳 B 关于当前见证局限的澄清。仅识别可观察变化，不能反推中间写入或删除权。采纳 HEAD 目录和祖先为文件时的精确分类回归。
- 采纳集成方和两方关于时序、锁与故障的建议。正式轮验证末次核对后外部占位、发布前后取消、未领检查、写入见证、父目录迁移、跨挂载、进程退出和链接与同步故障，保留公开原断言和示例任务。

## HOST06-I1 · 实现轮同版通过，按已核实建议主动修订

[正式设计与用法](../../design/hosting/07-create.md) · [目标与计划](../../../src/hosting/workspace/create.rs) · [目录与见证](../../../src/hosting/workspace/create/access.rs) · [排他安装](../../../src/hosting/workspace/create/install.rs) · [Git 检查](../../../src/hosting/workspace/git.rs) · [内部测试](../../../src/hosting/workspace/create/tests.rs) · [公开回归](../../../tests/workspace_create.rs) · [示例](../../../examples/workspace_create.rs)

| R2/HOST06-I1 材料 | SHA-256 |
| --- | --- |
| request.txt · 214,269 字节、4,668 行，Oak81 至 Bay62 | `dabc12cd10e1885b36f9ee3c1ffb13a608ef46fde8edd914e81bb24d92865602` |
| files.sha256 · 40 块正文 | `79aa3095c293aa952149dbf5a3a9d585f61234a3d0713a62b2c4c918f58a5e46` |
| extra.sha256 · 46 项补充依据 | `035dc04fa95ef18cdfbe239834ea41f14d075252478e37d70fc9b45fc31a708b` |
| isolated.log | `9aee291058f15d61e9f5d64dbfa74a7dbf98afc95f3705164b519f2722033972` |
| main.log | `89b1a48510cf9b480c1bc4c4dac44cc31f3a99a31ffcef8840f7150e0117450d` |
| self.md · Codex /root/workspace_author | `783b548c6c65db0153b3b6e2fef79d6335589d5f8e334062d50813800848cd31` |

- 沿用 D1 基准和契约。主仓末次定向核验起止 HEAD 均为 `ef7475782f4ee86031a3a52a1cea525f894fe54a`。主仓与独立工程对应 Hosting、示例和测试逐字节核实。hosting.diff 为相对主仓原版接入与 Git 检查改动。contract.diff 记录相对 D1 的测试、示例和故障探针差异。原 16 项公开测试增强 HEAD 同名目录、文件为路径祖先时的 Unsupported 断言。示例保留原任务，另核实旧范围 Git 各层、新行 staged 及再次观察。
- 新增 8 项内部测试。外部进程在末次核对后先占位，拒绝覆盖，独立核对 inode 与字节。父目录在末次检查前移走时拒绝，紧接最后核对后移动会在已移走的目录留下新文件并返回 Unknown，原址的外来结果保留。另验忽略锁的输入修改、发布前后取消与锁、发布后同文换对象、Busy 与取消优先级及旧写见证、真实 procfs 挂载拒绝、链接前后退出与锁回收。未推定多层原子或自动撤销。
- 2026-12-26 11:17:24–11:17:29 UTC，独立工程格式、全目标检查、严格 Clippy 和文档检查通过。新建 16、精准编辑 14、发现 14、身份 13、工作区内部 36 项，共 93 项通过。库测试另过滤 11 项。workspace_create 示例运行成功。create_probe 单独对照后在三次 fsync 各注入 EIO，发布前 Io 与 Absent，发布后两处 Unknown 与 Occupied。另对 linkat 注入 EEXIST、EACCES、EINTR 和 EIO，分别为 Conflict、Io、Unknown 和 Unknown。注入跳过实际链接，均观察缺席。描述符硬限 32 时，48 输入执行失败返回 Io，描述符计数 7 到 7，重新取得各输入锁且未发布。
- 主仓 11:17:42、11:18:20 UTC 两次检查因并行开发中的 Harness archive 模块和其子模块未齐而失败，见 main-first.log、main-second.log。相关挂载撤除后 11:18:40–11:19:10 UTC 从头重跑定向格式、编译、严格 Clippy、上述 93 项、Git 22 项和示例均成功，库测试另过滤 195 项。Git 真实验证不清除见证的单项另跑，首次外层沙箱内返回 Isolation，退出 101。获准后在沙箱外按 git-test.sha256 核实同一二进制重试，退出 0。主仓合计 116 项通过。未跑全工作区或产品验收。
- 2026-12-26 11:19:58–11:20:13 UTC，Codex 作者完成五视角自评，通过。独立回执和处置见下。

### I1 回执与处置

上表作者自评、集成自评、两位独评均对应 Oak81 至 Bay62 同卷。两名未继承对话的新 Codex agent 分别核对整卷和 40/40 块的路径、顺序和摘要，完整通读第 1–4,668 行，从产品、架构与 API、Rust 工程、测试和外部使用五个视角通过。均只读同一份 request.txt，未另核实卷外文件或重跑工程。无评审中断、失败和遗漏，DeepSeek 与 Kimi 仍暂停。

| R2/HOST06-I1 回执与实际身份 | 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| self.md · Codex /root/workspace_author | 11:19:58–11:20:13，作者自评通过 | `783b548c6c65db0153b3b6e2fef79d6335589d5f8e334062d50813800848cd31` |
| integration-review.md · Codex /root | 11:20:06–11:20:28，集成自评通过，11:21:28 补核计数 | `6e5278a74743ab38ebe9bc564c9cfe5f791447d9660dad6c6cdf5d0faf61c0ed` |
| agent-a.md · Codex /root/create_i_a | 11:21:16–11:22:12，明确通过 | `a3495d56a0630cd962594cbeba4afb4f94f113f7fa40721447b69e15bfaff789` |
| agent-b.md · Codex /root/create_i_b | 11:22:00–11:23:00，明确通过 | `17aaddbce4db346ab83140e586503068d88d948ea7e7ea5cdb33ad376a7d31b4` |

- 集成方核实 40 块、主仓源码与消费者。补记确认末次脚本 115 项，另加同二进制单项复验共 116 项。两方认可单次授权、保护用户删除与占位、匿名排他安装、未决处理及 Git 分层核对。仍限受信本地稳定目录。上层须跨审批保留原 Target 与 Plan，后续另验撤权、忽略策略、跨文件、独立验收、恢复与撤销。
- A、B 均将读取量和退出测试入口列为非阻断建议。两项均经核实，采纳并主动修订，避免误导用量估算及测试误写。I1 原卷保持不变，修订版另走 I2 复核。

### I1 后的独立补证

2026-12-26 11:25:54–11:25:56 UTC，R2/HOST06-supplement 执行 `bash verify.sh`。files.sha256 共 74 项，摘要 `323502874ae7d691527107758b1f6a2ffa436cb62054c9792232eb565e7c7612`，run.raw 摘要 `996e4edbb6edd541ca92669cdf52d3e9a0e23d6c661cd9ef4108fb3b386bf01f`。保留原工程副本、仅修订测试的副本、探针、脚本、追踪和结果。首次计量脚本误选编译器的 .d 文件，修正为唯一可执行产物后重跑。

- 通过系统调用返回值统计已有输入的读取量。前 16 份各 256 KiB，第 17 份从空文件增至 1 字节或 256 KiB。原版精确上限的提案各读 4,194,304 字节。增大后提案和执行分别读到 4,194,305 或 4,456,448 字节才返回 Limit，目标仍缺席。文档改为区分成功样本和失败读取量，生产逻辑未改。W01 读取错误分类仍由独立节点处理。
- 在专用临时 Git 目录误设 LOUSHANG_HOST06_TEST_CHILD 为 stray，旧测试打开 input、创建 tests/new 并退出 47。新测试先校验阶段、随机标识、临时目录位置和父进程创建的普通文件标记。七种错误调用均在打开 input 前失败，未调用 linkat、未创建文件。正常父子流程在两版各通过，修订副本 8 项内部测试、格式和严格 Clippy 通过。校验用于防止测试误入，不承担恶意本地进程隔离职责。

## HOST06-I2 · 修订版实现轮通过

I1 原案全部 40 块与原卷标题、清单保留。以 current/docs/design/hosting/07-create.md 及 current/project/src/hosting/workspace/create/tests.rs 两份全文替换对应旧文件。current/changes.diff 只改用量说明和测试误入防护。其他源码、公开契约和示例沿用 I1。

| R2/HOST06-I2 材料 | SHA-256 |
| --- | --- |
| request.txt · 276,396 字节、5,644 行，Pebble39 至 Hazel64 | `cbe4987ced84b8e4175ee7022606bd7489543a7e233fabbc6d678836aa41224d` |
| files.sha256 · 54 块正文 | `9c675005fc85f98188955e724f99668c2bf30562aa0035d72b57eea6ff8dd873` |
| extra.sha256 · 2 项补充依据 | `7edaf526afc054ed68256d80576d371c118f76529962f677c65eec6a48b29b7e` |
| current/changes.diff | `c759eb7a17114b61ece9e19a7a0b7b3c99cbad905264ab3b885024338e08a9e4` |
| current/main.log | `234eec1bae5fd125ff97bca377268df43bc1b74c07579dc1d5a5646f0040fffb` |
| self.md · Codex /root/workspace_author | `0f52f68b3fc33c7370cbc1fcffdcbc885927b272ddeecaa07f84be56bcdf5933` |

- 2026-12-26 11:25:33–11:25:55 UTC，主仓起止 HEAD 均为 `5de267b4aab76c72e5c21319ba9cde0a06ccf755`。前后比对修订独立副本与主仓 Hosting 源码。定向格式及库、测试严格 Clippy 通过。8 项内部测试和 16 项公开测试通过，另过滤 227 项库测试。本轮未重复无关回归、示例或产品验收。
- 11:27:08–11:27:22 UTC，Codex 作者完成五视角自评，通过。核对 54/54 块、2 项补充依据与独立补证 74 项，逐字节还原并核实 I1。独评与综合裁决见下。

### I2 独立复核与裁决

作者、集成方及两位新 Codex agent 均对应上表 Pebble39 至 Hazel64 同卷。A、B 均未继承会话，各自只读 request.txt，从产品、架构与 API、Rust 工程、测试和外部使用五个视角明确通过。两方分别通读全卷，核对全卷摘要和 54/54 块的顺序、路径与摘要，重建 I1 得到原摘要，重新生成第 43、44 块相对第 3、25 块的差异，与第 45 块逐字节一致。无中断、失败或漏块。两方均未另行运行工程、读取原始跟踪或核对未附卷的日志原件。DeepSeek 与 Kimi 仍暂停。

| R2/HOST06-I2 回执与实际身份 | 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| self.md · Codex /root/workspace_author | 11:27:08–11:27:22，作者自评通过 | `0f52f68b3fc33c7370cbc1fcffdcbc885927b272ddeecaa07f84be56bcdf5933` |
| integration-review.md · Codex /root | 11:27:24–11:28:01，集成自评通过 | `2430d81627fd522950a80a04b524d48a125a0875907ee0bd233b495f6ab9fd78` |
| agent-a.md · Codex /root/create_i2_a | 11:29:10–11:30:21，明确通过 | `acdd1d2ab55be62da818a3d744d0a7c1f6f39afbac5d984c2c2ad0d2ebd15652` |
| agent-b.md · Codex /root/create_i2_b | 11:29:16–11:30:25，明确通过 | `8ba86c840f176efe2e5226ad6018378793ffa4d3368eea4d3b8c31cf874a7d2e` |

- 集成方核实 54 块及主仓两份替换文件。A、B 确认修订只改采样用量说明和测试子进程入口，已解决 I1 的两项建议。A 另从示例原文复算 22、91 字节与对应摘要，B 核对了读取计量、故障处置及正常与异常的子进程调用。I1 的 93 项独立测试和 116 项主仓定向测试保留原版归属。I2 主仓只计本次 24 项定向复验，不与旧版相加。
- A 提醒多份测试产物会令旧计量脚本按文件名选取失败。采纳，在独立补证中改用本次 Cargo JSON 构建消息，按清单路径、库测试目标和可执行文件定位。实测旧通配式同时命中两个产物，按构建消息仍可唯一选择。原版与修订版正常父子流程均通过，逐文件读取计量与前述结果一致。
- 采纳 A 的测试前提建议。**LOUSHANG_HOST06_TEST_CHILD 仅供退出测试的直接子进程使用。** 启动正常测试前应取消该变量的外来设置。修订版遇无效标记会在打开工作区前显式失败。受信临时目录是前提，不承诺抵御主动构造的恶意夹具。
- B 建议保留误设变量的回归。采纳为独立复验步骤，保留旧版误入和新版七组负控。再次确认修订版七次均退出 101，均未打开 input、调用 linkat 或创建目标。负控通过的依据是拒绝误入及没有写入，未计入 Cargo 成功用例。转入主仓常规回归留待测试维护时处理，本次保持已审测试不变。
- B 提醒初次计量脚本错误日志的原件与同名脱敏件摘要不同。采纳，逐项核实七组对应关系如下。此项为作者在评审结束后接触原件的复核。

### 日志原件与送审件

原件路径相对 R2，正文路径相对 HOST06-I2。原始日志的摘要来自 HOST06-I1/extra.sha256、HOST06-supplement/files.sha256 或 HOST06-I2/extra.sha256，送审正文以 HOST06-I2/files.sha256 为准。逐字节将本机四个绝对路径分别替换成 `<HOST06-I1>`、`<HOST06-supplement>`、`<HOST06-I2>`、`<rust-main>`，所得七份内容与对应正文完全一致。例如 setup-first.log 仅替换了三处首批补证目录路径。两个摘要各自对应替换前后的字节，不能混用。

| 原件 | 原件 SHA-256 | I2 正文 | 正文 SHA-256 |
| --- | --- | --- | --- |
| HOST06-I1/isolated.raw | `b8f24fd6cb21b5a3b5d584c976acab9dd20609ba4669109c0e97344ebe8ca4ee` | isolated.log | `9aee291058f15d61e9f5d64dbfa74a7dbf98afc95f3705164b519f2722033972` |
| HOST06-I1/main-first.raw | `0b29aa11c7ab31be6f92e1b1e71eca8e86aac717478eb1357c247c2f6a51e2b9` | main-first.log | `9522c0a86147bc5ab7839335c9fcf75664471bc4eb3087b30f13c143f6e8d82c` |
| HOST06-I1/main-second.raw | `a605947f8bc2bc7d922edb9157eda8c8a4192c978e5bbbebeab0c1f4a14a24a0` | main-second.log | `f87b463d283c74e3f9a83106b8a6c8e8ec9b58068739e60cb1645d322a4cdf32` |
| HOST06-I1/main.raw | `c40ba2bbbeb717efa10c7d417cbd255644b202ae1a9de8833703dab0376642af` | main.log | `89b1a48510cf9b480c1bc4c4dac44cc31f3a99a31ffcef8840f7150e0117450d` |
| HOST06-supplement/setup-first.log | `938ece3d838075152c88da4df72f2632a61d4dd80e55756b175344436bb642e1` | supplement/setup-first.log | `e4af5f4fb7caa85806aff3d76f5f4a3b2d10d328f3627789794d40f90b43f728` |
| HOST06-supplement/run.raw | `996e4edbb6edd541ca92669cdf52d3e9a0e23d6c661cd9ef4108fb3b386bf01f` | supplement/verify.log | `b0ab4d04a1fcf0d4f4f907285f1f28b007249f17c17b753d267dc7f926e30b35` |
| HOST06-I2/main.raw | `6281e964adaba765c8221f7119892fa2c25e232354fdc979d0085b6a650a1180` | current/main.log | `234eec1bae5fd125ff97bca377268df43bc1b74c07579dc1d5a5646f0040fffb` |

2026-12-26 11:31:54–11:31:55 UTC，在 R2/HOST06-supplement2 用 verify.sh 完成独立复验。provenance.py 另核对原卷、清单、两份替换文件及日志，provenance.log 记录各类路径的替换次数。新增证据不属于两位独评收到的 54 块正文。

| HOST06-supplement2 证据 | SHA-256 |
| --- | --- |
| files.sha256 · 73 项 | `e2c14765cacec62aa44d659270c674b8fd01ee2052c322b79f3a7538a9520628` |
| provenance.log | `73354a64c95bdc8016fa805916885dddc796c298eafd1c74fc22939b6982d2f6` |
| verify.log | `81303eba5b524738c55231cac94e565700d0e20969fdfe026ea5fbb0d01228c6` |

**裁决。** I2 实现轮通过，无未解决阻断。交付限于 Linux x86_64 可信本地、受支持的普通 Git 完整检出、稳定已有目录内单个明确获准的缺席名称。持续保留最后核对后父目录迁移和 Git 非联合事务的限制。Coding 接入须跨审批保留原 Target 与 Plan。真实审批、忽略策略、多文件履约、独立验证、跨端恢复及只撤销自身改动仍待上层验收。未据此关闭任务 A、B 或 P03.2、P06.1 整体。

## HOST06-I3 并发测试的观察时机

3555b3df0 固定副本进行跨模块回归时，simultaneous_sessions_have_exactly_one_winner 的失败方立即查询曾返回 Absent，断言要求 Occupied。竞争冲突可能来自目录变化，也不承诺对方 execute 已结束。未追踪当次内核时序。两边保留启动屏障，主线程收齐两个执行结果后再验原断言，保证真正测量最终结果。测试文件之外没有修改。独立复验 16 项和连续 500 次竞争，格式与严格 Clippy 通过，固定副本另验全批。

```text
**通过，无阻断。** 限 3555b3df0 的 `simultaneous_sessions_have_exactly_one_winner` 测试修订。身份为独立 Codex agent `/root/host_i_a`，未继承会话，未调用外部模型。2026-12-26 11:41:40 UTC 开始。首尾校验词 Water18 / River81。实算 request.txt 共 68,346 字节，SHA-256 为 `e6ad8c9011f022ef280e09e3a11de407f35c5a09c110ed68a1e3c2748fdb3267`。
评审完成于 2026-12-26 11:42:35 UTC。
独立评审者为 Codex 新 agent B，身份 `/root/host_i_b`，未继承前轮对话，未调用外部模型。UTC 开始于 2026-12-26 11:42:06。首词 Water18，尾词 River81。实算本卷 68,346 字节的 SHA-256 为 `e6ad8c9011f022ef280e09e3a11de407f35c5a09c110ed68a1e3c2748fdb3267`。
评审完成时间为 2026-12-26 11:43:03 UTC。
986b767e455f28ff92b3233e6b114341fa38a570f0d50143ca30bf0dcd760e49  docs/design/hosting/07-create.md
4a64d7a90d20039790fe4ccb24a33cec8a64897b4bbe99744db8184194f7692b  docs/proposals/workspace-create.md
d97c5ac89c612f273eb47c15baf96670e9438b902791a66e6a36c75b423fbbc7  src/hosting/workspace/create.rs
240ca9353c9ba57c41cbdfcfa3eb6f90641a6a5c99dbaaaa042fb6ea23459538  src/hosting/workspace/create/install.rs
a5ba16ffb08c5344dc8bd7a28a0d878168fcfe1cb96e0e5513aa414d91deaa20  src/hosting/workspace/create/access.rs
3cfd76f2ea9558b1b966095c879464371a60c448549a7e9ae0b39b57672408ad  examples/workspace_create.rs
e6ad8c9011f022ef280e09e3a11de407f35c5a09c110ed68a1e3c2748fdb3267  request.txt
1d4751c7471374840783f40c0331f53b3298d0a42c0dd482ecae81612d3b952b  agent-a.md
2301ea79781eb767492e040de13111e26697bf7e98a5b818e9dd4b64843eaad5  agent-b.md
a2ac35c3b74ab95635b106bd2e47154fc2299c3cfa19e3c1f78e9f764c8933e1  results.txt
f03a927c61bfd3a12a5e1be53012107b24707bc0bf9ec92ba46c402d93ccfde3  self.md
deb9637dfe941b09d29020808226820eb68d645d5a19a57d90da20cc6f558ffa  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
bbbc1e9d00b1e026bd2959f482f5ef0b58016c20235bea40b8e4525f5ab9cfde  failure.txt
9ea33329dbbc6be6e0d2ffd924e032934443abafe9c86307776222133ea68c4c  change.diff
da14025e964595704672fd6d58147035c6daabaf2c283018eab8ad734d0d01a2  repeat.log
```

Codex 集成自评和两名新独评均通过本次测试修订。竞争开始不串行，结束后收齐结果也无需给对方追加等待条件。保留唯一成功者、错误分类、文件内容、双方观察结果。采纳两方关于 HOST07 用旧测试的提示，合版后已实跑[联合回归](read-fault.md)。不推断所有时序均已覆盖。
