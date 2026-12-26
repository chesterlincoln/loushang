# HOST05 · 已有文件的多处精准编辑

[基准与缺口](../../baseline/hosting/edit.md) · [黑盒契约](../../proposals/workspace-edit.md) · [任务 A/B](../../acceptance/product.md) · [覆盖](../coverage.md)

## HOST05-D1 · 设计轮通过

P03.2/P06.1、J27。Rust 基线 `04121becd083b5c3c0a868d6e6d3536542af781d`，上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。用 git archive 选取 src/hosting 与既有身份及发现契约测试，在工作区外 R2/HOST05-D1/project 构造独立工程。新增 Source 和 Replacement，沿用已有 Workspace、Plan、Write、execute 与 Written。卷中附基线、契约、现行上游节选、相关设计与消费者、原型源码全部改动、测试、示例和末次运行结果。未改主仓正式代码、依赖或索引。

| R2/HOST05-D1 材料 | SHA-256 |
| --- | --- |
| request.txt · 110,718 字节、2,193 行，Willow63 至 Berry94 | `dee310acc0db5627c447e8ebd15e42fc9e13b603e77ad1b57a4e4488b3b7c193` |
| files.sha256 · 22 块正文 | `2e08c43794ba82876499a51aec0757f322c7ecd95fd4068e956a5724317ac5b3` |
| extra.sha256 · 25 项补充依据 | `f62b2eae9c732f11bd6bf6f00eceebe2b4c28da716687030c94a9013b3623d35` |
| results.log | `86b3f51c3289ae0a18f8318337fae623cfd544535a6ec8b19a3fd1773550c996` |
| self.md | `727c958b40a5d103ed3c41d673ec18acac968f90ecaeb1455a0ec29f1679675e` |

- Linux x86_64、Rust 1.100.1、Git 2.55.0。独立目录执行 `D="$PWD" bash run.sh`。初测 9 项、补测 12 项、末次 14 项原型契约均通过。2026-12-26 10:48:50–10:48:55 UTC 完成末次格式、全目标检查、严格 Clippy、workspace_edit 14 项、workspace_discovery 14 项、workspace_identity 13 项、工作区内部 22 项和 workspace_edit 示例。共 63 项通过，未选择另 11 项库测试。
- 自建临时 Git 仓库在同一目标保留暂存与未暂存改动，另有未跟踪草稿。定位两处相同文字，拒绝旧方案，批准新方案，仅修改目标位置。以 HEAD、索引条目及原始字节、内容、GitSnapshot 差异和写入关联核对。新批准的反向编辑恢复原文，另测后写介入后反向计划拒绝。索引单独变化时计划输入指纹未变，Git 层观察变化后停止。
- 公开示例从临时配置三处匹配中选择两处，拒绝只改价格的方案并重提，执行前核对目标和完整结果。变更价格与税值，保留用户注释及第三个值。示例审批仅为模拟，未启动检查命令。
- 2026-12-26 10:49:23–10:49:45 UTC，Codex 设计作者 /root/workspace_author 完成五视角自评，设计自评通过。相同输入与最终文本可产生相同版本，宿主须另绑具体调用、片段、权限和展示。正式轮继续验证在途变化与取消、未收尾检查及同步失败。未验收普通产品入口、真实模型、跨文件新建、独立副本撤销和跨端恢复。

### 同版独立回执和处置

作者自评、集成方与两位独立评审均对应上表 Willow63 至 Berry94 同卷。两位独立 Codex agent 未继承对话，各自通读 1–2,193 行，核实整卷和 22/22 块摘要、顺序与路径，完成五视角。无中断、失败或遗漏。均未重跑工程或独立核对卷外锁、上游原件和既有私有依赖。DeepSeek 与 Kimi 暂停。

| R2/HOST05-D1 回执与实际身份 | 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| integration-review.md · Codex /root | 10:49:35–10:49:58，集成自评通过，22 项核实 | `7fe2c504f0ffb4d4cc5c04d9b10121e3e0fc828e0ec14ac4bb198e349a420a5a` |
| agent-a.md · Codex /root/edit_d_a | 10:50:10–10:51:00，明确通过 | `7ae0b50d9b1a3bb61dd0b1b2ecbbf18f2da5ebb7f94cd25d07660cab79c05213` |
| agent-b.md · Codex /root/edit_d_b | 10:50:19–10:51:18，明确通过 | `1f9225496d91e0cffe2e8faf27eceb6965ed2bd2ca58667a0dde2ad647dd00f2` |

- A、B 认可本地精确选位、多处合成、全输入复核和既有写入路径。采纳两方的写入见证连续性建议，取新源、生成并放弃新计划后复核旧见证。两方均要求保留原断言与示例，正式轮另验在途变化与取消、未领检查和同步失败。
- A 提醒逐文件观察不保证原子性。采纳，说明先读文件在后续采样期间已经变化时的后果，实测阻止按旧输入发布。示例补充保存完整 Written 和原意图的提示。
- B 建议生成差异前先比指纹并复用同一次采样，另在 Git 场景确认无遗漏和候选唯一。均采纳，不另增采样与权限。Coding 接入仍须保留 Source、原片段、展示和调用身份，不能仅凭现有代次和计划版本认定审批一致。
- 集成方建议核实改后复原、紧邻删除与增补、在途竞争及反向审批。沿用精确字节断言并在正式轮补证。设计轮无阻断，反向计划仍只算独立批准的一次写入。新建、产品撤销、实际审批和任务全流程未随本轮验收。

## HOST05-I1 · 实现轮通过

[正式用法与机制](../../design/hosting/06-edit.md) · [精准编辑](../../../src/hosting/workspace/edit.rs) · [计划与执行](../../../src/hosting/workspace.rs) · [内部测试](../../../src/hosting/workspace/edit/tests.rs) · [原契约回归](../../../tests/workspace_edit.rs) · [示例](../../../examples/workspace_edit.rs)

| R2/HOST05-I1 材料 | SHA-256 |
| --- | --- |
| request.txt · 149,462 字节、2,963 行，Elm51 至 Ivy26 | `6f7e7338df626fe15ef8c2fbea980d859cdedb8831b6b6b97eb997236c2dbcd1` |
| files.sha256 · 35 块正文 | `98817fa3be822bcfaa11329eb383cad3736b517049f1892fce9ff0ce4ff0b3d4` |
| extra.sha256 · 25 项补充依据 | `e4f8c87e8686312dcb196401555cb834ad802c08258551278515191bc0ec1f29` |
| isolated.log | `6d0b609caa1588c34a2cbd2728d4a63a07175a99f46833d2a605b89a13cae2cb` |
| main.log | `02ce339d9454790612673f25c743b472ec1cf1e102aa0e3f23d254ee14d2a657` |
| self.md | `b0f0f5105a37a9fc2d854b28a9418610859ac5b6d4c5ae33855d3e59ae3b571a` |

沿用 D1 基线及已审契约。主仓定向检查起止 HEAD 均为 `464baab16ec327050657c7d965e8aa1bf8560347`，既有 Hosting、依赖、消费者及回归与基线核对相同。主仓和独立工程逐字节核实对应代码、测试和示例。hosting.diff 记录普通计划与精准编辑共用 plan_from 的调整。contract.diff 显示保留 D1 原有断言，另加发现无遗漏且唯一、取源与放弃提案后 MatchesWrite 保留的断言。原示例只补两行完整回执留存说明。

- 新增六项内部测试。取源期间先读的对象被改，后续提案拒绝。提案采样中并发改先读文件，旧计划不能执行。改后读文件，提案时已经拒绝。另核实同 inode 恢复相同字节但变更时间不同、取源或生成差异后取消、未领检查优先、取得锁后取消，以及反向编辑提交后目录同步失败报告 Unknown 且不沿用旧见证。原契约继续验证紧邻增删、反向操作竞争与独立 Git 核对。
- 2026-12-26 10:54:46–10:54:51 UTC，独立工程通过格式、全目标检查、严格 Clippy 和文档检查。workspace_edit 14 项、workspace_discovery 14 项、workspace_identity 13 项、工作区内部 28 项通过，共 69 项，库测试另过滤 11 项。10:55:05–10:55:52 UTC，主仓定向格式、编译、严格 Clippy、上述 69 项及 Git 22 项通过，库测试另过滤 193 项。两处均运行 workspace_edit 示例。Git 的一项真实检查另跑通过，主仓共 92 项。未运行全工作区回归。
- 独立探针 project/examples/approved_check.rs 在新建临时项目用真实 cmp 检查。未领结果时阻止写入。领取后基线 Failed，另批精准编辑后 Passed，再次独立反向编辑恢复原始字节，检查重新 Failed。主仓 Git 的 verified_real_check_does_not_replace_the_write_witness 另证实成功检查不清除确认写入见证。两项首次在沙箱内返回 Isolation，分别获准后在沙箱外运行对应二进制，重试均退出 0。原始首次、重试记录和二进制摘要均在正文清单。
- 2026-12-26 10:56:47–10:57:07 UTC，Codex 实现作者 /root/workspace_author 完成五视角自评，通过。未验收真实产品审批、新建、业务归属与通用撤销、实际模型及四端。

### I1 同版回执和裁决

作者自评、集成自评和两位独立评审均对应上表 Elm51 至 Ivy26 同卷。作者复算 35/35 块并核对 25 项补充依据。集成方核实 35 块清单与主仓相关代码和消费者。A、B 为未继承对话的两名 Codex agent，均独立核实整卷长度、摘要、35/35 块路径、顺序和正文摘要，通读第 1–2,963 行，从产品、架构与 API、Rust 工程、测试、外部使用五个角度明确通过。两方均只读该卷，D1 对照和运行证据据卷内差异与日志，未独立重跑或核实卷外锁文件和二进制。无评审中断、失败或漏块。DeepSeek 与 Kimi 仍暂停。

| R2/HOST05-I1 回执与实际身份 | 2026-12-26 UTC | SHA-256 |
| --- | --- | --- |
| self.md · Codex /root/workspace_author | 10:56:47–10:57:07，作者自评通过 | `b0f0f5105a37a9fc2d854b28a9418610859ac5b6d4c5ae33855d3e59ae3b571a` |
| integration-review.md · Codex /root | 10:57:05–10:57:24，集成自评通过 | `b20dff2298ae6c46260bffe22179778f13c779bdbcfba714cb76e50e771ae70e` |
| agent-a.md · Codex /root/edit_i_a | 10:59:18–11:00:07，明确通过 | `6af061041685b26d33d9358bb4f0eb88453fbd47106986915f13a35e3ae73fa5` |
| agent-b.md · Codex /root/edit_i_b | 10:59:25–11:00:16，明确通过 | `64b9fffe46d9d89960a0f686206ec7f46983346f93ca958236dd325b111f9bfa` |

- 作者和集成方确认同一脏文件按原坐标修改多处，普通和精准提案共用同一快照与 plan_from。通过执行前复核和协作锁降低过期写入风险。采样按文件先后完成，不能排除不遵守锁的进程在末次核实后改写。
- A 确认写权仅来自准入，重读、弃案与见证的关系清楚，Git 索引仍须单独核实。B 确认边界与净变化检查、取消、同步失败和后写冲突，另从示例预期字节独立计算 SHA-256，和两处示例输出一致。两方均认可不凭计划版本复用批准。
- 无阻断项。接受在 Linux x86_64 受信宿主内对一个已授权的既有文件生成精准提案并复用已有写入机制。上层仍须绑定调用身份、原片段、源、权限和完整展示。Coding 接入、真实审批、新建与跨文件、跨会话撤销和恢复、任务 A/B 及 P06 整体均未由此关闭。

### I1 后独立补证与建议处置

2026-12-26 11:02:44–11:03:08 UTC，作者在 R2/HOST05-supplement 运行 `bash verify.sh`。project 的 src、Cargo.toml 与锁文件逐字节对应 I1 独立工程，格式与补测目标严格 Clippy 通过。下列证据晚于评审，单独计数，不改变送审版或主仓测试数。

| 补证 | SHA-256 |
| --- | --- |
| files.sha256 · 80 项，含三份副本源码、差异、补测与日志 | `660c6f2d1c372ab4a908786dd0b3bc91e7cd733a222acc614183a509d922ddba` |
| results.log | `4415782abae6d21b7d8e653fdab04aa80bd6ca8ef850d5aeaaf07c81685919a1` |

- 采纳 A 的两条建议。project/tests/approval.rs 一项通过。价格和税值之间保留 25 行用户内容，独立断言两个差异块各自的删除行和新增行。具名片段数组随源保留到模拟异步审批后，另核对会话、调用号、目标、指纹、片段、版本和展示，拒绝不同调用号。核对全文、实际写入字节与完整回执。补测初版误将块头的范围当作删除行，见 approval-first.rs 与复现日志。跳过范围头后按原预期通过。已审示例保持原版。
- 采纳 B 的末次取消检查建议。instrumented 在测试配置下于构造 Source 后、末次 active 前触发取消。该项返回 Cancelled，另用新令牌成功取源。mutant 只移除末次检查，同一测试按预期因交付了 Source 而失败。见 hook.diff、mutant.diff、hook.log 和 mutant.log。仅计插桩测试一项通过，反例不计通过。
- 采纳 B 的读取故障核实建议。project/examples/read_fault.rs 对照一次，在 edit_source 和 plan_edit 各自读取正文时分别注入一次 EIO。两次都返回 Denied，均未交付结果，未执行写入，故障解除后取源与提案成功，字节和输入指纹未变。见 control.trace、source.trace 与 plan.trace。W01 的 read_input 将 read_to_string 错误统一映为 Denied，诊断可能误导调用方。区分无效文本与底层 I/O 涉及所有共享读取路径，留待 W01 维护时统一复审。本轮没有改变其错误语义。
