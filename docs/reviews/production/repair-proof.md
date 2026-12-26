# CP02 · 一次修复如何证明自己的结果

[上游、旧实现与实测](../../baseline/production/repair-proof.md) · [候选 RP1–10](../../proposals/repair-proof.md) · [交付阻断 F08](../coverage.md#f08-修复结果的归属)

**设计轮未通过，F08 未关闭。** 四版均缺 DeepSeek、Kimi，[外送限制](../hosting/private-state.md)仍在。冻结原件收录每次决定、原型、历史证据和复验。D1–D3 作者为 coding_proof。D4 该代理在完成初稿和前六组试验后被内容安全检查中止，没有签署 D4。主会话接手只读状态核验、重构和工程检查，核对已有原件后独立自评。每版自评后均由全新 A、B 分别审阅整卷，未执行正式实施或验收。

## 为什么连续退回

| 版本 / 两位评审员 | 意见与决定 |
| --- | --- |
| D1 · design_a47 / design_b47 | A 通过，B 退回。采纳 B 的短记录反例。缺少复测的取消流程若强行提供完整步骤，就得编造并不存在的结果位置。改成区分尚未请求、提议、已决定、已有结果和缺少收据 |
| D2 · design_a50 / design_b50 | 两人均退回。前缀互相矛盾却能肯定未批准或已拒绝，可能误导用户重试。采纳整条核对。三组真实短流程各在三个时点查询。保留 D3 初次输出中断记录，只用另起的完整比较作判据 |
| D3 · design_a54 / design_b54 | 24 组冲突和单独已写的反例、6 组合法对照均已核对。两人仍退回。审批待决定却成功结束、批准未落结果却直接结束，同源且位置递增也不合法。采纳按结束前状态和队列核对的意见 |
| D4 · design_a57 / design_b57 | 作者及两位独立评审对受信单次修复的只读设计限定通过。D3 在 90 格中 12 格错报。D4 初稿和最终候选均用原 Session 验证 180 格，包含 36 次拒绝，另 6 次修改结果位或内容均阻止签收。合法结束和足够的修复证据分别判断 |

## 逐项复核和边界

- D4 以 candidate/sdk、candidate/revised 为准。严格 Clippy 首次拒绝大错误返回的测试闭包，改由调用处包裹结果。Crapper 初稿 4 个函数达到 10–13，分开处理决定转换、来源、批准输入与复测后，23 个具名函数最高 9。Dryer 未报相似度达到 0.8 的候选。初稿 5 个手工变异和候选 3 个工具变异分别检出，候选的 19 项契约测试、单项回放、示例和误引上层拒绝均有证据。共核对 32 份构建清单。
- A1、B1 采纳来源限制。夹具使用固定位置、调用与额外队列项，不能直接解释任意日志。Coding 与 H-07 接入前核实真实队列消耗、观察、损坏、撤权和跨次恢复。W-03、W-04 须对实际安装、启动和收尾提供独立依据。若来源不可证，保持未知。
- A2、B2 采纳配置限制。两个 audit 实际读取两份配置，各自从副本验证原始失败及目标字节更改，再修改规则得到过期结论。纯状态矩阵的输入固定，在第二目录运行不能算第二个提供者。引入实际执行者时由 Coding 与 Hosting 用真实材料复验。
- A3、B3 采纳工程限制。候选 lib.rs 和 prefix.rs 的 LLVM LH/LF 为 117/118、156/156，逐条 DA 为 112/112、150/150。前置检查已拦下同一种错误，重复判断的错误映射闭包未命中。未作分支覆盖承诺。SDK 正式实施前复查重复求值、检查顺序和覆盖。
- B4 旧依赖、上游及构建制品仅按卷内证据核验。实际工程、工具和四端均需按同版候选独立验收。只读查询的通过无法修复正式服务已经复现的错误签收。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
54abe6fff957612eb2b3e13531f6f05dbc0ee34f48a8f3844ffcd854252c7240 CP02-D1/request.txt
dd0fee249924b7e590697cc985c6333c03ba20b38a6168f8161e04729c2f80cc CP02-D1/ranges.txt
7450b0185ee2f5d345aabde182ced2fd1d1e35267684c396979d47634a6e68f0 CP02-D1/files.sha256
ac8e698953a798b01eeef92e8da3c77938976a05670b0d542ee800d1ca341468 CP02-D1/extra.sha256
bdee7b1d109aef637a4f9a8621aaf2ced1fda893dc4c61cbff924c5e609c2ce3 CP02-D1/self.md
51b9f969ef381915994c093e1906e6d2d3b86e55042b0b823862107e52aef3fe CP02-D1/design-a.md
dde311bc696015d09f44f5a5597482fc2a60b3f182c56bcfc073e2db18245661 CP02-D1/design-b.md
c26a0d711f2e7b542e32435c07d41111a0146462912d97ee4ba83d68ea2c0518 CP02-D2/request.txt
bafb8d31fe2a17208e54bc8af7aa0fe70c04c31635f11588284b4e894d76129e CP02-D2/ranges.txt
618340fe8bfe784b85f836a4e6601a4a34e03e42cc88610f06a8a93a7c6c4162 CP02-D2/files.sha256
7be05f39ff34ad20a016c58565fc00d44ed7c9a7ed488b57a4437357b3e202ae CP02-D2/extra.sha256
53e41ece003cd8df680e8bbd1e76ba05e9c70cb0438f568ad7fc275f07e7b02b CP02-D2/self.md
6741221161487c7044f69de5ebbd7a869a9e7d722122a43ab9f006fc179d568a CP02-D2/design-a.md
a46be09942df5556f124d079fd2dcbab945c661866b28b05080eb1852241ee79 CP02-D2/design-b.md
8bcc865c55dcab61f79b4035d987978560062d19e4bbfdbf04b85c28dea9588b CP02-D3/request.txt
0a9584235c13e6d904bffb32a599e99704ab151ab3a823b72bf541993c475417 CP02-D3/ranges.txt
8bb00fbb2b558e6b61e6148870a05fdb54706a17d7f5082cd28a4cff6b16bd14 CP02-D3/files.sha256
9373906fa7c1aa43363b70576bdd23d6429855138265d8dfac708d5afd354dd6 CP02-D3/extra.sha256
33f86f0dc092f30b1f063aa2f297d2bc42c6dbe873278a1b2a64bfb305aea9b0 CP02-D3/self.md
dd7d76240dc41f3e9a94c6608fb06f9d1ab463a647fdb7b0f41be9b56d8b7b70 CP02-D3/design-a.md
88b994ab8a9619cfb8c340660b99191a8652959d3f44a294d48e8483c23e1afe CP02-D3/design-b.md
ac4453c83a537cf1a159c99b272710c3d4ccde8633699aca8de963bcebcf2b88 CP02-D4/request.txt
9266ae16513cefa6ce54143b562bf1ef1bf61decf7db4beaeb40f094388f9318 CP02-D4/ranges.txt
0caeaefe6ccdf9e2c90ea1a992d863f359f99b357a5d1e7d771bb7d2dfad80ce CP02-D4/files.sha256
adebd151d941e4a2a5631610978177f82612df84b5d387d4f5ce4f977d33b451 CP02-D4/extra.sha256
45b295ad0d6045783665cbc438861af4d2c82f287423358b35305237cef23d2c CP02-D4/self.md
aec31a9dcfbe976284a63d694f494574cf634285419a51f6a342cf10f6beab6b CP02-D4/design-a.md
5f5657e33bd7e7914bdf4723d559c6452c3b27fbac570d3faa2f5f400f9e986d CP02-D4/design-b.md
```
