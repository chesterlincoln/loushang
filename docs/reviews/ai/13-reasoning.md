# AI13 · 推理控制

## 设计 D1

lane/gui@0ab5bc1c26d9，Rust 基准 b391ea5bc 加 AI12-I1 的全部 AI 变更。独立副本保留 patch.diff 与控制模块 more.rs，测试 prototype.rs、示例 example.rs 及 isolated.sha256。原缺省声明允许关闭的旧测试失败见 failed.log。将上游说明的厂商默认误读为静态目录显式默认的反例见 negative.rs 与 intermediate.log。设计和断言的变更理由见基线。

Codex 自评通过本范围。默认不等于关闭。选择开关与具体档位分开，在多档无默认的目录上不能猜强度。对旧应用保留字段读取方式，额外方法暴露缺省信息，用户可检查明确关闭条件。原型以独立 typed 声明映射保留存在性，未增加网络或授权入口。测试和示例覆盖合成和内置选择，修正两处假设后 105 项及示例通过。正式阶段还要核对全部 44 个声明与私有推理隔离。自选 Adapter 的实际实现仍需消费者验证。

```text
deepseek | 2026-12-26 02:36:58 UTC | 2026-12-26 02:37:52 UTC | returned
kimi | 2026-12-26 02:36:58 UTC | 2026-12-26 02:38:38 UTC | returned
c9151409ddb5d2ec9cb772b0b2f083b609cfd7daef237636287a021cedc555eb  docs/baseline/ai/reasoning-controls.md
3f6b66bf1ed891ad9424c49fae1919bfa042bb5259d75c7d2bb9e7e625ece54e  docs/proposals/ai-reasoning.md
080a6756c2c0fa614587dd439c1293be832c3003978fb334500b568092e020eb  request.txt
64a0a96f3c026f5782aa0335c0ce85b15f72d7e40be1d8424ed57e10ba3f5677  deepseek.md
cff315cdf68a4bfff45058a6d05185ec95c21b0b83f8017737b1bf4cc3d5fb96  kimi.md
0715915a8b032d8c12b9e8bc0c4095a78ebf8827eeedeea7e045fbc9f761cd22  results.txt
fdac6255e599077b06315378f4b163bc7ed33edccbfaac1bafedb13fbfa99859  prototype.rs
e4ff82eb52d433f622df30a079787ccdf2282106fc7ffbcc737860c25ed200ef  example.rs
feab8b52a73156de32beb0b2749170dcf078a3542008bdd328a83ebb1f3f9a0b  more.rs
1eb606d0bc8ae7aa13576d430d60a07bea22e96c3e377d425cfa6a1433eddbbc  patch.diff
351229d30995849c95ff45fceec6b4c134088186a0b8260157409686ec83cd96  isolated.sha256
718a56c55d153b5593004260d0a8672387e5eb1db806aef83004e49c2d69ad4d  failed.log
8f920e71b4b840230f749f649c48ad5e5831fe51efe4b62374351f28bda6b65b  intermediate.log
a14bfefe436c64e7e7f912f7a8ce8f396ae3898c0621ba306c157cd1aed23079  negative.rs
```

DeepSeek 确认五视角设计可进入正式实现，要求合入前补齐目录和隔离核验。Kimi 有条件通过，指出 44 项绑定、声明结构漂移、旧等值和隔离以及 AI08、09、12 联合回归需要充分证据。D1 不通过。采纳补充的验证条件，并在隔离原型中提前执行，发现新的原生 none 越界问题。

## 设计 D2

D2 沿用 D1 基准。shared-target-inconclusive.log 为共享 Cargo 缓存误用旧库的编译失败，不作为行为证据。强制重建当前库后，D1 原型新增范围失败见 failed.log 与 negative.rs。收紧两个协议后 13 项通过，删去不可达重复判断后重跑。修订依据见基线的全目录核验。

Codex 送审前自评通过 D2 设计。全量独立 AI 库与契约 171 项通过，reasoning 实际运行。目录依据与三协议编码分别断言。仅存在位不同也会拒绝原适配器和去掉私有内容，同一声明重建正向对照通过。验证涉及所有原生等级与未知档，未静默降级。合成原型与离线预览用于设计验证，真实协议、宿主和别名另记。转正式实现时保留读取兼容、声明映射和全部反例，补说明及内部防漂移用例。

AI13-D2-r1 为 deepseek 对 AI13-D2 原始请求的重试，正文和标识均不变。Codex 核对原件无变化。

```text
deepseek | 2026-12-26 02:43:58 UTC | 2026-12-26 02:44:06 UTC | error
kimi | 2026-12-26 02:43:58 UTC | 2026-12-26 02:45:36 UTC | returned
f7fdc8946fef98a57df5f616be643d5928baf239307bdaf85ed3d0bf6a088e81  docs/baseline/ai/reasoning-controls.md
73bf2dbb2835d256834cf261a220e20df671d4d274b6b35b3523792ebee51e1f  docs/proposals/ai-reasoning.md
658c80d5b4334fd467340c2eda83d4db6ef157a16ec4f2f120fbd8ae1027b71c  request.txt
ed20799a3ad293b203f2943b6c22461ed29d2f03c755adc170368ac97c58fcd0  deepseek.md
1b852c9d8e57c8bce25b43fe7543fb1aad29c43bef1023f749177d07942e0279  kimi.md
5b650c92400ba8fc3ffaf148cc58fbfe787c0f01e68ef7e8ab722f9e6cf60d7d  results.txt
7acd48dab69fe815e84a39da667217a2ef9ddbb6e6dac6be4623dbf67a2afd60  patch.diff
64b4e8ad47bcc1622f1613f15573ae9b40d6bc5996eadd1a787d0c06884b85e3  prototype.rs
e4ff82eb52d433f622df30a079787ccdf2282106fc7ffbcc737860c25ed200ef  example.rs
feab8b52a73156de32beb0b2749170dcf078a3542008bdd328a83ebb1f3f9a0b  more.rs
ac794f090fff93ac24bc78ea94dc225adcb1e4421a02afe98d7bd43daa0b1600  isolated.sha256
64b4e8ad47bcc1622f1613f15573ae9b40d6bc5996eadd1a787d0c06884b85e3  negative.rs
183e5d5c0d74ee79968321b79e175ee9b0d8b7557bdbded07739cb648560c856  failed.log
c11b171b7058acf8b2b8bb72c3e83f99de5e0ff55bb042375e6b51ab2c4c8175  intermediate.log
069a7ef8f706efc36bdd82d7e5daeb4c835a2adc875e83b3964b8a8578094942  extra-check.log
a1126ae2c8ce6fca739db7a395079b766046d98cbc499c2345d460d7444d95d8  shared-target-inconclusive.log
```

```text
deepseek | 2026-12-26 02:45:08 UTC | 2026-12-26 02:45:19 UTC | returned
658c80d5b4334fd467340c2eda83d4db6ef157a16ec4f2f120fbd8ae1027b71c  request.txt
e96306ed1f1f80d2b0eebdc820bb23d8cfa2efdf091b26c2cfd25a0407b09455  deepseek.md
```

DeepSeek 首次 HTTP 429，不算通过。原件重试与 Kimi 首次均复述唯一校验词，逐项确认设计通过，无阻断。保留声明差异、非猜测的等级选择、独立关闭编码、44 个绑定与隔离测试。三方本范围进入实现，不能替代协议和消费者验收。AI12-I1 对应提交 01ee10750。

## 实现 I1

基准 01ee10750，按 D2 处理。Codex 送审前自评通过。私有结构穷举解构，避免新增字段被默认吞掉，加载同一端点的两个相邻模型时单独核对存在位。44 个绑定从原始目录推导预期，目录判断和预览分别可测，授权与回放使用相同等值语义。旧字段仍可读。外部使用者可在完全离线的情况下区分未知和不可用，操作步骤与错误处理见正式设计。未改变相对强度、厂商专有预算、会话状态和协议现网验证的归属。

首次严格 Clippy 拒绝测试用例中不必要的延迟求值，改为 or，没有改变断言。重跑 cargo check --frozen --workspace --all-targets、sh scripts/check-ai.sh 和移除上层模块的独立 AI 工程，两者各通过 172 项与 14 个示例入口，格式及严格 Clippy 通过。独立工程与主工程的 src/ai 逐文件相同。live 没有参数，不是联网验收。

```text
deepseek | 2026-12-26 02:47:32 UTC | 2026-12-26 02:48:35 UTC | returned
kimi | 2026-12-26 02:47:32 UTC | 2026-12-26 02:50:13 UTC | returned
6448dfa38d66c1f928b73466e0bedd02915b9310bc9c9076be9045a55f14ac32  src/ai/catalog.rs
a1784b48f712bf973bb4791ffee73fefedbbbdfeb7a9ccdcbeabc031e43a621f  src/ai/catalog/load/default_tests.rs
00aa40946f57bb39eff83501040b8f65b45db8b3e29d9776bd2ada9eac8ef35e  src/ai/http/prepare.rs
e14a232a0202ba1b289d29c2f7f3aff4e2d0bff3adcbea3e098854748f1ff19b  src/ai/invoke/mod.rs
0810fb562abae4db9c1a79ec83da532c2c763c60975ffdf9ade58eb1ff892a0a  src/ai/invoke/validate.rs
d290a45c7ea1e6876040635a74952d916b56868e3161faca8f665c4d129bd2e9  src/ai/invoke/control.rs
9078dcd7eac80ed189efbf2770e0ab49288b299456b305666689e3daab99678d  tests/controls.rs
e4ff82eb52d433f622df30a079787ccdf2282106fc7ffbcc737860c25ed200ef  examples/reasoning.rs
f7fdc8946fef98a57df5f616be643d5928baf239307bdaf85ed3d0bf6a088e81  docs/baseline/ai/reasoning-controls.md
73bf2dbb2835d256834cf261a220e20df671d4d274b6b35b3523792ebee51e1f  docs/proposals/ai-reasoning.md
da2c9d226cb786fe830284d3c6d6a6003c88ab56423bf478bb50eee338f9788d  docs/design/ai/13-reasoning.md
1ec338b75899adfbbd0ff8ab5e6c2c963d446c873687b60b104bb2286474fc9e  docs/design/ai/README.md
371246c379b686e026a5e82775299d2ea4937f062e9d0253ceb4318fcd5d3a1b  scripts/check-ai.sh
fd4ef4de433513864e9e4a5a9124c5e7c923b515f13faef0508e295f28fe8394  request.txt
157d4530eb38793ea73adfc155f0b849f2255b12c612bdfcd033f21b0ab05550  deepseek.md
fc794690799c0ae2be7521b8ad301965f726835ccadda2ec4b0ca0c91d480a87  kimi.md
3016ec1c1c749540331e0eb3ea7aecb2bbc0985be5c0df8cab03df1e5a30954a  results.txt
6ed79c23923b259b64c3c6caed84add3a3ba14104967d7daf8b36886d8a1a26b  patch.diff
f5edca21079c48d5d55aa368bbaf3b80bed88d4a9f30cb7924fa2802797bdba6  module.log
aba0a180e7fae9aa1ac7c2b9bd108227cbc20dc5ef440e6e21b52bd95365bf5a  ai-only.sh
87a125faf25650f0bdcd7c7a260f8b8f8a010cf7cbaa2ed96f88158e67506370  ai-only.log
f06c180fe48e7293509a39bee80765fad9208364d4b74a4bc11eed7e3fa0878a  before.log
93737d27b5f9ef4fdf787919e7a32dff4f96192bcb27404ab3d6027ab175ec15  failed.log
1c43448c6dae2293f0101303c4b016bcdc74a49b6debf1c37d301253b92117ad  extra-check.log
```

两位外部评审均确认末尾校验词并明确通过五视角，无实质阻断。已逐项核对声明状态与等值、SDK 预检与协议分工、消费者操作、全目录和隔离证据。三方本节点两轮通过。P01.2d 复核厂商专用控制与真实线路，P01.3 处理相对强度、预算与授权切换，P03、P07、P08 验证真实消费者。
