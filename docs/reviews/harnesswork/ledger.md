# HW01 · 工作受理、来源与只读重建评审

[现状](../../baseline/harnesswork/ledger.md) · [黑盒提案](../../proposals/work-ledger.md) · [台账](../README.md)

## HW01-D1 · 设计轮通过

基准 Rust `224662b23be6eff1246ea3eec20222ab2a9b4870`，上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。工作区外证据目录为 `R2/HW01-D1/`。scope.txt 逐项列明来源、版本及摘录。prototype/src/method 的三个文件与基准中 M01 一致。未修改主工程源码。request.txt 包括问题、SHA 清单与 14 块正文，逐字节复核，无自评或其他方意见。

2026-12-26 05:03 UTC，独立工程在 Linux x86_64 上离线通过格式、全目标检查、严格 Clippy 和测试。HW01 有 10 项公开测试，另有 1 项 M01 内部图测试。work_ledger 调用 M01，按候选顺序投影，登记来自两会话的同号提交并在释放写者后读取。work_cut 取回丢失回执，拒绝缺尾旧副本，再从原账本读到完整截点。两例均实跑，退出码和脱敏输出见 results.txt。

2026-12-26 05:04 UTC，Codex（`/root/method_author`）先独立自评通过，五视角详见 self.md。受理操作、目标批次及工作身份分别核对。同号参数变化、跨账本混接、来源复用和缺失截点均拒绝。工作层不依赖 Method 类型。拟在实现轮补完整交接容量、争同一截点、索引及成本验证。真实权限、来源有效性、后端冷读、履约生命周期和交付结果另按基线验收。Codex 集成自评确认通过。两名新建 Codex agent 均对同一请求的 2065 行、14 块正文实算核对首尾与 SHA-256，五视角均明确通过。无阻断、中断或遗漏，静态核对卷内执行记录，未另跑。未调用 DeepSeek 或 Kimi。

### 材料 SHA-256

```text
adb84fe2869a04732c0ce576aea8c9476d44c8d4e18800b58297cc6629eb2d6f  request.txt
df6a1a5bb0f4bc3bbcd30b4ae782c1ab4ed3cbe565ac4c07fbf050bc8117a385  files.sha256
82feeabc25c551ef28c82dcbdbc6192e6af075934e95dae211d21248716169eb  self.md
4e8f115740a123ca3666f015f1c9d0f9a47bef7ac7504a9d81eaac6639083cb2  scope.txt
03fa325eaf83868fda04777689f69484e29a3360db44c3639165eca0b2d027ec  docs/baseline/harnesswork/ledger.md
9d3f3322a1ae22e83c73e263bdf543aa63ad1843c12f9a7f1524b2c9dec8a79f  docs/proposals/work-ledger.md
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  prototype/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  prototype/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  prototype/src/lib.rs
df1255a210438eed85e84d1503adea37317c9af09af84a084d7b99eaf3b11388  prototype/src/harnesswork.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  prototype/src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  prototype/src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  prototype/src/method/graph.rs
e0d647d03c630f0b8aaeb37acd0aa504a20baae89d468d46bb5f9607bf8e6cfa  prototype/tests/work_ledger.rs
17ecf888590b216bb3e8ea612b05539ce421d2b1c4db6e428e6f30e5a480e4e7  prototype/examples/work_ledger.rs
0c965d37b8ca60feb0d5f138175baa030470b1f12e0a793e09f5aeb5999bc335  prototype/examples/work_cut.rs
0b5663e2759b70a5c4526ba80aea91f7dd808f02ce9068a56204e3ddd2645380  results.txt
```

### 独立回执和决定

| 实际身份及 UTC 时间 | D1 回执 SHA-256 |
| --- | --- |
| Codex agent A，`/root/hw_ag_a`，2026-12-26 05:06:21–05:06:52 | agent-a.md，`6d5a255245e8a1451bf60cc320fc43bf2505ad60e2f7875ab826234886e2f51f` |
| Codex agent B，`/root/guard_work_b`，2026-12-26 05:05:32–05:06:05 | agent-b.md，`a5ff01201a7af100fc17cf05f47f5e1899cea3eea0f5ec8df5037dee173eda95` |

1. 采纳两方建议。正式实现用索引避免逐次扫描历史，拒绝路径不得改变任何索引，按实际内容复制以免长期保留输入多余分配。补并发争同一截点、两个工作合计满交接数、129 个来源及同一来源跨工作各自有序的检查。
2. 采纳两方示例建议。展示工作、批次、截至序号、完整来源及版本。找回旧回执时考虑账本已经推进，按独立回执安全截取前缀再重建。
3. 采纳两方联调建议。提前核定可用会话分支，名单外的新会话不能静默接手。实际桥接核实原库、分支祖先、记录版本和绑定失效，分支共享祖先不能重复计作独立证据。工作账本保留引用，实际验收仍归产品。建议不改变已审语义。

## HW01-I1 · 实现轮待独立评审

[使用说明](../../design/harnesswork/README.md) · [内部设计](../../design/harnesswork/01-ledger.md) · [公开入口](../../../src/harnesswork/mod.rs)

本轮主工程验证开始于 Rust `de137be00769177f5fd0a81035e9b21555285eaf`。上游、原有投影和 M01 模块沿用 D1 同版。主工程 Cargo.lock 按该提交定位，未增加依赖。证据在 `R2/HW01-I1/`，完整 request.txt 包含同版 24 个正文块，逐块提取并与原文件及清单核验。独立与主工程的履约源码、M01 依赖、最终测试和示例完全一致。

2026-12-26 05:11–05:12 UTC，先在独立工程用正式实现原样复跑 D1 的 10 个契约测试和两个示例。按设计意见更新两个示例，保留测试原件，差异见 comparison.txt。独立工程通过格式、全目标检查、严格 Clippy、测试、两个示例和严格文档构建。另用 rustc 直接编译 src/harnesswork/mod.rs 验证仅依赖标准库。主工程只检查相关格式、库和指定目标，严格 Clippy、测试和两个示例均实际结束且退出码为 0。未做主工程全量回归。

两工程 HW01 均通过 10 个原契约、4 个边界与并发、2 个内部测试。独立工程另运行 M01 原有图测试。两个工作合计 16384 次交接，超限后仍可按原命令重取回执及完整回放。核对 129 个来源被拒绝、两个工作共享来源但顺序独立、同一截点真实线程竞争仅一项新写入、出错前后索引与原始记录一致、调用方额外分配的容量未被保留。work_ledger 输出批次、来源版本与工作截点。work_cut 在已推进至序号 2 后按原回执读取截至序号 1 的历史。

2026-12-26 05:13 UTC，Codex（`/root/method_author`）五视角自评通过。实现保持工作层独立、已确认历史不可替换和先校验后提交。说明书列明名单冻结、真实来源及共同祖先复核责任。原提供者、真实权限、后端确认、生命周期、执行与验收仍待后续实现和联调。两名独立评审待完成，未调用外部模型，本轮尚未通过。

### 实现材料 SHA-256

```text
e55deb18cd9034b641c82b6d90acb5476144a11320599c630faf1bee3a15d256  request.txt
61a56c0600da4923d251d9e7f0172a8c90b67d057a8982d20ae80491302e01dd  files.sha256
7e009fe7ecaad22ff769baa3ac7e6c81ecfabe8aa3ecd2ee0361e1668476aa56  self.md
4e8f115740a123ca3666f015f1c9d0f9a47bef7ac7504a9d81eaac6639083cb2  scope.txt
03fa325eaf83868fda04777689f69484e29a3360db44c3639165eca0b2d027ec  docs/baseline/harnesswork/ledger.md
9d3f3322a1ae22e83c73e263bdf543aa63ad1843c12f9a7f1524b2c9dec8a79f  docs/proposals/work-ledger.md
1185176801a5cdf1ab2513d1bedb9c58eb0c123b250bb958c95e7b20878c8faf  docs/design/harnesswork/README.md
ff4c49acce2742a8d117a798a6722584a59ba00659c235416feb4b2219aca92a  docs/design/harnesswork/01-ledger.md
0cc4024ba6b0df62fcc8cd30ae64a3a57be0c3a7a416a7e819d03693285e50c8  comparison.txt
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
4a6e9252caa41cb92156d635d1fc47815128d0ef67879a57b3c4f1f378398297  src/lib.rs
94c765c14ad96707bb4bd0054f5ff53a336f9169b6cd4657d411ad0e4c3d14a4  standalone/Cargo.toml
690fe3236a96b2722764582a5b4fb9a7db833a8983e84abf617280b87bccf42b  standalone/Cargo.lock
506eefae9d441bcb1a58e52227794ad75e862f55eaecbb608bf75a46261e109d  standalone/src/lib.rs
36c7814d73a61db5328bb5d3191353eeac897146f625fa3799859a63bcb1b804  src/harnesswork/mod.rs
6fe6fe0cb226aa6c99f468950c11919e04c0f5f4240d8a624bbfc2c6f85d5dad  src/harnesswork/ledger.rs
0758fe4bda597cee026af71d88c2a4825fda3d78fed4cb16f1457f39c82d1e62  src/harnesswork/ledger/tests.rs
78c6ef75f009ab5af8fec7c4dfd033919134194bd6308b708b2d906802495455  src/harnesswork/view.rs
8315085fb043bd4f34000def9174efc0eeff2ae5698b0cf897deb55c29802332  src/method/mod.rs
e60e941f91af5acaee349563293d1d1bb81bcab114a67d367d4d8308d3feab2f  src/method/validation.rs
330d026cfd33cd22bfe09f329f72bbb267b22db1586597e8182d6c27e06c1a04  src/method/graph.rs
e0d647d03c630f0b8aaeb37acd0aa504a20baae89d468d46bb5f9607bf8e6cfa  tests/work_ledger.rs
a12f1a72975b8ce5ea8c3a27fef7c371d8e8bc30366fdbe924db79c7f30db60b  tests/work_limits.rs
b2c8a71c8d22e7daa39f4d6777e68afe562bc29640270d10d6aa72f34c87282b  examples/work_ledger.rs
c928c34b1b8f4ca471d405b9633703c826844d562e8cc0729117d9d11086c282  examples/work_cut.rs
0a3ece936c3397db5758bfa5c04579d617b21b8a4d02b6a22ce8840dfaf30fce  verify.py
894a93987e9834bd0bfdb07faee65b7e19a41f4877614210acb43e6b094acc5f  results.txt
```

```text
评审者为 Codex 独立 agent `/root/guard_hw_i_a`。UTC 开始于 2026-12-26 05:14:24。首尾校验词 HW01-I1-玉兰-31、HW01-I1-鸣泉-73。实算 request.txt SHA-256 为 `e55deb18cd9034b641c82b6d90acb5476144a11320599c630faf1bee3a15d256`。分段通读 2892 行、132119 字节，涵盖 scope、基线、提案与两份设计、差异、主工程与独立工程清单和入口、独立锁文件、HW01 与 M01 全部附卷源码、单测与两套集成测试、两个示例、验证脚本和日志。首次摘要切分未识别中文卷尾，在最后一块报错，改用本卷尾标后重算全卷，24/24 块与清单逐字节哈希匹配，无缺项、未读或评审中断。仅审阅本卷材料，未运行工程。
评审结束于 2026-12-26 05:15:03 UTC。
**通过。** 本轮未发现阻断。身份为 Codex 新独立 agent `/root/hw_ag2_b`。开始于 2026-12-26 05:13:54 UTC。
结束于 2026-12-26 05:14:33 UTC。
e55deb18cd9034b641c82b6d90acb5476144a11320599c630faf1bee3a15d256  request.txt
c0ed846f830334470cc694bb1e2d65148874df6c1e41949ed02360c266aa612f  agent-a.md
eb5251c6d6516300c5b02039f6dae558ea21c9451dbeebe2ccc06a42024b2dd4  agent-b.md
7e009fe7ecaad22ff769baa3ac7e6c81ecfabe8aa3ecd2ee0361e1668476aa56  self.md
582078a5095c3c4a7758b8779bb48fbfa6a72c8f6ad37668c128be400940d581  integration-review.md
27f2014fbe6597aa905cdc448d9671ff3648b1930535a9ce9d8d3d653adcc666  more.rs
dfc6474c8fc87eb0695dc072aca9eba78f822c24f63a800a819c5ed775dc9fc7  extra-check.log
```

HW01-I1 通过。整合自评与两名独立评审均认可受理、引用与历史重建的边界。两方各自核验 24 项原件。A 调整中文尾标识别并完整重验。采纳两方补验意见，独立工程补跑原 4 项限额测试及两个追加用例，均通过。一个工作可以独占 16384 项交接，拒绝新增后仍可重取最后回执与重建。不同目标使用同批号、不同存储使用同位置时均能正常交接。示例中的 zip 用于固定两阶段和两份来源，扩展至运行时可变列表须先校验长度并按角色关联。后续另验持久恢复、权限、事实新鲜性与交付判据。
