# AI17 · 输出媒体

## 设计 D1

基准 ffc5f1e75。参见[基线](../../baseline/ai/response-media.md)和[黑盒契约](../../proposals/ai-response-media.md)。Codex 送审前自评通过。将能立即识别的协议错误提前到发布前，保留成功回复、增量和追踪的原有边界。媒体语法共用 AI10 逻辑。外部使用者用公开 Adapter 复现非法输出，测试覆盖既有反例、大小、吞错和跨模态回放，不依赖任何厂商。隔离库及相关契约 115 项和独立示例运行通过。正式复核空文本与已有进展、发布失败状态、AI16 监视器合并。须避免示例依赖目录的字符串排版。

```text
/root/ai17_design_a | archived 2026-12-26T03:05:55Z | agent returned
/root/ai17_design_b | archived 2026-12-26T03:05:55Z | agent returned
6968febbb1bac9dfa703a58dbb2da9f35a95e912a72089aeda91e4f0004dc2bc  docs/baseline/ai/response-media.md
25b51e857de998297aef5666ea86205c406de1d8233c44462f6aa5ecf1f1d6cd  docs/proposals/ai-response-media.md
7ce5f05a67c334c5e0a40b61eeef0f78b12268e1cc4d0727f2e87a2610b8f815  request.txt
26053490bd7696826ab84e681d332a39d99827b4ec5606d8cc2205e387679424  agent-a.md
01ebbf5c249cab6fc6bc715efe11324af34a565504c6ed5771785e1c3f32dda7  agent-b.md
2b57a487c236f45c84cde760fe9441bd7cd10b39d4cff5b32424c7ab96c80ab4  results.txt
3e13502b1005184f742b186033444b5e5db570eca83ad983bf4d10cf6df4e5a5  patch.diff
9edd1cb5fb0c1cb99c45b84c98452c0291547c2a72e9149b67b787e769afe071  prototype.rs
e7e43f2747d4febe906949f24e581236acf227b9d972de9561b055c789c9110c  example.rs
5608315fc1f840ff4245c2e5e5791f1a2daee9aae2cdb8c90be8f68c90afe8cf  isolated.sha256
edace246066d8f11b1fec6330a8b1d72cc90966b856cb5807ea92095f1c83ee5  negative.rs
dd095a71268ce165d3b45373c4990a50f5d5bd8464a47c97bfe312aeab29955f  red.log
```

独立 A 和 B 分别核实完整摘要和校验词，五视角明确设计通过，无实质阻断。两者均建议补首块无效时吞错并声明 Unavailable 的实际发送次数。采纳，同时明确类型占用规模，在示例增加合法结构路径。之后在 daa0ca0fd 上验证与只读观察的整合。

## 实现 I1

基准 daa0ca0fd，Codex 自评通过。检查与 AI10 共用有效类型判断，冻结输出能力，调用方不持有额外模型和凭证。空文本不能突破图片模型的声明，仍保留计数和超时语义。首块失败后吞错和 Unavailable 仍以单次 Protocol 收尾，验证观察器、实际发送和用户事件。示例两次运行路径均实际覆盖，JSON 以结构化字段修改，不假定排版。无图片解码和真实提供商承诺。

主工程格式、面向库和新目标的严格 Clippy、AI 库与 response_media、observe、deadlines、preflight、invocation、retry 共 106 项通过，示例实跑。此处未重跑工作区完整套件，下一组合并时再做交叉回归。

```text
任务 /root/ai17_impl_a，Codex 独立 agent。开始 2026-12-26T03:07:11Z，完成 2026-12-26T03:07:29Z（UTC）。
Codex /root/ai17_impl_b，基准 daa0ca0fd
开始 UTC 2026-12-26T03:07:12Z，完成 UTC 2026-12-26T03:07:25Z
5cdb59e3da6e0f76211dc10d68d0059310cf3404254aea0bcdce20968721f30a  src/ai/invoke/runtime.rs
f417750911f10e4fdb692ff64c73795542b07f37b0f5701eb778d0c0ae8b0309  src/ai/invoke/content.rs
55401738721cf66d14e7a72a1d5cbf40ee4dc2354ce6608faaed53080e0f8ce9  tests/response_media.rs
5eac7c09234766314e4933f452a54db384e7a216d2d7622d3dfd258e25231073  examples/response_media.rs
6968febbb1bac9dfa703a58dbb2da9f35a95e912a72089aeda91e4f0004dc2bc  docs/baseline/ai/response-media.md
25b51e857de998297aef5666ea86205c406de1d8233c44462f6aa5ecf1f1d6cd  docs/proposals/ai-response-media.md
2850c7a70ab7b632a49a34921577aabc22e0bdc9bb0f21e138fc58d0d94ba15a  docs/design/ai/17-response-media.md
b90d8ce07dad7c9dac2f7560da04c2e9d6e8d92db014d2aa5e04f8970999ecc3  docs/design/ai/README.md
be5191d1172e23d3576890328c671783f113a0c92e63f6799c0009f89cc05ce3  scripts/check-ai.sh
158ca2d5737e56405d30dddea5d12b95b61b8eaf2afb114c93176eabb3a84d05  request.txt
124231a53303fd15fd71d588ca695346ad4665265e16223f6f6ef1f2192d6582  agent-a.md
13da556c8663c2ad804d6505a534dc1f71f8cf7c201b69f65a580ae8fa0a5003  agent-b.md
2110b36ccf51c763e009027f88a8efceae9fbb807cbf0f542bae8c05a4168c07  results.txt
24989c77dca3c920f4d378428012c684fa2afb802d174c88917361a828058867  patch.diff
2110b36ccf51c763e009027f88a8efceae9fbb807cbf0f542bae8c05a4168c07  module.log
```

两位独立 agent 复述相同摘要及校验词，五视角明确通过。A 建议补累计图片和隐藏心跳的上限，B 建议核对仅有隐藏心跳时的重发边界，均采纳。追加同版实现的验证用例，另核对补测。

## 实现 I2

Codex 补充自评通过。实现和文档不变，追加测试核对隐藏空文本后收到 Unavailable 只发一次、65536 和 65537 块临界值、累计八个含类型的满块后拒绝第九张。严格 Clippy 与 response_media 十项通过。两次送审摘要只有 tests/response_media.rs 不同。

```text
# AI17-I2 正式实现独立评审 A（Codex /root/ai17_i2_a）
开始 2026-12-26T03:08:12Z，完成 2026-12-26T03:08:24Z（UTC）
开始 UTC 2026-12-26T03:08:15Z
完成 UTC 2026-12-26T03:08:34Z
5cdb59e3da6e0f76211dc10d68d0059310cf3404254aea0bcdce20968721f30a  src/ai/invoke/runtime.rs
f417750911f10e4fdb692ff64c73795542b07f37b0f5701eb778d0c0ae8b0309  src/ai/invoke/content.rs
cc1383a3c2d62d763ba4a3b80c5872e4826de54c95eb1966f60b3e1eff83f195  tests/response_media.rs
5eac7c09234766314e4933f452a54db384e7a216d2d7622d3dfd258e25231073  examples/response_media.rs
6968febbb1bac9dfa703a58dbb2da9f35a95e912a72089aeda91e4f0004dc2bc  docs/baseline/ai/response-media.md
25b51e857de998297aef5666ea86205c406de1d8233c44462f6aa5ecf1f1d6cd  docs/proposals/ai-response-media.md
2850c7a70ab7b632a49a34921577aabc22e0bdc9bb0f21e138fc58d0d94ba15a  docs/design/ai/17-response-media.md
b90d8ce07dad7c9dac2f7560da04c2e9d6e8d92db014d2aa5e04f8970999ecc3  docs/design/ai/README.md
be5191d1172e23d3576890328c671783f113a0c92e63f6799c0009f89cc05ce3  scripts/check-ai.sh
3177ea0a9f850673e63a293c53ef64381b6a5e60e8415e85de604723bfd4ad60  request.txt
e6999d5d215f42a5fe343f9628d35eecd247d6602cb2db225a769243ca5855b8  agent-a.md
f2bbd48f8b05708aa19557c62f9521de0dbfcc4b3444e8493f75dfa07c263617  agent-b.md
f12e74de46518c9824b22055784d5d4da4585451324aa2ed2bf651eb557da268  results.txt
```

两位新建独立评审对同版摘要和末尾校验词逐一确认，五视角明确通过。采纳双模态交错顺序的建议，纳入 P01.2c 的装配联合验收，包括增量顺序如何在最终回复中表达。SDK 输出结构与模态节点两轮通过。
