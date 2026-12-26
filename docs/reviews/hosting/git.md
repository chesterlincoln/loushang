# HOST03 · 已有仓库只读基准和差异核验

[依据和实践缺口](../../baseline/hosting/git.md) · [黑盒契约](../../proposals/workspace-git.md) · [HOST02](identity.md) · [台账](../README.md)

## HOST03-D1 · 设计轮未通过

P03.2、P06，任务 A 的初始状态和后写核验前提。上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，Rust 依赖基线 `0ab05fbf668b36663f141197c18ae94b7b1fb582`。仅在工作区外 `R2/HOST03-D1/project` 建立独立原型。原始 Hosting、既有消费者摘录及本节点试验改动见送审单卷。主仓未修改正式源码、依赖清单和锁。

| 工作区外 R2/HOST03-D1 的文件 | SHA-256 |
| --- | --- |
| request.txt · 89,851 字节、2,085 行 | `99a96903c39eb3472167b1cb7ed4fbd00061fa94365e4f35157416cab3827a18` |
| files.sha256 · 14 块正文 | `f9369db9bd61e658dd055b46889c25393029b789bc50f0e753e4afa5e362d69c` |
| extra.sha256 · 17 项补充材料 | `4516c2c213256ca41ca25d593c7c66c33ce458849dfb805e4d1ad9b08be26498` |
| results.log | `32d448ed7ae57f5d86e77114369b0903901628eddb0af3be7409bdcb4edf9c84` |
| self.md | `9a67d8811d18d334bddeac52dcb69281481d52ef6eb91134721c24f5d5cd80c0` |

- Linux x86_64，Git 2.55.0、Rust 1.100.1。独立工程暂用 sha1 0.10.6 和 flate2 1.1.10。首次离线检查因 Cargo 用户缓存只读未能解包 sha1，获准后同命令重试成功。使用独立锁，不将离线依赖解析结果直接写回主仓。
- `bash run.sh` 依次完成格式、全目标编译、严格 Clippy、`git_snapshot` 10 项、`workspace_identity` 13 项、工作区内部 7 项以及只调用公开 API 的 `git_snapshot` 示例。示例中 note 同时有暂存和工作树变更，未跟踪 draft 再改后 HEAD 和索引不变，draft 报告 Unattributed。初始七项、补至九项和最终十项日志分别保留。测试中的 Git 操作只涉及真实临时仓库，观察接口没有 Git 命令入口。
- 2026-12-26 09:26:58–09:27:18 UTC，Codex 设计作者 `/root/workspace_author` 完成五视角自评，设计通过。仅适用于显式准入范围内的原始条目比较与同一打开实例最近一次写入关联。完整仓库、格式扩展、真实产品审批、交付及撤销未验。该作者自评未发现以下两个阻断，整轮未通过。

### D1 回执和处置

D1 两位新 Codex agent 均独立通读 1–2085 行，首尾词 Flint65 和 Ash18，全文与上表一致，逐块实算 14/14，五视角齐全。均只审卷，未运行工程，无调用中断或截断。既有私有依赖与旧测试仅依据卷首边界及运行结果。集成意见及补测另记，所有原件保留。

| R2 下材料 | 结论及 UTC 时间（2026-12-26） | SHA-256 |
| --- | --- | --- |
| HOST03-D1/agent-a.md | `/root/series_git_a` 09:28:49–09:29:49，否决 A1、A2 | `95ec88ae9286cc36d492cdd0370ad7d55ccd3f83f4e16e7b22cae15a9a35f5a0` |
| HOST03-D1/agent-b.md | `/root/series_git_b` 09:30:55–09:31:52，否决 B1，另建议收紧累计量 | `ad99cff7bb1bdc88426b262aa78532ae86911cdb31b1859ddebaa49998f5f343` |
| HOST03-D1/integration-review.md | 集成 Codex 初审通过，原文未载起止。后续反例推翻通过结论 | `bbff04a9a83d8baf5f66216a5c420249a42304fff9a1a63e94859441c7a6cada` |
| HOST03-probe/unsafe-ref.rs | 综合方独立反例 | `cec311563a7339ef319064d71646ca27a151f8ff9cbc2104d400eeb6df738c34` |
| HOST03-probe/probe.log | 原始 D1 运行失败，未拒绝锁文件 | `88e57dcf935c9291080c986872bb4a948fe8e6151329642ed081f742b808c5c9` |

- 采纳 A1、B1。D1 用普通授权路径校验引用。将有效的松散提交号放在 `main.lock` 后，错误的符号 HEAD 可读临时文件。已重新在 D1 副本复现。D2 打开 refs 前完成专用分支校验，复验原反例、文件缺失及内容无效、非法中间段、引用重定向、受限长度边界、合法嵌套分支、同提交换分支和直接 HEAD。独立 Git 命令核对命名样本。
- 采纳 A2 及 B 的计量建议。B 将累计量列为改进项，A 认为阻断。D1 在检查前实际读取及解压均达到 524288 字节，远超剩余 8192 字节。即使未返回观察也违反资源约束，按阻断处理。D2 读取先预扣并以文件位置核验证据，解压先限输出容量并按实际产出核对，测试零余额、恰好上限、差一字节、缓存重扫和真实大树累计量。
- 采纳两方其余建议。限定授权范围、全局信号、按次核对回执和展示限制写入提案及示例。补齐截断、尾随字节、错误校验、畸形路径和零编号、双采样间内容及索引漂移、取消、失同步无见证、未领检查、放弃等待、同实例连续写和同文后写。后续正式轮继续核对受限格式、既有成功见证后同步失败及资源释放。精确撤销和整仓交付归后续任务。

## HOST03-D2 · 增量设计通过

同一提交基线，工作区外独立副本，未改 D1 原件。单卷含 D1 相关提案与读取器原文、原反例、两次复现和末版原型全量变更。首尾校验词为 Reed74、Pond39。

| R2/HOST03-D2 文件 | SHA-256 |
| --- | --- |
| request.txt · 138,800 字节、3,256 行 | `fd14e19d677ebe6a0a0225d5c5929fc584d8d2572d08e0269d6bda17bb6b6a8b` |
| files.sha256 · 27 块正文 | `d2263ffb8ab2815e61a2b8b169cc033fe02bbb74f0912f76765dc445bf612de3` |
| extra.sha256 · 37 项补充依据 | `8cd0e20ef3c5bd4f5b5cddd7b9f5b76baa2e13ceedece97e5effca605c41aa45` |
| results.log | `b77c1df369c09d7ae7fff63db12b8f917d794cc9c47622f166d1b49523234688` |
| self.md | `9f965f61caf8de250f04d2a976af6689a45e58f6b387dd17bdeee5109a95478f` |

- 同 D1 平台及工具链。独立工程执行 `bash run.sh` 通过分支名校验对照、格式、全目标编译、严格 Clippy、17 项公开测试、5 项新增内部测试、原 13+7 项回归和公开示例。内部 5 项另串行打印计量，不重复计数。其余 11 项未运行。D1 复跑时外层 zsh 误用只读变量导致汇报命令出错，原始 Cargo 日志已保留，反例及断言失败均可见。
- 中间稿用 `/usr/bin/true` 触发真实 Check。默认外层限制下两次返回 Isolation，获准在限制外重跑同一测试后通过。中间稿源码、首次和重试日志均在补充清单中，相关正文见 intermediate-check.rs 与 intermediate.log。末版固定用不存在的命令，明确要求收取 Isolation 并检查 Busy 和见证，没有将中间稿真实启动计入末版。正式轮应在允许 bwrap 的环境复测。
- 2026-12-26 09:37:10–09:37:31 UTC，Codex 作者 `/root/workspace_author` 五视角自评通过。验证仅覆盖显式准入的受限 SHA-1 仓库和 v2 普通索引。累计指标不代表总内存或 CPU 时间。待独立评审和集成核实，正式实现未开始。

### D2 独立回执与决定

两名 Codex 新 agent 未继承上下文，各自通读 1–3256 行。首尾校验词 Reed74、Pond39，单卷同上，按原始字节核对 27/27 块，无中断或遗漏。仅审本卷，未重跑工程，未另审 D1 全卷、锁及未变依赖。集成自评另列。

| R2/HOST03-D2 回执 | 实际身份及 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| agent-a.md | `/root/retire_git_a` 09:40:04–09:40:41，通过 | `827b5719f2740b523f9aa00b424d85f7f18e1dbf5c3a69482919c3e2ac00bd00` |
| agent-b.md | `/root/retire_git_b` 09:40:09–09:40:54，通过 | `c0ce22b19777bdfd31571330059285a81af489c05101fce7cfaff4e5378a9e22` |
| integration-review.md | `/root` 09:38，未单列起止，通过 | `ad56a8ef4502b219cae0cc016bc4cb9d15913a88e4f18626865403c56a26062b` |

- A、B 及集成自评确认 D1 反例已在分支准入及累计量控制处消除。三方对 D2 无阻断，同意进入受限范围正式实现。保持清单内原始字节、独立元数据准入、全局信号和原回执的区别，保留局部观察和真实交付之间的边界。
- 采纳 A、B 的格式建议。实现轮检查非相邻文件与子路径并存、按目录尾斜线排序的有效树、失序及重名树、提交首行缺 LF 和重复 tree 头。保留 D1 的临时分支与计量反例。完整库一致性检查超出读取许可。
- 采纳 A 的取消及释放建议。解析循环复核取消，验证 Git 目录替换、读中长度变化、子进程提前退出及描述符计数。采集示例显示两个执行者各自的基准。采纳两方及集成方的真实 Check 要求，并经公开执行注入已有写入见证后的同步失败。按 B 建议记录调用的准入、采样时序和失败时保持旧观察的处理。
- 用户端展示、业务回执持久化、审批时效与可撤销范围由后续 Harness、Coding、AppHost 验收。本节点不能凭一行 MatchesWrite 关闭原有未决意图。正式实现见[设计与用法](../../design/hosting/04-git.md)。

## HOST03-I1 · 正式实现未通过

[设计与用法](../../design/hosting/04-git.md) · [读取器](../../../src/hosting/workspace/git/reader.rs) · [内部测试](../../../src/hosting/workspace/git/reader/tests.rs) · [公开测试](../../../tests/git_snapshot.rs) · [示例](../../../examples/git_snapshot.rs)

选用已提交 `4e3d4785c55113abd0c94eb61b81f33b808e92ea` 建立独立 Cargo 工程。相对 D2 依据，Hosting、Coding 消费段和依赖清单未变。保留原基准和提案，测试与示例的差异进卷。主仓合入前后逐文件核对。工作区外 `R2/HOST03-I1` 的送审单卷为 185,817 字节、4,336 行，首尾校验词 Cove52、Thaw16，正文 28 块，补充材料 31 项。

| 文件 | SHA-256 |
| --- | --- |
| request.txt | `7b6ceb379d2435bd9415ae189dd536a73bf8972da90739242ebcbc73a32700c3` |
| files.sha256 | `3410fd3e4f5382b093d1b26efc0f15c529be1649eecb83103f4b88c307eacf63` |
| extra.sha256 | `bfd56e779abd3b4f225a12ed2bca5963205f98e00c9c8db733a110ccdee29a60` |
| self.md | `7821c20abfb14c5779d510bc16e0b2fbc5d662be5d6a5303504d58735874e75d` |
| history.log | `b047fbfa7b4bba8e6d31fb2d7f84c5097e49994d500d05a79697c0f0de2e399a` |
| isolate.log | `fb935fefc8874b162088492752cb2e7b2c43c6c4a16003bcd3604c41811ff750` |
| integration.log | `7b442689b22d7b4ab36eb7b8334dc3a7ca96f3990cc2068a182fd8e59979ca0c` |
| rss.log | `ff0a0a2b762c50b27a46da6c7f443aa499bea582b5d0a17938134c0fa308ff27` |
| stress.log | `24b4bdf0df91f15100fcfdaa2cec0c7fc021b38de4ab3643910a1e35f46ba274` |
| project/Cargo.lock | `6b79345e9c1ae9a60a0c85369d97e991c46f7fbb4e3df0a9674b83b151fce8fe` |

- 选择 sha1 0.10.6 与 flate2 1.1.10，锁清单仅增加 7 个包及两个直接依赖引用。离线解析曾降级 9 个无关条目，已剔除并按冻结锁复验。
- 首次运行保留两项夹具失败及一次真实 Check 隔离失败。匿名临时文件因链接数为零在读取前被拒，改为普通具名文件。恢复提交时曾尝试重写已有只读对象，改为让 HEAD 指回有效提交。保留错误分类、预算和恢复断言。Check 在允许 bwrap 的环境重跑通过。
- Linux x86_64、Rust 1.100.1、Git 2.55.0。独立工程格式、全目标检查及严格 Clippy 通过。Hosting 内部 25 项、Coding 8 项、Git 20 项、进程 4 项、工作区 17 项、身份 13 项，共 87 项通过。另运行 git_snapshot、workspace_identity、workspace、coding 示例。主仓定向格式、编译、严格 Clippy、工作区内部 14 项、Git 20 项、身份 13 项与 git_snapshot 示例均通过。未在本节点运行全仓所有测试或可选桌面功能。
- 真实 Check 通过前后均保留原见证，随后新 Write 的同步失败经公开入口单独注入，确认已有见证失效且无法归属。另验提交首行、树排序、非相邻前缀冲突、读中长度变化、目录替换、描述符回收、进程提前退出。独立工程 8 轮并发各 18 项通过，排除真实 Check 和大树试验。普通与大树调试测试进程实测最高常驻集分别为 6,984 KiB、7,748 KiB，仅作样本。
- 2026-12-26 09:47:33–09:47:59 UTC，Codex 作者 `/root/workspace_author` 五视角自评通过。限于 D2 显式准入、局部观察和同实例最近一次写入核对。后续复现证明作者自评未覆盖以下阻断。未验收全库保护、配置解释、跨端接管、真实审批和撤销。

### I1 回执和否决依据

两位新 Codex agent 各自通读同一份 Cove52 至 Thaw16 单卷 1–4336 行，五视角齐全，按原始字节核对 28/28 段。均静态审卷，未另读仓库、运行工程或独立核对 D2 原卷及锁全文。A 首遍脚本混用字符串和字节串，统一类型后重算并断言通过。B 未报告中断或缺块。各原件保留。

| R2/HOST03-I1 文件 | 身份及 UTC 时间（2026-12-26） | SHA-256 |
| --- | --- | --- |
| agent-a.md | `/root/git_impl_a` 09:49:01–09:50:18，通过，建议核对同文替换和具名库 | `913d19d96e20773bc0b7af4c0e736143be97d045390facccccd747351018cf62` |
| agent-b.md | `/root/git_impl_b` 09:49:08–09:50:17，否决 B1、B2 | `021d13ba98101303c3a4bbff76225cd51d52e84824ddb5304124ab9b22435d6f` |
| integration-review.md | `/root` 09:48，未分列起止，初评通过 | `d2bbcf2033e541a77b608cfdd2c64a1936182a9e42ad96aa2e91a7bf84fa8849` |

- 采纳 B1。I1 能停止第二跳，但完整符号记录进入提交号校验，返回 Invalid。独立副本用 Git 创建 HEAD → alias → main，确认 Git 可以解析。目标正常、缺失、改为链接均误报损坏。另测得多行 HEAD 被当作超出范围。两项都偏离已评审错误语义，影响宿主处置，否决 I1。I2 用单一解析器区分完整记录与损坏输入，读分支的回调只可调用一次，并在同一测试源码、同一命令上复验。
- 采纳 B2 与 A 的选型建议。D2 已要求正式实现比较成熟可限制访问的库，I1 没有具名库及入口证据，不能推到扩展格式时才处理。I2 在[正式设计](../../design/hosting/04-git.md)分别记录 gitoxide 字节解析和打开仓库的接口、文档版本、可复用约束、未证实的保证和成本。只做资料核查，未引入依赖、运行该候选或比较性能。
- 采纳 A 的采样边界建议。单次元数据读取核对句柄标记，跨样本比较已观察的 Git 字节与条目、工作树对象标记。I2 通过采样间回调分别替换 HEAD、分支、索引、提交对象及工作树，使用相同字节的新 inode，明确不同结果。另用真实打包样本固定仅有包内材料时的拒绝范围。
- 采纳 B 的示例建议。每个执行者单独采样、读取当前文本并核对来源摘要和计划输入，展示差异及每次比较的 HEAD、索引信号。第二次同文替换只在私有临时仓库模拟。保留 A、B 均认可的逐次审批、原回执、局部展示及重提案要求。实际 Coding 接入、恢复、整仓保护和业务撤销仍待联调。

## HOST03-I2 · 实现复审通过

独立工程沿用 I1 的 `4e3d4785c55113abd0c94eb61b81f33b808e92ea`，不动 I1 原件。D2 公开契约、基准和 I1 依赖均未变。主仓复验时 HEAD 为 `bfef7650a7fc77950061a055e3c6d264e8da15cb`，本节点文件与独立工程一致。单卷 223,135 字节、5,232 行，首尾校验词 Kite86、Fern27，共 34 块正文和 25 项补充摘要。

| R2/HOST03-I2 材料 | SHA-256 |
| --- | --- |
| request.txt | `5f381c43b9be2af6c0fb40d31dd58646e04c1e48a7e4a58899a0892db860a5c6` |
| files.sha256 | `4832194763cf49087f5e346e67691c3580ed44c4afd35c9bb8752537616983bc` |
| extra.sha256 | `c507b4951cb172400cd7951b2d7e06264526047eb15ceade0155739f4a5171bc` |
| self.md | `975b2e995d2e81114d82e2b7083881cfb6cfffb4734e842088c830b3d3aa234c` |
| red/diagnostic.diff | `0c8aea00f3bfef833cc02f360f42d2bbd9a588f560252fbf9d21632cdfe3c6bc` |
| red/git_snapshot.rs | `04ad8d080297ce51e3bf9c4a5789a8d3992b1b9cfb820a516bd1542463dbb56c` |
| red.log | `ced672602263f789204e1a326082d3b2a2289bdeeaefcc9b7385daf4431082a4` |
| green.log | `649610684ebf59e7ace9a0b2b2b7fa4ef0dbe487bc9193d93eba59fdf7f36f5a` |
| reader.diff | `b1d310365cf683464a8013ba342602367f7d302b6dde70ea1a8e56d2e9a0ca23` |
| prior-selection.md | `354cfc49fb485b9cde5326c27d99b3298fc5d330a6af5f4df4b05d4fa8fbee23` |
| isolate.log | `417207d60ef8d82c22a19186f3b00a77686148d3cd1cf9b6fa33f65a70625920` |
| integration.log | `3caeede08f9c0def3f594e8124d47ce27b7b36b9c44f8e634ad80964d31a222d` |
| rss.log | `d6979c7345824bb0c5afecadd47db831b347b714b29404d0f6c6b82023f4e311` |
| stress.log | `4de6b25147168d4ead67d3f1a3fdd12b613366a972182a8c29810ee2e7b6d9cc` |

- I1 原读取器与 I2 使用同一对新测试，修复前两项失败，修复后两项通过。核对原始补丁、完整解析器、一次打开记录、二跳正常、缺失、链接三种状态和损坏输入。真实 Git 对照核实有效别名和仅打包样本。保留旧提案，比较资料与本仓实测分列。
- Linux x86_64、Rust 1.100.1、Git 2.55.0。独立工程格式、全目标冻结检查及严格 Clippy 通过。Hosting 内部 27 项、Coding 8 项、Git 23 项、进程 4 项、工作区 17 项、身份 13 项，共 92 项通过。另运行 git_snapshot、workspace_identity、workspace、coding 示例。主仓定向格式、编译、严格 Clippy、工作区内部 16 项、Git 23 项、身份 13 项和 git_snapshot 示例通过。真实 Check 在允许 bwrap 的环境复跑，未运行全仓全部测试和桌面功能。
- 另做 8 轮各 21 项并发复跑，未计入上述总数。普通与大树调试测试进程最高常驻集样本分别为 6,692 KiB、7,448 KiB，不代表资源上限。
- 2026-12-26 09:55:08–09:55:24 UTC，Codex 作者 `/root/workspace_author` 五视角自评通过。后续独立及集成回执见下。未编译 gitoxide，未宣称格式互通或库间性能差异。

### I2 回执和处理

两名全新 Codex agent 分别独立通读同一份 Kite86 至 Fern27 的 1–5232 行，全文与上表一致，清单路径、顺序和正文摘要 34/34 匹配。均完整覆盖五视角，无中断、失败或漏读。均只读本卷，未另跑工程或复算卷外历史材料、完整锁文件及候选库。集成自评另列。I1 的第二跳分类和选型依据两项阻断均已关闭，本轮通过。

| R2/HOST03-I2 回执 | 实际身份及 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| agent-a.md | `/root/packing_git_a` 09:56:16–09:57:19，通过 | `6f510e62aa0b6362d3372ba77311aba47afe729f95664825afbda1ec611f74b6` |
| agent-b.md | `/root/packing_git_b` 09:56:44–09:57:40，通过 | `5f2b75e5960872669290cb073f282a8caaf56d32f1edf9355a90c04a6d9f7158` |
| integration-review.md | `/root` 09:55，未分列起止，通过 | `c6f55419ea27731b4c80dfd0e47e7fba60dfc20c755199230d392bfde7e1cfd6` |

- A 与 B 确认错误分类、单次引用读取、同文替换边界、真实 Git 对照及原实例回执依据成立。采纳双方对 W01 的建议。正式设计明确 4 MiB 是每轮成功接受的文本总量，累计检查发生在读完单项后。单独说明 Git 元数据的严格计量。
- 采纳双方的链接建议。固定 gix-object 0.67.0、gix-index 0.59.0、gix 0.91.0 及 Git v2.55.0。检索工具未能打开固定版本的 docs.rs 页面，直接向发布站点取回并核对 5 页文档的版本、接口与方法锚点。原树排序行号与 Git 标签原文件不符，改为第 99–116 行并复核通过。未编译候选库或测量其性能。
- 采纳 A、B 的回归建议。独立副本 4 项通过。Git 接受的 11 类 W01 敏感分支名在目标存在和缺失时均被拒，合法近似名可读。HEAD、分支、索引、提交与根树各增加硬链接后均 Denied，移除多余链接后恢复。只改变索引统计缓存中的 mtime 及尾部校验值时，Git 的暂存清单和全部授权行保持不变，仅全局索引信号变化。另验 4 MiB、再加 1 字节及恢复。补测未写入主仓测试。
- 采纳 A、B 的示例建议。按路径查找变化行，在演示期间保留完整 Written 回执。仅损坏回执摘要或仅同文替换文件，两种独立注入均在首次模拟审批后报错退出，未继续批准写入。正常示例在独立副本与主仓均通过格式、严格 Clippy 和实跑。补验未修改正式机制、公开契约或依赖，未重复全仓测试。
- 结论限于已核准清单、已说明格式和同实例最近一次写入核对。后续产品集成仍需逐次保存原意图和原回执，限制撤权后的展示，独立核实用户脏改保留、逐项撤销和全树交付。

### I2 评审后补验

原单卷和回执保持不动。补充清单 20 项，另按 SHA-256 核对 17 份既有文件在 I2、独立副本与主仓间一致。以下两份交付正文已包含上述示例和文档调整，补测及故障注入版本仅在工作区外。

| R2/HOST03-supplement 文件 | SHA-256 |
| --- | --- |
| files.sha256 | `169a50caa3ca1cd15f56d132bf99b8b408d46f8fefa477612de2957ae8fce105` |
| unchanged.sha256 | `7594b30cb1c3a9cb6dde7f48f5bd67a79262af37efe6a19aff6898f01cdefc89` |
| changes.diff | `1fae463aca257ea135e192b736155deec0ee8c64188fbaed2c0327caee9a01b4` |
| project/docs/design/hosting/04-git.md | `949dbbd4f5e323bb8b61398c50b0a4ef2c64944f608d74ca139cd0e2523c3206` |
| project/examples/git_snapshot.rs | `c36bf0117ac8516da5c86aea7cf49c2b1bd8a6399181ec73073f16fa96521419` |
| project/tests/supplement.rs | `de59ffe9ab9142f59632484fad0ac9ea0495d76161b6df073ee712eca37c2daf` |
| links.log | `b32189d881366645ac72c712a179cd7b5a24055077c579e9098594d881cc1b37` |
| verified.log | `2fe4f09a5553cbdf0eef96de761c43370c096ee2ca3826ac8f5dd18da0d106f9` |
| probes.log | `b19cdbcb1c46e56561b4e039bc092f6b8c912bcd29ae0d407586ad141ff39e87` |
| main.log | `f749855a7ba4a358060d8f7e05bcd46bbd3d9ce2ba8d68c976beb6061be6dd40` |
