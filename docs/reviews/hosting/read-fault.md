# HOST07 · 授权文本读取失败的诊断

[基准与缺口](../../baseline/hosting/read-fault.md) · [黑盒提案](../../proposals/workspace-read-fault.md) · [HOST05 后补证](edit.md) · [判据](../coverage.md)

## HOST07-D1 · 设计轮通过

P03.2、P06.1、J27。Rust 基准 `ef7475782f4ee86031a3a52a1cea525f894fe54a`，上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。独立工程取自该版 src/hosting 与 workspace_identity、workspace_discovery、workspace_edit 三组测试，沿用 HOST05-supplement 的独立 Cargo 配置和锁。未改主仓正式代码、依赖和索引。

| R2/HOST07-D1 | SHA-256 |
| --- | --- |
| request.txt · 118,289 字节、2,513 行，Quartz37 至 Laurel82 | `5fa75c9485802d92561024b7c87e5996ae2ee5e1a5c9e07edee7f9cceb5e583e` |
| files.sha256 · 27 块正文 | `d3e3a298fb6be57dd303800b27f5ef9a5682cb9207fe93cae39fae644a3275db` |
| extra.sha256 · 111 项补证 | `636136ce0f8545ba39acf5b0b0b01a119dfc30a554311a755c187c2d98bb457f` |
| results.log | `1b9202128b05e78124287ad27d8f4eff5bb744b133737ed7b1cee79cba7dd678` |
| self.md · Codex /root/read_error | `0dc1061f0a13f5bf3a179d28e66e1d1654f3d2348aa4d93bf64adf1349546b68` |

- Linux x86_64、Rust 1.100.1、Git 2.55.0、strace 7.0。2026-12-26 11:19:14 UTC 在独立目录执行 `bash baseline.sh`。原探针在 edit_source 和 plan_edit 正文读取分别注入 EIO，均收到 Denied。故障解除后重新取源和提案，指纹相符，原文不变。
- 先行四项契约通过。首次注入脚本局部变量与命令数组同名，未进入注入，见 probe-first.sh 和 probe-first.log。改名后 19 项通过，见 probe-second.log、first-check.log。加测非法前缀后遇 EIO，外层 zsh 使用只读变量记录退出码失败，保留 prefinal.raw，换名重跑。2026-12-26 11:21:53–11:21:55 UTC 末次 `bash run.sh` 退出 0。格式、全目标 check、严格 Clippy、workspace_read_fault 4 项、workspace_edit 14 项、workspace_discovery 14 项、workspace_identity 13 项、工作区内部 28 项通过，共 73 项，另过滤库测试 11 项。
- 另跑 probe.sh 的 20 次单点注入。包括打开、读取、指纹、编辑取源与提案、普通计划、两种检查启动入口、写入锁内读取和发布前两次复核、Git 两轮工作树读取。合法与非法前缀后遇 EIO 均报 Io，完整非法文本仍拒绝。EAGAIN 报 Io，EACCES 与 EPERM 报 Denied，单次 EINTR 后取得全文。探针复核无待领检查、原 inode、内容、目录条目数、可重新独占锁及重取源与新提案指纹相符。公开示例正常运行并单独注入一次 EIO，验证故障与文本拒绝提示。
- 2026-12-26 11:22:36–11:22:55 UTC，Codex /root/read_error 按五视角完成作者自评，逐项核实整卷、27/27 块与 111 项补证。作者认为设计通过。实现轮补常规单元回归、非目标输入读取失败、写入见证、读中变化和 HOST06 新建汇合。Coding 与插件仍需在 P06.1 处理被合并的失败提示。未验证真实磁盘损坏、检查进程启动、产品审批、真实模型及四端。DeepSeek 和 Kimi 继续暂停。

### D1 同卷回执与处置

以下三份回执与作者自评均对应上列 Quartz37 至 Laurel82。集成方核实 27 项。A、B 均为未继承对话的新 Codex agent，各自通读第 1–2,513 行，实算整卷和 27/27 块的摘要、顺序与路径，按五视角明确通过，无中断或遗漏。两位仅核对送审正文，未独立运行工程或核实卷外材料。未调用外部模型。

| R2/HOST07-D1 实际身份与回执 | 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| Codex /root · integration-review.md | 11:23:06–11:23:22，集成自评通过 | `7681e2b3c010ec5cefb91e8e45c3e905ceb70b9820d8e72e860e09fabd45226a` |
| Codex /root/read_d_a · agent-a.md | 11:24:24–11:25:14，通过 | `86a3f0d4b1946ad452ac31e068da1748a03f4a44b460e2b76448204d61f2ab0b` |
| Codex /root/read_d_b · agent-b.md | 11:27:58–11:28:49，通过 | `c472f720609da39350cc47ceb1f3d98375aeb11a530f077e9079642c8b4b3df6` |

- 集成方与两位独评认可沿用既有错误类别和职责，在限长读取成功后才解码。两位都指出限长读成功未必到达真实 EOF。采纳，在使用文档区分读取报错与读中追加，补测上限后追加多字节字符和有效 ASCII。保持先解码再查身份与长度的次序。
- 采纳三方关于稳定故障回归、非目标输入、资源清理、见证和 HOST06 汇合的建议，保留 D1 系统调用注入。采纳 B 的检查启动可观察标志、初次打开与示例退出含义建议。
- 采纳 A、B 对上层提示与回执的提醒。核对既有 Coding 与插件处理及恢复边界，产品文案、四端与真实工作流仍须 P06.1 接入。不能由库层分类推定产品提示已变。无阻断或意见分歧。

## HOST07-I1 · 实现通过

[正式设计和用法](../../design/hosting/08-read-fault.md) · [实现](../../../src/hosting/workspace.rs) · [内部测试](../../../src/hosting/workspace/read_faults.rs) · [契约回归](../../../tests/workspace_read_fault.rs) · [公开示例](../../../examples/workspace_read_fault.rs)

正式基准含 HOST06，主仓定向检查起止均为 `3555b3df09e35fbdee123154b5dff03a35cdc0f9`。主仓核实 38 项，独立工程 src/hosting 与主仓逐文件核实。D1 提案、契约测试、公开示例、probe_fault 探针和 probe.sh 原样复用。上游仍为 D1 的 lane/gui 提交。仅在 read_input 提取私有 read_text，将限长正文读取与文本解码分开。测试专用入口在正式构建中移除。

| R2/HOST07-I1 | SHA-256 |
| --- | --- |
| request.txt · 205,156 字节、4,417 行，Linden42 至 Cedar91 | `6a09e9190c54e16421d474ff1d2ce258fc6fe7992d4fbab3124b34ac74d3f892` |
| files.sha256 · 42 块正文 | `3dac95a4a51db1d3eb726c58af2add1c2ca345b773368209d2aead6a2011002b` |
| extra.sha256 · 95 项补证 | `74604f77de0ced47404f97ae8b421c3d4011ae818575a2f28a082e547af6b557` |
| isolated.log | `289f9237588203ae4668fc9efb5c543f4ea42139d1012bc49fca876f7784ad9d` |
| main.log | `acdc94ea6f558b6b333ed2401633f5ff22776a8c30f5f85b4b0b6e67cc928aaf` |
| consumer.log | `4e06ae1b61371075ba8e594eedb5ba6ae3e267f2e8aafd2bf0070bf817037615` |
| self.md · Codex /root/read_error | `ae0dc467bd9bdd5dedce6c65700c11f64cb691bc3f886ef46d161bea836b3876` |

### 复验与 D1 意见落实

- 新增五项内部测试，无需 strace。空、正常和非法前缀后遇四种错误，按实际系统错误归类。初检恰为 256 KiB 时追加 ASCII 返回 Conflict，追加“价”截断后先报 Denied。之后稳定超限均报 Limit。独立反例 mutant.diff 只将非权限的正文读取错误恢复为 Denied，五项中四项按预期失败，仅增长测试通过。见 mutant.log，反例不计入通过。
- 非目标只读输入失败时，start_check 和 execute(Check) 的启动交接标志均未被取走，没有待领任务，前次写入见证保留。写入锁内和两次发布前复核注入同类故障，逐一核查目标与参考锁均在持有、暂存出现与收尾、指纹不变、可重新加锁和旧见证清除。后续重提遇独立外部改动停止。
- 新建在临时 Git 项目验证准入、提案、锁内和匿名暂存后复核的原输入故障。均得 Workspace(Io)。两次执行尝试各自清除旧写入见证，未占用名字，重复执行与原目标提案都拒绝。重新准入取得新目标后成功，未扩大原工作区读权。
- Linux x86_64、Rust 1.100.1、Git 2.55.0、strace 7.0。2026-12-26 11:35:42–11:35:52 UTC 独立工程格式、全目标 check、严格 Clippy、文档和示例通过。工作区内部 41 项、读取 4 项、新建 16 项、精准编辑 14 项、发现 14 项、身份 13 项、Git 22 项通过，共 124 项，另过滤库测试 11 项及 Git 真实检查 1 项。复跑 D1 的 20 次注入及另一次示例 EIO，全部符合预期。
- 11:35:54–11:36:18 UTC 主仓定向格式、编译、严格 Clippy 及示例通过。上述 124 项、plugin_host 17 项及 coding 的 extension_uses_same_read_boundary 一项通过。另过滤库测试 199 项、coding 7 项。Git 真实检查一项单跑首次 Isolation，获准后在沙箱外重跑同一二进制通过，主仓合计 143 项。见 git-first.log、git-test.sha256、git-retry.log。未执行全工作区回归。
- 11:36:37–11:36:39 UTC 以主仓构建的库在独立目录运行 consumer.rs。真实临时会话、受控审批和文件，三组对照，另在八处读取分别注入 EIO。插件别名读取返回 Denied，重新准备后恢复。Coding 读取、首次提案、执行内重新提案分别折为 denied。批准后复核失败返回 Policy。进入写入锁内后故障返回带 workspace Io 的失败结果。写后取指纹遇错保留修改、记录 Interrupt，返回 Unresolved。单独工作投影失败临时显示 Stale，重取为 Changed。核对审批次数、结果条目、实际文件和执行后的重复调用拒绝。P06.1 仍须交付准确提示并验证恢复，这些折叠行为只描述现状。
- 11:38:24–11:38:43 UTC，Codex /root/read_error 核实全卷 42/42 块及 95 项补证，按五视角完成作者自评，通过。未验收物理介质、实际模型、真实产品审批和四端任务。

### 独立结论与合版复验

2026-12-26 UTC。全部通读同卷，42 块核验，未中断。未调用外部模型。

| 身份 | 时间 | 结论和证据 SHA-256 |
| --- | --- | --- |
| Codex /root 集成自评 | 11:38:43–11:38:54 | 通过。先成功读取再判编码，未改治理与权限。2a3997eda52be0a43ae1bba0a314dd90f37ac8ffff8bc64fc021b84ebe49c730 |
| Codex 独立 /root/host_i_a | 11:41:52–11:42:59 | 通过。采样和写后核实分离，需补合版测试。ef479952c33e979d92bb29e818a7c0433c00d4cb7aa4a5091cadfa91dad15043 |
| Codex 独立 /root/host_i_b | 11:42:06–11:43:32 | 通过。核实故障后不重复发布，仍须改善上层提示并复跑。76c101c436855bb926802869f5eef66dd52014d5c5e423b77d6d53fa1df47005 |

采纳双方建议。3555b3df0 加 HOST06-I3 的测试和本次 4 项源码与消费者变更，核对五项摘要与现行文件一致。HOST07-join/files.sha256 摘要 0a30e835f62f9ed6e5ec1a25f81c93077b112c4861603bae11b9faffc1461909。重跑 read_faults 5 项、workspace_create 16 项、workspace_read_fault 4 项、公开示例及定向严格 Clippy 通过，results.txt 摘要 2a1717829cd95f93289bb1d0ee1a211a81ff19df2482c0cb55ba4e4a6e5878ed。其余端侧故障提示与授权、恢复必须继续在 P06.1 实做。
