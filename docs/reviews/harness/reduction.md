# HC02 · 单批缩减与取消

[现状](../../baseline/harness/reduction.md) · [协议](../../proposals/context-reduction.md)

## D1

Codex 设计自评通过。产品有一次滚动摘要、保持旧项与仅预览三种任务，窗口出现省略时仍需另核。协调器不取执行权，单次缩减器及子令牌不授权模型。原始内容按组保护，超额不隐性丢弃。初版要求仅预览的调用者也实现缩减器，借用正文例编译失败，改为显式 NoSummary。独立工程 8 项测试、检查、严格 Clippy 和两个公开示例通过。中止与异常路径的确认限于进程内，不代表外部任务已清理。正式版需核实同步前后取消、并发观察、临界超限、输出复核和未决资源责任。

```text
身份为 Codex 独立 agent `/root/reduce_design_a`。本轮仅依据指定材料，未调用外部模型。UTC 开始于 2026-12-26T10:07:33Z。
UTC 结束于 2026-12-26T10:08:21Z。
评审人为 Codex 独立新 agent B，路径 `/root/reduce_design_b`。UTC 自 2026-12-26T10:08:37Z 至 2026-12-26T10:09:32Z。仅使用 `request.txt`。未调用外部模型，未读取其他材料。
bec4ce3cc0f27c648e5880fa7229ccce207c9220f7a2753ad2221a2e4bc6439c  docs/baseline/harness/reduction.md
db52e1fd869c3793e8be7e329a3196259ebbd5823662fde01fb12505bdf55a5d  docs/proposals/context-reduction.md
35ddd74fbc1018f357b5e143337c829d104a089b39f52f4a4da68d62dd1ac76c  docs/design/harness/15-context.md
ec68665a051b9672e1c401d2afaa872ad8072092adeb2e35f64edf7b6721e9a9  request.txt
de62f9cd95fcc096a65fd341024f503287d527ccbc624787584f7fd4efbc713a  agent-a.md
817436ecce4c1acfa44e556e1a109c764010c31d2df262726322cb40f47d67d7  agent-b.md
e5ba228c59b16296f424ac9b189974475f4c538b683615c47f5b90a38842df0c  results.txt
834e825614ef07bb982510b65f87980e246f430b437d509936c105be3aeb2205  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
cd3bc7acc57999a1a0e10a1bd1dc49b26dc2f8c360684ca6a62687baf13bf986  lifetime.rs
bcb21c2a0f2cd9910e2c9366c9032ab9ab44c4e00de41ec4f1f9f206441973f3  first.log
```

两方设计轮通过。采纳 A 和 B 关于规划只在 run 内同步完成、争用与预取消顺序、取消与完成同轮、具名旧摘要与正文生命周期的建议。另用独立原型复验中间固定组、回调返回同时取消和已占用时第二请求预取消。11 项通过。正式版还要保证回调失败时的取消优先级与仅旧摘要身份。

## I1

Codex 自评通过。上层用一次 run 请求试算，旧原文仍由调用者所有。同步制定分区，只有必要时才按需轮询一次缩减器，实际计量独立重算。独占位置先于预取消判断，子令牌完成检查优先于失败策略，丢弃和展开可释放。公开返回不包含自动提交或执行。独立工程与主仓各 24 项测试和两个示例，独立严格文档与 Clippy、主仓定向 Clippy 通过。测试新增同一轮返回时取消、穿插固定组、异步并发竞争、仅上一摘要替换与 u64 以上超额核对。示例实跑两个不同领域。真实产品仍须检查摘要真实性、角色、未决资源、版本和权限。

```text
实际身份为 Codex 独立 agent /root/reduce_rebuild_a。2026-12-26 10:12:46 UTC 开始。首尾校验词 Water18、River81。仅使用本卷。request.txt 实算 SHA-256 为 `568a6c89ab2e904a9cadd34be6053f04cd8b1c7cd028e97d452235b8f8ee947d`。
结束于 2026-12-26 10:13:18 UTC。
**通过。未发现阻断项。** Codex 独立子代理 B（/root/reduce_rebuild_b），未继承会话，未调用外部模型。开始于 2026-12-26 10:12:51 UTC。
结束于 2026-12-26 10:13:21 UTC。
7d9759576943c6aa69271ee8e4b22a2d6d49f87ff502260663fcbaf47e012cb8  docs/baseline/harness/reduction.md
db52e1fd869c3793e8be7e329a3196259ebbd5823662fde01fb12505bdf55a5d  docs/proposals/context-reduction.md
35ddd74fbc1018f357b5e143337c829d104a089b39f52f4a4da68d62dd1ac76c  docs/design/harness/15-context.md
66ca104a24f19263b5007875ceb9bbb778b304d5447712e681f6725dbeefb1ac  docs/design/harness/16-reduction.md
241e2af39e7d1abce0723b1d51d078415579e94e72da017f0490447e5e4e1aa4  src/harness/context.rs
f5450470a7de01a68494c97b777fc04583cebf1fcfdfb06acddc8a302dc3c8c1  src/harness/context/reduction.rs
a579df5232c6ba53c1c2082d5ab6d82441637771d5951e121d6d652a6c176841  tests/context_reduction.rs
747efa2f88b53af8ff4df0b19ce7817920071bbafb833eb922df921fd08d90e1  examples/context_reduction.rs
7f0333d2741170f14e42e59027b8ac69c02b0b163312e75fa08eedde4720d0ab  examples/evidence_window.rs
568a6c89ab2e904a9cadd34be6053f04cd8b1c7cd028e97d452235b8f8ee947d  request.txt
1e3f1d6cac353b3b35f168ebf36cb4799bc6885e15290d2b127e31ba369bc136  agent-a.md
ba3d70f466a736b0ec3ebd3a543908aac42ee5555121425489015c353f495d85  agent-b.md
9fa032753522cb0a9410f712957b8845d25e7c7f78d9aba59419fbc61d2011c1  results.txt
e29d38e65e48849f579bb530d9a3557812e0c7ab019900c4c081b9cb74ef505f  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
ba7edbb29aaea227ed9723845c07707a3b84e42c0a5000fcd52b36a8834019e0  mod.diff
58e2851a45b4205544d93a15b995ddbeceb1385fee7bb7bc971e29deb8335d70  extensions.diff
03c7f287e652f5ace547052fa53ac5aff2842a6a0f720868cebefde645f2e4d4  edges.log
```

两方均通过。按 A、B 建议，另验总计 10 恰达目标 10 且预留 100 时仍不生成，确认旧摘要和原项保持原对象。示例注释补充同条数重写需新标识，复跑通过。仅生成候选，不授权外发或提交。

```text
45f16024c9fab2d183a9fd06cf900ff26e0e47ae891910729a3cc8fbd5fb6939  exact.rs
0445ae57d60c172c850e4411b6e97cbd70aedaabed234b2ef5c720b13ff7956c  supplement.log
bd1dc7efbcc62bfe5cadb817dd150f5c3ae076357861815e9a8dbc6d941a86f7  examples/context_reduction.rs
```
