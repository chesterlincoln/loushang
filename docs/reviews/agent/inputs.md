# AG02 · 补充、后续与系统通知

[需求与差距](../../baseline/agent/inputs.md) · [外部设计](../../proposals/agent-inputs.md) · [单次运行](r2-loop.md)

在 AG01 的独立工程更新已提交的示例和回归，保留 AI26 的裁剪依赖与锁文件。独立测试作者 /root/agent_boundary_tests 按公开契约写五项故障反例，含 AG01 建议的跨轮余额与重试计次。先单跑，再与优先级、系统消息和重复调用测试合并。该作者未担任评审者。

## AG02-D1

基准 66d25df3f。Codex 自评通过。内存宿主已验证补充先于后续，系统通知不抢后续，整批收尾后才继续。宿主返回已提交而非仅收到，保留原循环的预算、工具和取消负责范围。示例跨两次预算只处理三份输入。隔离工程严格 Clippy、31 项 Agent 契约、125 项 AI 内部测试及三个示例均通过。

```text
# AG02-D1 独立评审 A · /root/ag02_d1_a
UTC 开始 2026-12-26T04:40:24Z
UTC 完成 2026-12-26T04:40:44Z
任务 /root/ag02_d1_b
开始 2026-12-26 04:40:57 UTC
完成 2026-12-26 04:41:21 UTC
e80c49515f2cd6df3c31dbffeaf90785390af36a11d0024996b8e4c5b1dd6ad5  docs/baseline/agent/inputs.md
9642f52e96722cf295e6565d9760b3bf7e8f6dae068cd519adeb0e3a8a7ae8c8  docs/proposals/agent-inputs.md
8ab82340303c4e078b60b8894e7704ce2a6a6a6ac94d467eac9921e3147cde23  request.txt
320864dd86d15582b4f747fe0dd4d02e18f4f0eb4f8856573ba8602b24d57f31  agent-a.md
8bb02fe7402aaa531f2b335b2597397655892226d35839dd5eebd20dfc29c17c  agent-b.md
2e72b2e2897ae3d284094882dd0f284cdc636fcfb9806225419438899c4e1c88  results.txt
039bb1ddbaa8a2f9d2f965fd670496e9d9d2f1596cc9e44202ba5c937a3f9222  fixture.rs
d403139187570b57da7e76b50679114e78c69f02646ff13e4abb0f50f5f67e4a  prototype.rs
d36cd66e08eb80b49cab1f2a3365d76e71a5d16bb702dddde5ea53a2663a615a  inputs.rs
443491e062e3b7d37dbd48cb8dfe022f65770ff148a492725cbb8b30641f44ef  example.rs
00cfc399f6bb56ae78080092882cc7a4ec580fb5c9832d70ac3a80b3b63ad021  module.log
aa8bdc00d462d12d5c2309da56982e2bc6ddcee10dd0cbe2481bc1cda6125fa9  extra-check.log
65fa8949935461d6f26597b0f0e6ca9c391af54b6d323b438e07732806754316  more.rs
15cf0326c8137cfc29ce303362f95e82386e441a3260db567d1f858fb1e3d76c  isolated.sha256
bf04905edfb075cbfee2c59b953d4f2b12b30899f36e2353cc0f02e982e5e757  before.log
```

设计 D1 三方通过。两方确认已提交的输入、工具完整批次、连续预算和兼容性。测试作者提交的五项在合并前跑过一次，只计一次。采纳 A、B 的建议，补截断、Stop、未决之后不取件和批量输入的反例，示例先提交再移除，文档说明续接前提。A 提到的历史配对风险在 P03.1 复核，现有 src/harness/runtime.rs 的 history 在一个 Begin 内仅保留最后的纯文本。持久队列接入前必须验证每份输入与对应答复都能恢复，且不能用末条回复配对首条输入。

## AG02-I1

基准 66d25df3f。Codex 自评通过。每次交付独立检查取消，按来源和当前边界选择输入。入口共享单循环，默认宿主行为不变。示例先保留历史再移除。两个工程各 35 项、三个示例与严格 Clippy 通过，AppHost、治理和会话另 29 项通过。主清单含 HOST01 并行验证的 rustix/event，不为 Agent 引入依赖。上层尚未注入持久队列。

```text
Codex `/root/ag02_i1_a` · 基准 `66d25df3f` · 开始 2026-12-26T04:42:43Z
Codex /root/ag02_i1_b · UTC 开始 2026-12-26T04:43:25Z · 完成 2026-12-26T04:43:45Z
e80c49515f2cd6df3c31dbffeaf90785390af36a11d0024996b8e4c5b1dd6ad5  docs/baseline/agent/inputs.md
9642f52e96722cf295e6565d9760b3bf7e8f6dae068cd519adeb0e3a8a7ae8c8  docs/proposals/agent-inputs.md
ced9ce30a4b0f60fa09089f9d6c136d3fd7ae4df9f9e068b8c34cee378d84394  src/agent/mod.rs
7b232e8e82b9c6fa9b21707012c6e7148179f311367eada08ea1fadfd5584ee1  src/agent/drive.rs
c7e5658ad238452cd6a74bb495e4365c5749df10159ffaf93e38187d9faeceac  tests/agent_inputs.rs
aca2d36697012d17a5aa699eb67d17b6d9d174daa1d219fc438c8b2d844113d9  examples/agent_inputs.rs
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
0917c9524ce250f05b8aa65edc6be0650dc5ce323ed4544b169b6c782e5ddb0d  docs/design/agent/03-inputs.md
57bffd6e99eab61681671fecbe42c5744ea9927779eb79e841b9594350d89c7e  docs/design/agent/README.md
1e051632041349b5daa101fc23734324fd1b85e35e7d8683577c5e17f896f124  request.txt
b39fcaeab692175dc9c0cadbe8663bf25c594108764c2f57bec521414736f662  agent-a.md
f3ce6c89f65a599b1b1693b44d32efdefce23f29bdc4848734359d396dafe6ca  agent-b.md
37734c37dfb536515c5af03eae96dadde71a16ea105dc1f14ff8069a1bff244b  results.txt
c7e5658ad238452cd6a74bb495e4365c5749df10159ffaf93e38187d9faeceac  fixture.rs
7b232e8e82b9c6fa9b21707012c6e7148179f311367eada08ea1fadfd5584ee1  prototype.rs
ced9ce30a4b0f60fa09089f9d6c136d3fd7ae4df9f9e068b8c34cee378d84394  inputs.rs
aca2d36697012d17a5aa699eb67d17b6d9d174daa1d219fc438c8b2d844113d9  example.rs
f2824d31c0f5ec82e64d6a720a6967a58199eb0aab6b6e069498400835be6628  module.log
8949cc5179f342a6e961a9e1de59b9461f0fabb4acd306b44cd61ebe83ac033b  ai-only.log
a200a30573e8a2dddef014d03f0b5a7177f6d190c355ae8b7c845e4f7ed6f5b1  integration.log
7a55a8c98ce98fee0a7b9643cde1d6bb21fc2c96fe3dd68a5ef47874ea8b5e58  isolated.sha256
```

实现 I1 三方通过。A、B 均确认输入时序、工具余量与跨输入去重、错误优先级、单循环及旧宿主兼容。采纳 A 的空来源注释和 B 的旧说明链接，文字修订不改变行为。两方建议的末轮工具返回 Budget 且不再取件与 A 提议的完整回复提交时取消，在 AG03 观察终止事件时回验。P03 继续追踪历史配对。上述 files.sha256 的 Cargo.toml 为主工程（含并行 HOST01 的 rustix/event），isolated.sha256 记录只含 AI 和 Agent 的清单。三个模块的真实联调尚未完成。
