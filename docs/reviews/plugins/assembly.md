# PL02 · 整组发布静态声明

[基线与下游义务](../../baseline/plugins/assembly.md) · [黑盒设计](../../proposals/plugin-assembly.md) · [前一节点 PL01-R2a](manifest.md) · [逐包台账](../README.md)

## PL02-D1 · 设计通过

责任包 Harness 插件，PL01-R2b 的独立声明装配，覆盖 P04.1、S06、J07/J13/J25、任务 B/C 的装配环节。对照 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f` 和 Rust `336b9604a9877a9a4287663483d7e49f885d4db5`，涉及路径见基线与 scope.txt。独立原型复用当前 Foundation、声明预检、手动注册与回归套件。未修改工作区实现。

归档 `/home/chester/.codex/visualizations/2026/12/25/01a2ada0-e19f-78f1-9225-093efc874989/R2/PL02-D1/`，共 28 块、3,479 行、147,642 字节。按 files.sha256 复核全部送审文件。

| 归档 | SHA-256 |
| --- | --- |
| request.txt，正文和五视角问题 | `623f09280e3cfd4b5af0ddb4f18d84449b57ee9ecdcbc41b1c57e7c1243afd6c` |
| files.sha256，逐文件清单 | `a3a816783a0bc47e41cb922b079e313f7fd4096895b6b29cb472eeda7a7690fa` |
| results.txt，原型验证及退出结果 | `54191dd8d00f2ccd7bcfac44aece281262e58803fa3d579eb8ea1d54e96a2292` |
| self.md，Codex 自评 | `19756f7c72d200c498c697ea42f060f94876ff05881fdb7a681dc8c6bbf4170a` |

2026-12-26 05:19 UTC，独立工程通过 fmt、全目标 check 和严格 Clippy、33 项测试及全部 5 个示例。10 项新测试覆盖受检快照、位置数组、来源/修订/操作、授权集合、依赖者换代、跨会话和旧计划、产品拒绝及取消、单项切换和空组移除、含内置项的 128/129 预算边界。其余为 21 项旧插件测试和 2 项 Foundation 测试。阅读室示例使用同一已启用的工具查询公开笔记及被拒绝的内部笔记，另一示例验证预算拒绝保旧、换代、撤销与卸载。静态声明没有进程或异步释放任务，未以此证明实际资源清理或模型接入。

2026-12-26 05:20 UTC，Codex `/root/plugin_author` 五视角覆盖全部材料，设计自评通过。确认单项入口的兼容范围和整组迁移边界。实现轮须补最大组合、同文换源、实际内存释放及回归。PL02-H、PL02-G 与 PL01-R2c 的消费者仍待汇合。按临时指令暂停外部 MCP。

两名新评审者分别独立通读 3,479 行并核验 28 个原件，首尾词 PL02-D1-夏荷-28、PL02-D1-春晓-61 及请求摘要相符。均依据同版卷内证据，五视角覆盖完整，无中断、遗漏或阻断。时间为 2026-12-26 UTC。

| 尝试与结论 | 回执及 SHA-256 |
| --- | --- |
| 05:21:40–05:22:27，Codex 新 agent A `/root/settlement_assembly_a` 通过 | agent-a.md `eaab3a598bfca38640211cd314b9b313218faa94f7c914bfd392d8f05f37ff31` |
| 05:22:37–05:23:10，Codex 新 agent B `/root/settlement_assembly_b` 通过 | agent-b.md `2cdd14b373bb707520513ffd9715129ede3cdf7603606cdb6660b928e40eaac9` |
| Codex 集成复核通过 | integration-review.md `ce9444f9a1695827cf4582299bbae4d6b61a985e1ff5587bd4452e36b46bf5ea` |

PL02-D1 同版三方通过，进入正式实现。采纳 A 关于展示替换差异、明确策略锁持续到发布返回及补验空组的建议。采纳 B 关于说明无法重取原件的处理、明确独立授权来源、证明共享数据释放及补验失败单项操作的建议。两方共同指出的同文换源和消费式 prepare 诊断在实现轮验证。当前不引入从活动组复制快照的入口，避免绕过已批准的重新选取要求。实际产品的写者与授权关联、计划总量和期限由宿主落实。PL02-H/G 和 PL01-R2c 仍须验证真实运行和跨端行为，不能以本节点替代。

## PL02-I1 · 正式实现待独立评审

[使用与内部设计](../../design/plugins/02-assembly.md) · [装配实现](../../../src/harness/plugins/assembly.rs) · [契约和边界](../../../tests/plugin_assembly.rs)

Rust `20d90ce05558aae919bf173363502f5362e40427` 加清单中的本模块改动。与 D1 同级归档 `PL02-I1/`，共 32 块、4,120 行、184,722 字节。独立工程 isolated 的插件源码、Foundation、公开测试、样本和五个正式示例已逐一与主仓核对相同。D1 十个装配契约测试按原字节保留为正式测试前 12,700 字节，另追加五项。两个 D1 示例按原件另行实跑。

| 归档 | SHA-256 |
| --- | --- |
| request.txt，正文和五视角问题 | `a8dab6ac5edbe7d33ea139479c6fabe0d67f966702a835d5703ca2763d2ecaa2` |
| files.sha256，逐文件清单 | `9a4c65dc4bb48ed5d981862e1c0e67dbfac63a00202b2b289054968c9ad05ad7` |
| results.txt，独立工程运行与故障边界 | `9c2293cc4214106711d21d165919c468d380303f442be403f9da0ac39798823f` |
| workspace.txt，主仓模块验证 | `47b428abf0059be9b08bcd18304163f195abe0e80291278f56e5f1b47a2d04f3` |
| self.md，Codex 自评 | `dcc48ecfe5faa6d483a9979cb75e70dec4c7417d3f99cf9571842e9910917342` |

2026-12-26 05:27–05:28 UTC。主仓 rustfmt、4 项插件内部测试、15 项装配测试、18 项旧插件回归及 5 个示例全部通过，构建锁等待后均有实际退出结果。隔离工程通过 fmt、全目标 check、严格 Clippy、严格 Rustdoc、39 项测试（另含 Foundation 2 项）及 7 个示例（另含 D1 两份原件）。主仓并行的其他改动未纳入送审，全面回归待汇合。

- 采纳 D1 的兼容和失败反例。首次发布空组后五个单项写入口全拒绝，strace 核对拒绝前未访问目标文件。位置数组统一拒绝。单项变更失败后待审计划仍有效。已发布多包的卸载被拒时各原句柄仍有效。同一原文换到另一个真实目录，旧来源不能签发许可，换代后旧句柄失效。
- 两组各 64 个包、每包 65,536 字节和 32 项贡献，在完整上限下成功替换。内部 Weak 验证原件与解析值在放弃、提交拒绝、替换、移除和会话销毁时释放。旧句柄与未用许可不占用已退役快照。仅覆盖静态声明，不代表 S20 实例回收。
- 正式示例按独立核准的来源与摘要授权，并展示同 ID 变更前后摘要和工具集合。文档补充原件丢失、消费候选前的诊断、并存请求预算、外部策略锁与重新授权的责任。实际产品接入与使用差距仍见 PL02-H/G 和 PL01-R2c。

2026-12-26 05:29 UTC，Codex `/root/plugin_author` 完成五视角自评，确认本节点正式实现通过。两名新评审者尚待同版确认，实施轮未闭合。

```text
评审人 /root/goal_plugin_impl_a（Codex 独立评审 A）
开始 UTC 2026-12-26 05:30:13
结束 UTC 2026-12-26 05:30:55
评审者为 Codex /root/goal_plugin_impl_b。开始于 2026-12-26 05:30:47 UTC。首词 PL02-I1-栖松-43，尾词 PL02-I1-溪桥-97。实算 request.txt SHA-256 为 `a8dab6ac5edbe7d33ea139479c6fabe0d67f966702a835d5703ca2763d2ecaa2`，184722 字节。逐块实算并核对 32/32 一致。契约文件前 12700 字节实算 `12e65207c20110b7b2b3d08b96caa103d5426876c139e197e641003a37bd0142`，与卷内 D1 清单一致，两份 d1 示例及基线与提案也吻合。
结束于 2026-12-26 05:31:36 UTC。
a8dab6ac5edbe7d33ea139479c6fabe0d67f966702a835d5703ca2763d2ecaa2  request.txt
92fd7c45dabb48735cfeae7777749227fbdd58878db2c54c8798d800affc0228  agent-a.md
5e87be783909cef38100d4ac802eb93b4ba24bf83fee804a6c1511ff41472128  agent-b.md
dcc48ecfe5faa6d483a9979cb75e70dec4c7417d3f99cf9571842e9910917342  self.md
38835e368f7ef73ec9ec851dd79649f120c1ccc53f72e30a7c9561b7ee3ed79c  integration-review.md
86d6dd9b35b50e13803a3e8d87666fb78537e0972a790d5f0a176f6064cd3408  more.rs
c55a0729290d1005a0f350516b07e8e34d6573a3de88f3e6e0f1fded1d0a3803  extra-check.log
d0efecbd5d32cea2959e79a34bf5914ddf9397ab8a9c04de79212a062aeadea3  first.log
b802bae2eb49d961a9c40368db6d2c547551678d28b0d961f20186861a7ba644  first.rs
```

两名独立评审者对实现轮均明确通过，各实算 32 项摘要和原始契约。确认本节点的原子发布、换代失效与卸载。补验删除已发布本地原件后，重新检查失败，旧路由仍可解析。发布空组后旧句柄失效。第一次补验误用借用的 Source，Rust 拒绝在持有借用时移动候选。改为由计划访问选中的同一来源后通过。旧预检指南已纠正位置数组描述，索引标明来源只用于有权查看的本地终端。PL02-H 留验原计划授权和完整策略锁，PL02-G 留验实例回收。
