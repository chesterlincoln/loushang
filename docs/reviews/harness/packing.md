# HC01 · 上下文装配

[依据](../../baseline/harness/packing.md) · [公开契约](../../proposals/context-packing.md)

## D1

Codex 对 78340a05398a4fb90a910c7e08a5966b7016e81ad525ea8aaa8d2fd431777db7 自评通过。固定组与可选组区分完整，产品自选预算和边界。API 借用不透明正文，超限分支没有选取方案，观测需另核新鲜度，不能把遗漏交给模型当作完整事实。原型每次重扫并反复求最大值，正式版应一次聚合，稳定保留来源序并实测上限。独立七项、检查、Clippy 和示例实跑通过。使用者能识别省略和溢出，摘要与持久恢复仍需后续验证。

```text
Codex 新上下文评审员 `/root/packing_git_a`，非外部模型。开始于 2026-12-26 09:55:45 UTC。只读本卷 request.txt，分段覆盖第 1–548 行，23,231 字节。首词 Water18，尾词 River81。实算整卷 SHA-256 为 `78340a05398a4fb90a910c7e08a5966b7016e81ad525ea8aaa8d2fd431777db7`。依次匹配路径，去除每块额外换行后逐个计算字节摘要，清单 8/8 相符。已读基线、提案、Cargo.toml、lib.rs、context.rs、契约测试、示例及 results.txt。验证数字来自卷内，未另行运行 Cargo。
结束于 2026-12-26 09:56:10 UTC。
身份为 Codex 新会话独立 agent /root/packing_git_b，无继承对话。UTC 开始 2026-12-26 09:56:13。首词 Water18，尾词 River81。实算 request.txt 共 23231 字节，SHA-256 为 78340a05398a4fb90a910c7e08a5966b7016e81ad525ea8aaa8d2fd431777db7。
UTC 结束 2026-12-26 09:56:38。
d322e8ce48515b014f35701b1f10d47df916ce3389c5a70f57e909eb9eaea4f5  docs/baseline/harness/packing.md
0f04ee0a0aec80b9e7f377dd868ad106af4ef551094d708b4650fddd6dd7cae7  docs/proposals/context-packing.md
78340a05398a4fb90a910c7e08a5966b7016e81ad525ea8aaa8d2fd431777db7  request.txt
94cf85246627dfbd607f10fd2af51b7a97675152f078e14693f687a2597cde5d  agent-a.md
4a2de96ea4b1bb1ff18c90c9325eab06f2e5d9ad0a0d78b35a6901cd755326a8  agent-b.md
43c03840a715ed3f8528e708c0c7833e0ff7e5ec00b1b0e7661679e868820589  results.txt
f1d4488952892ce86cd218d0b0b4de8d4731552838a8a5c451cd109389c8735c  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
```

A、B 独立通过。采纳预计算组排序依据、偏斜大组和穷举对照、锚点与授权前提、合成日志边界及零成本固定组的补测建议。两位均确认不以装配通过代替历史压缩验收。

## I1

Codex 实现自评通过。产品显式处理溢出和省略，真实授权、摘要、计量和发送仍分开。API 借用原内容，不强制可复制。构造预聚合组，排序键按组常数时间计算，标识长度先限制。主仓与独立工程各 9 项及示例通过。四项输入的 8 种连续分区、16 种固定组合、4 组成本、3 组优先级、3 种顺序和 9 个目标共 41472 种场景用子集穷举核实。四个变异均触发错误，复原通过。65536 项偏斜分组单测进程一次约 0.10 秒、14440 KiB，不能推算实际产品开销。示例仅展示合成正文。主仓格式与定向严格 Clippy、独立格式、检查及严格 Clippy 通过。

```text
- 实际身份为 Codex 独立 agent A（/root/context_impl_a），未继承对话，只读本卷，未调用外部模型。开始时间为 2026-12-26 09:59:37 UTC。
结束时间为 2026-12-26 10:00:07 UTC。
实际评审人为 Codex 独立新 agent `/root/context_impl_b`，无对话继承，未调用其他评审或外部模型。开始于 2026-12-26 10:00:29 UTC。
结束于 2026-12-26 10:00:59 UTC。
d322e8ce48515b014f35701b1f10d47df916ce3389c5a70f57e909eb9eaea4f5  docs/baseline/harness/packing.md
0f04ee0a0aec80b9e7f377dd868ad106af4ef551094d708b4650fddd6dd7cae7  docs/proposals/context-packing.md
35ddd74fbc1018f357b5e143337c829d104a089b39f52f4a4da68d62dd1ac76c  docs/design/harness/15-context.md
9136ee6169db831ca5737b0188b3eab984af788ed9db7b9d2770fc129b5c1c44  src/harness/context.rs
ff7fe970720cb9e5513603e6dad9d4e8dce7902f14ff180013e8bad219e7bde2  tests/context_packing.rs
aa1763f9c65570a4351b7fdaa9cf8007406f8c5b6a0d7caaa9c1c8bb00fe202d  tests/context_oracle.rs
a2bf232028c5e6fbcfa6bd660875f728e6dbd5da5ecf93825082826b753bf82a  examples/context_packing.rs
ec9ccb9390d20c085909f6d160b674162a0fa901381af02267203fa1d1fcc906  request.txt
b0bd8507b187bf4279954458e2023473b2a2fd198297551bbdaaeda8423348f2  agent-a.md
7bf7a37d2810786275210390eab24f4d46e8e0b4f39c1979a31c53d2da3498e5  agent-b.md
9c39655399568c2739700283ae4820ab9817ccc940961ce542836e34ae41af6e  results.txt
ef7db4dd916bd3a3c7125eca9897b1c9a24871afdc2066dcc5811ee1ea325a73  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
5328e0d35d9b84cddf679a78afb2f2ddf60593db9fd49a4934518a152d19aaad  mod.diff
c48224864640f012615f8f11b2d4a636607ba6e2d015278738e19d92e7880c0d  mutation.py
9358678466c38a253d445b790058c0b0a4ab4ab80823fed678bf33fea9c763ad  negative.log
5f8191527101bb95f6d2e60cbbc3f736cfc9c2f7888e867992027b20f4b05d6e  changes.diff
```

A、B 实现轮通过。按双方建议补齐公开注释，另验首项观测加非空尾部恰达 u64 上界、最大组名、两种 Unicode 表示互不混淆，独立工程两项及拒绝告警的 Rustdoc 通过。B 关于换模后同名锚点作废和省略处理的建议列入 P01.3、P03.1 消费者义务，当前中立类型不含模型与授权。

```text
c423d898d87762b69995770a7a7d688cb2a9032d7b9cdea3820e477adae19098  boundary.rs
60ad9e8c97c3931c5aec53a3732f9316052460cee8231ceef57af542563d8593  supplement.log
bd2be18cfa60b0d49388ea892cc5b1f44cd869d25b27cc78a2900da258a89a97  doc.diff
9edd3e2bbfe3488bb3b4197a44609183fd3c62f09e47c03e7299d2964b7e5c72  src/harness/context.rs
```
