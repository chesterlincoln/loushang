# AI18 · 用量与费用

## 设计 D1

[基线](../../baseline/ai/usage.md) · [提案](../../proposals/ai-usage.md)。基准 daa0ca0fd。Codex 自评通过。保持部分累计语义，按一次尝试保存两项原始输入事实，按需更新分摊，明确 0 与缺省有别。阻止非法计数覆盖上一有效块，不把估算未知等同免费。相对当前实现，需说明严格解码带来的兼容影响。对给定金额不承诺实际计费精度。

回环 3 项初始失败，首版修复及补测 102 项通过。明确畸形详情对象按 Protocol 处理并加强缓存矛盾断言，补无计数末块。独立工程 103 项及 usage 两条路径通过。公开消费者测试核对 AI16 要求的部分用量与最终确认。AI17 后续合并须复验。

```text
UTC 开始 2026-12-26T03:10:17Z，完成 2026-12-26T03:10:36Z
# AI18-D1 · 独立评审 B（Codex /root/ai18_d1_b）
UTC 开始 2026-12-26 03:10:21，完成 2026-12-26 03:10:40
3f5e2f6f28b106f992d298bf2592e0658041fcf65020904388b98a60d28a6f89  docs/baseline/ai/usage.md
f41ffb127a619b7852214d25763680247e0ea1d84cc18b12d8b93d7baf537b34  docs/proposals/ai-usage.md
f1a06993e9fbb01e200105c170df5f7a0b28689fd0cd5a617b822d5c8a743780  request.txt
4b3526b844ac61d7ec879dc04e0aec80eba58b9e5966c43e3526281060c91584  agent-a.md
510c1be6a5e64cd5e7e5d86db8a96eb07f0fd7ed80b557d5e70c1642986cb1cc  agent-b.md
e0e2a7591b4a265ea357e32ffbbf320bed5f9e421a172ef10dc3da1368987d66  results.txt
218a542726aeae19fe3f8087f7355d7df1799c45d3bb2b930442442cba180cc3  patch.diff
4a75deb0c46039bf7a9d45d0213648976b70fdcf74f54f4ec18d891595a922ef  prototype.rs
953de7fb3238211350400cf27643a612681bdd190a5f9d58f9d62f60cc75c40d  example.rs
49c67b04c8c044d0916d4c3645df56a7000b0152b3bbfcc5fb7d04c801051307  more.rs
11e2b686819c6a9cd431348106a3baa41b4af06dbda418ec94deb0eaccd1c672  isolated.sha256
256a66d91bb55aedc3c576d70aa5e7b227c761f536f72797c0af7c4a8b5b99c1  negative.rs
154d75e425e7db9731695be7347a76b521c56740ed6926b370f3ff24a6bc707b  red.log
58a761293d6b22b44c9ae63b2567a4bfb02b512546560cb4de32d4dbc5d54f3f  before.log
```

两名独立 agent 分别复述摘要和校验词并明确通过设计。采纳整块校验后更新、坏块及取消后的用量保留回执、说明 Responses 帧范围、注明计数错误与字段语义的建议。基准升级为 4cd3b8ba0，先核对待替换的原有文件与 daa0ca0fd 一致。

## 实现 I1

基准 4cd3b8ba0。Codex 送审前自评通过。暂存原始计数，过完整块校验和发布后才更新，响应损坏与取消均有用量保留断言。补充 Rust 文档和使用者指南，说明输入数下降、确认边界、异常迁移和 Responses 接收范围。三协议本地传输、扩展和观察者各有证据。原例中同样的总量有分项才显示估算，不以零代替未知。首轮 Clippy 发现测试构造单项切片时可避免克隆，改为 from_ref 保留原断言。格式、严格 Clippy、AI 库及七个测试目标共 115 项通过，usage 示例两种情形运行成功。

```text
任务名 /root/ai18_i1_a（Codex 独立 agent）
UTC 开始 2026-12-26T03:13:37Z，完成 2026-12-26T03:13:56Z
# AI18-I1 独立评审 B（/root/ai18_i1_b）
UTC 开始 2026-12-26T03:13:40Z，完成 2026-12-26T03:13:56Z
cb291634cc84f41dfe2dc3e8c0234a4a5e3e66a175383a964d965149da0615a2  src/ai/http/decode.rs
7ea3521087f5b4d7d2e084e931646b090f4f041c836bae2b2346f97144bb2c06  src/ai/http/tests.rs
babf83419fe04bc0bff3fbf812937a3d8f682e93889dad9691cb2a3b7e2f400a  src/ai/invoke/assemble.rs
5b92e74a7450fff38a1b3adf4d079adb3c7d96c38ad725829c2c61cf61d1c381  src/ai/invoke/mod.rs
56c5a72d082fef22272d16a425979e86ec6c7fb3b797237adf25653c7e6a1f7a  src/ai/http/tests/usage.rs
5109550207ad6ffacdb5ba19a486f105c4c46e0114c8a64309ec98c577234461  tests/usage.rs
e240797fdfdcccf3e2b7e0bf06ac29cb1fee6fbfadc2ee67a9515bce4cec0bb3  examples/usage.rs
3f5e2f6f28b106f992d298bf2592e0658041fcf65020904388b98a60d28a6f89  docs/baseline/ai/usage.md
f41ffb127a619b7852214d25763680247e0ea1d84cc18b12d8b93d7baf537b34  docs/proposals/ai-usage.md
b923766121391bb7cf884894be989372379832a28b6d870ab4ddce9eef6c9676  docs/design/ai/18-usage.md
9303b6bd260ffb9d37e4eef4781f7efb72569f7c53234c7f89b21087860fdeee  docs/design/ai/README.md
2859c5f1a4ab161278d0ba90d2dbb8db11faa98302f01d0d297cf6820a718653  scripts/check-ai.sh
6dfb028787608ba0293fc1dc5e91cc2e0d6eac9de10345584e1a3b9b12a4111d  request.txt
77a9b83b4f09d7dd6baf02467d7b512e80819e53056b0a99158d662902f2d196  agent-a.md
a6a1716daf489667feb7c1302ff02f2113e213f8817cb7c1d6557c127519f567  agent-b.md
eef6ce5f56f4a746e64944e1fb377c84732b2698bfffa432a19bd9bad827c80d  results.txt
9701f62e66bc68ad2588246688a1c34adc5dec1893e3327fbe556a70cdb1e3fa  patch.diff
eef6ce5f56f4a746e64944e1fb377c84732b2698bfffa432a19bd9bad827c80d  module.log
a37632f6e79b06f76a30d189eede69dcf37731e2d77ce1c57cbe08a9d5f5022f  failed.log
```

两份回执核对同版摘要和尾词，五视角均明确通过，无阻断。Codex 复核通过。本次证据包含 Chat 两种顺序的最终分项、扩展事件与观察器、取消保留以及完整与终帧 Responses。采纳补测建议，在 P01.2d 联测时逐次检查 Chat 事件、Responses 不完整终态用量以及队列满时取消第二次发布。各方审查的是归档中的执行结果，未将独立评审等同于各自重跑。
