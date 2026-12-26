# AI15 · 外部请求丢失回执

## 设计 D1

基准 079808884，独立 AI 副本。[上游与反例](../../baseline/ai/retry.md) · [提案](../../proposals/ai-retry.md)。候选不依赖 AI14 的超时实现，正式实现前应重新核对其接口，合并时重验取消与尝试控制。首次回环用例见 negative.rs 和 red.log，三个协议一起验证后的连接失败和退避取消见 results.txt。

Codex 送审前自评通过此范围。原先同一个错误可能触发重复 POST，需要可执行的错误分支。新增非穷举错误保持可诊断而不暴露服务端数据，不能保证远端未计费。区分传输拒绝、响应丢失和协议失败。保留 429、503 的旧分类，仅在明确开启重试后使用，无条件优先防止丢失回执时重放。留意代理可能返回不准确状态。回环独立读取 HTTP 请求正文并对照 Recorder，三种协议各两种调用和两个断点，另核对连接失败、状态码、第三方适配器、取消退避和安全跟踪。原型 71 项与 retry 示例通过。真实服务、宿主重启与任务级重试仍须核实。

```text
deepseek | 2026-12-26 02:52:36 UTC | 2026-12-26 02:54:01 UTC | returned
kimi | 2026-12-26 02:52:36 UTC | 2026-12-26 02:54:35 UTC | returned
b671b5f1e2bdda7cbcbc71f0b29decdd7796c1675ec2216ef9f74c4e3d43ab0c  docs/baseline/ai/retry.md
bd8ee6c8340ab81d22ad3e3495f0d60c2bd29b552bdddffbe10957abf22a84b2  docs/proposals/ai-retry.md
f3cff139d9bb7cce9d6f19dcc6bfb7522776a2dafd92b48a75a964e7f0c99581  request.txt
d2e0889c0d4fceb968ae6407c56a820662e65e5668ab0e9dcc342d338f34e38a  deepseek.md
5a45d86e147beb06b72b49644ddd710066783efe35f9644506ee47f6013b4ad7  kimi.md
be7dcefadd1a0700d33dde49cfa62e2859fa1e43b819275bf91b0468f9564262  results.txt
a527365458694a6ec8cac3605fe33acf0b77288b38af3bee53c91bda98bcc2e6  patch.diff
2c021ec4b88ebb51ea15e81bf7346df663e4fe82aa12966ad8f16f51adae180f  prototype.rs
2ffc1e7c75a25bdf4644344ef3221b039c70a7a4cfd755aa247b87a06662b81d  example.rs
f8414c5fc104dc047afe01ed9d58d428f3a989bb8e49e9ded2b4d536a16cb9f6  more.rs
88ece1f6228677b4da3e574230d0e2248e3d319e405fec8b70e4c1ab4b5424c8  isolated.sha256
0c1b0f978193403e1244abd6e1b6877a242e2431be40daf9bc327f31ae8554f1  before.log
6130cddd8be2eadb722f3a27fdb3afaa64daf6ca353fc83027569cc6194d304a  negative.rs
5c3541029055837dac8b78171f9a7fe6cbca6fcca8b90f66eaafee8a8681d6ca  red.log
```

DeepSeek、Kimi 均复述校验词并逐项明确通过，无实质阻断。采纳复查扩展、写明错误迁移与工作区回归的建议。独立变更不依赖 AI14，当前基准仍为 079808884，后续合并再测 AI14 对重试的影响。

## 实现 I1

基准 079808884。Codex 送审前自评通过。显式区分建立连接和读取响应，后者中断不能按拒连重发。除 HttpAdapter 外，src/exercise.rs 的 Local 是内存处理，没有网络错误映射，src/ai/http/tests.rs 的 Tamper 为测试代理。现有 examples 中的离线实现均无网络重发路径。Agent 对新增错误按 Failure::Model 处理，不进入 commit 或 execute。扩展迁移已写入 Rust 文档和正式设计。

主工程格式、工作区全部目标 check、严格 Clippy、3 个回环与 8 个重试和生命周期用例及示例通过。在允许 bwrap 的环境下 cargo test --frozen --workspace 通过 255 项。独立工程源码对照一致，177 项及 15 个示例入口通过。仅回环与虚拟凭证，没有实际提供商调用。此次未包含 AI14 期限变更，二者合并后重跑。

```text
deepseek | 2026-12-26 02:56:18 UTC | 2026-12-26 02:56:53 UTC | returned
kimi | 2026-12-26 02:56:18 UTC | 2026-12-26 02:58:47 UTC | returned
7d56aafd4aba1ab20f9b193ffaf08f7108bd079f293b6121c271775bc3e1a415  src/ai/http.rs
be50fa3a03b2fc5d65260dd4eedcecf82121d45a0bc4040f4dcaa6bab82a4094  src/ai/http/tests.rs
73dc957b47a1d4639f8c82e5b5f3c15200d5f1a2d458cff349968e6d3076b388  src/ai/invoke/mod.rs
f8414c5fc104dc047afe01ed9d58d428f3a989bb8e49e9ded2b4d536a16cb9f6  src/ai/http/tests/retry.rs
2c021ec4b88ebb51ea15e81bf7346df663e4fe82aa12966ad8f16f51adae180f  tests/retry.rs
2ffc1e7c75a25bdf4644344ef3221b039c70a7a4cfd755aa247b87a06662b81d  examples/retry.rs
b671b5f1e2bdda7cbcbc71f0b29decdd7796c1675ec2216ef9f74c4e3d43ab0c  docs/baseline/ai/retry.md
bd8ee6c8340ab81d22ad3e3495f0d60c2bd29b552bdddffbe10957abf22a84b2  docs/proposals/ai-retry.md
e04661c7db17c7afd869c55e53f9b3ccc93c04364155507265be59dccf35bb2a  docs/design/ai/15-retry.md
3595ffaf522b78b5a9448a565de592813ea02bea7eba815c00e9aaf0fba6ce5b  docs/design/ai/README.md
763f964d91fa41a57c57cccbfa3d9544aa5d6725d9e30826ad2c9c344cf7fd63  docs/design/ai/03-transport.md
d5ed486662ec2850bfdb4cd5347623de7ba5ab27761b14e34be0f6759b9d53cf  scripts/check-ai.sh
e0a2cd2bc92091e4cd18b900ff873a2c403bee369665440fba23ce53d47687d3  request.txt
5c397d9184308c2227d04961a70cfca8b439b5d60617b648ec9794346d2c8802  deepseek.md
8322ffb161c97c0a889671897a4ff1ed32a5ca0b1165fd148c0d3e477fdc3ad2  kimi.md
2c02576d5ee6acd04db403e09517446302e5ebcd952ffc2e830877dfc0390e24  results.txt
e262e4ca1bd42023040e30bd2ffc1da0bc4e8d0ff77b59f0801544b7dc3249d3  patch.diff
047f51c8f2ec94cac7193d410524886216d02c2830b6adb59f4f53e0e2408f62  module.log
d35f144c438061e47dfff93d821bda57881b6233e9da18dba4ad4e4cf700de22  integration.log
2b053e12c5c040ce60d5994dda00bc2f4f6ce7478abdd62fabef4e33b83c28d2  ai-only.sh
b4f7731526120e4d37a1a7bbcd5ae702ec17cd742d00228d1cd645b1d095218b  ai-only.log
```

DeepSeek 与 Kimi 均在评审方式切换前完成并明确通过，核实了末尾校验词、三协议重发判定、扩展迁移和工作区回归，无实质阻断。三方本节点两轮通过。未把本地回环当成服务端真实副作用的证明。AI14 合并后的重试和超时另附验收，P02、P03、P07 仍须检查任务级暂停和人工恢复。
