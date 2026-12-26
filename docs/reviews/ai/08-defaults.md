# AI08 · 生效参数与上游名称

## D1 自评

在 cb4e125c6 的临时归档独立建立 [实验](../../baseline/ai/defaults.md)。原先 3 项失败，原型同样 3 项加外部使用者的 3 项测试通过，示例实际显示已保存名称对应的上游名称和两种不同输出上限。Codex 认为任务不需要增加一个配置管理器。公开查询表达得出有效配置，建议窗口不修改模型能力，旧适配器与新快照能区分。原型硬编码了合成端点结果，仅用来验证消费路径。正式实现必须替换为与提供商无关的装载算法，在 AI07 严格装载器上复验，补全真实内置解析、覆盖、非法配置与跨协议检查。选项与能力冲突不得静默退回默认值。自评通过上述黑盒设计，未判定内置解码通过。

DeepSeek 判定 D1 不通过。采纳有关默认参数与显式参数的区别、强制推理、不可表达参数的失败行为和覆盖矩阵的要求。对测试证据的质疑已核查。按原摘要复核 8 个文件，data/route.json 第 12 行确有且只有一个带空格的 temperature 真值，原替换命中且变为 false。保留原断言并增加独立结构化赋值验证。绑定失配沿用已评审 AI04 的 Authentication，含义为已有凭证不适用于当前完整绑定。不能将此错误解读为密钥错误后自动重试。更改为新的错误变体会破坏既有适配器及消费者处理契约，暂不采用，交重复评审。

Kimi 同意 D1 设计，明确要求替身不得合入，需正式核实 44 项、同层与跨层、协议预览、快照回退、密钥边界和迁移说明。采纳其要求并明示如何识别变更。D1 整体未通过。分别归档两次原始返回和临时目录摘要，审查以实际提交的 request.txt 为准。

```text
deepseek | 2026-12-26 01:27:59 UTC | 2026-12-26 01:28:41 UTC | returned
kimi | 2026-12-26 01:27:59 UTC | 2026-12-26 01:31:24 UTC | returned
4f1ec28fab71b88d59e4db3ef1793699ee27d65bf8d8eb32e67002a23d1f1584  docs/baseline/ai/defaults.md
8150526ba8a2c83341eea20b0f062333babdf04aa7dac32dd2b2047c32f9a300  docs/proposals/ai-defaults.md
fd2e07b75f5bc465b6eaf9d93ff504134b9222eb8161e05352d98fbe546d79ca  request.txt
3eeafe709315e555d0c6a77b0768faf39f24087912427f6c6244bc4ad6400f4a  deepseek.md
57c3a6ad6157b737271dcda6d174ba79d33cc3f0047d6e73f26dbfdc1307ed08  kimi.md
d0415320e9f774857c1c98b96f75ebf4cbf1857c0502b8b478094872a97d3113  results.txt
03a6d1377e5785649aec3725e0ef7bd662c5272b452416b6da9421e11594aa58  patch.diff
85afe14e430295433b56089a4acc5da4149f3cffe6d460afd897ccc0f9a07a60  isolated.sha256
590e5d4f5008043793ef8718f406d00fe32449605c8ab87c70a3c6cb72570677  fixture.py
84b300c048be256e5041d11c37ec4f0314dcc7a6cacb206f80dfb6b2f6a2129a  red.log
de6b0f8b773484203f767bdf6a6f7aac4e8c05535ba93b26a37ad8bd414f241e  declared_route.rs
122fb3a0304ff66945dbe43891a2b4617b980a81122a0295d3ef341a926bc262  extra-check.log
```

## D2 自评

Codex 按调用者视角复核了显式约束与建议值的不同处理，补足旧适配器失效的识别、禁止转移凭证与重新授权路径。直调 prepare 仍能接受零上限，反例先失败后通过。原型增加显式数字预检。三项合成测试、八项外部测试与示例通过，含原有温度反例和独立结构化赋值、44 个合成目录绑定的预览。自评同意进白盒。实现仍需用原始 44 项和真实通用装载器验证，不能合入替身。

三方明确通过 D2 设计。DeepSeek 与 Kimi 均确认旧适配器失配和配置变更的区分、三种协议与不可表达值的约束。实施须用通用类型替换内存替身，检查每层及全部原始绑定。采纳两方的验收意见。追加独立适配器、恢复、44 个绑定逐项对照与小窗口用例。扩展原型 12 项中 11 项通过，窗口 800 且未另设输出上限的 Messages 预览仍给出 4096，与已确认规则冲突，列为实现阻断。D2 原始送审内容未变。

```text
deepseek | 2026-12-26 01:31:34 UTC | 2026-12-26 01:32:29 UTC | returned
kimi | 2026-12-26 01:31:34 UTC | 2026-12-26 01:33:05 UTC | returned
4f1ec28fab71b88d59e4db3ef1793699ee27d65bf8d8eb32e67002a23d1f1584  docs/baseline/ai/defaults.md
74c2c0db31a15af2a2064dc0c82d5c1ba8208b7259a40845482faa2bf75b5c75  docs/proposals/ai-defaults.md
933ee00d9b24279c0d73a205307cdcb37f97dec9a42c3d34056e7bdd5477a917  request.txt
da9fd4f6c23091db346e1f572821404178ec851479dbc747d8867f447767f409  deepseek.md
3149132f77147bb58c4686315fb21198a5dc5e54cde4de05a07c730577700d3f  kimi.md
59637c5d54676eaae17f896fc2adf212be86c7ddb72d4c6d7b015ce8874a567a  results.txt
9d34d627e4f21553f1a6969f764643f48ecddb900f6de6dcc2b1970ed733fd4c  patch.diff
be1d8f46b9137989cdb6976284860bc284fa13c6cefe65465a5c21fd4c6e325c  isolated.sha256
590e5d4f5008043793ef8718f406d00fe32449605c8ab87c70a3c6cb72570677  fixture.py
84b300c048be256e5041d11c37ec4f0314dcc7a6cacb206f80dfb6b2f6a2129a  red.log
de6b0f8b773484203f767bdf6a6f7aac4e8c05535ba93b26a37ad8bd414f241e  declared_route.rs
122fb3a0304ff66945dbe43891a2b4617b980a81122a0295d3ef341a926bc262  extra-check.log
2a435cd345b48c7a00361e99a4566ac1f6aee88d5d143120b37039b43fc8c6db  before.log
3f66ab316d2f7a9ec1c32ab262cdb3887e6e80eca36b552a317efceacda94835  limit.log
578b7af6237e06424d99174ee57cfd5c2ee00d6a4981c92625a1f354cdc37baf  more.rs
```

## I1 自评

基线 44530aefd。Codex 核实内置加载使用逐字段合并，公开 Defaults 按同一规则拒绝 null 和重复别名。没有原型的厂商或模型名分支。SDK 与 HTTP 直接预览共用数字预检。正式修复了小窗口上限，验证了旧凭证不随项目回退迁移、默认值与显式参数在自选 Adapter 内仍可区分。签名保持不变。原来有显式 null 的使用者须迁移，方法见正式设计。

sh scripts/check-ai.sh 通过格式、Clippy、116 项测试和 10 个示例入口。实际查看三协议对应 44 个绑定的上游名称、默认输出、推理映射、温度和已声明例外。原隔离目录的测试与数据按基准摘要复核，替换整个 src/ai 后用 --frozen 重新运行 declared_route 和 model_defaults 以及 model_defaults 示例，3 项原始失败全部转绿，12 项外部验证通过。后者和主目录有重叠。自评通过 AI08 限定范围。没有用离线预览证明厂商行为或目标授权。

DeepSeek 判定 I1 未通过。支持 adaptive 且没有默认等级时，普通预览不应自行启用推理。核实存在该路径，采纳。在同源隔离副本仅新增 adaptive_support_does_not_turn_on_reasoning_by_default，首次确实出现 thinking 键。原未改动源码及补丁按 I1 清单复核。按 D2 规则修正准备条件，确认默认不发、显式开启和关闭仍然有效。

Kimi 确认 I1 现有验证范围，但没有识别上述未覆盖反例。按可复现错误判定整轮未通过。重新送审相同范围与追加反例。

```text
deepseek | 2026-12-26 01:34:46 UTC | 2026-12-26 01:36:29 UTC | returned
kimi | 2026-12-26 01:34:46 UTC | 2026-12-26 01:39:27 UTC | returned
4f1ec28fab71b88d59e4db3ef1793699ee27d65bf8d8eb32e67002a23d1f1584  docs/baseline/ai/defaults.md
740e53e897271b7e9ba2e77a5f70a108ae126b26573a742dd191bd26a1b29a90  docs/design/ai/08-defaults.md
8ed2a342c1d0d8e814e891083bf8559a299f72a68ec06e640f2641c6eb89809e  scripts/check-ai.sh
8581b475085e04df3769c24518f2a6a030ee497696c46b457834cd98b221bcbe  src/ai/catalog.rs
30740b9878c756aed99d71413bb7db73adeb5a4bd02e9eff7cf9c1d15e4adaaa  src/ai/catalog/audit.rs
e972e9ee896720ee8bef93eea29e49dc5f968c58ec41692dff494157e2231581  src/ai/catalog/load.rs
67797c2dafe05d8ec6bae0862edd8d156015756cbb8f199ba505d2f27d5bc718  src/ai/catalog/load/default_tests.rs
7398c132424d142b1026d6fafadd737424c625e0f7914311df8ee1ecc8531900  src/ai/http/prepare.rs
7dba8a567aa8318b29e2cfbc2005cdd1d725e7266cc4d46172acb29fd9b27f79  src/ai/invoke/mod.rs
8aeac0e1d85dd297349b4fc11c842df2fe33192850c484e0bfd10cdb832b2683  src/ai/invoke/validate.rs
42452b78a00df4f3d2fa0484ae0e17878b32ad0ebd8827df8dfcbb9508da4a57  tests/catalog.rs
6a8356c6fda07ee4865f9e401f6729071c7c07ac7bc57858288e83365c33541a  tests/model_defaults.rs
9b586321e9e0377c7465961d816a4e4957c4d12d25558a27bc8e0fc5845b0d27  examples/model_defaults.rs
3d4e34b087196023ab5f9c762af66b9396847b7bc0aa6e38e2ba455bb5a316f5  data/route.json
4b462b0744858e327cc1118fbbdd25c1354eb6a20136c28263432b9ee3ee3c2e  request.txt
2f4507e527a86c6fc9091fdf6887370e8e3422f7a98e4d7efd9bcaf3f009356d  deepseek.md
7b5477382d6c0831187b416240da15f8fc1843beb4dbb4e8bc2b53c5ac248ce9  kimi.md
783b72c745b912e0022129ba53f916a5859716cee143b97c5730c5d9b0d8f92d  results.txt
90963efec8f285101564aebb3873f2884beed7bc7f40f3ae56bc994953da484b  patch.diff
1b2563fbea0b330bd08d9ce54d380048fd931bc2d7b8bfff058e4f1ac482c2ae  paths.txt
d399e4e4bde880d7facdb5b735f08c484ba60c8354cbf5709e3fd085ef7ad946  summary.txt
84263c4b2e73d52f80690bc6e9538f9d227ef716e28abce752fc67a299c3da61  integration.log
```

## I2 自评

Codex 通过修订实现。只有明确要求或配置了默认等级且支持 adaptive 时才发出自适应推理键。用相同的合成模型验证普通请求、显式指定等级、显式关闭。隔离副本与当前 src/ai 递归逐文件比对一致，15 项目录内部测试、3 项原始回归及 12 项外部消费测试、示例均通过。主目录 sh scripts/check-ai.sh 复跑 117 项和 10 个示例入口通过。未把静态头、元数据拼写与模态列表校验归入此轮。

I2 已获三方明确通过。DeepSeek 与 Kimi 确认自动启用推理的阻断已消除，配置继承、公开调用、绑定隔离、失效处理及预览符合 D2。按 DeepSeek 的补测建议，在隔离副本另加一条 Reasoning::Enabled 断言通过，未改变送审源码。另复跑 agent 与 governance 共 19 项、agent 示例和桌面特性二进制编译检查，均通过。这两项补充日志单独留存，未计入原送审输入。原始输入和回执位于 R2/reviews.zip 同名目录。P01.2d、P03、P07 与客户端的真实操作仍待验证。

```text
deepseek | 2026-12-26 01:39:36 UTC | 2026-12-26 01:40:37 UTC | returned
kimi | 2026-12-26 01:39:36 UTC | 2026-12-26 01:43:37 UTC | returned
4f1ec28fab71b88d59e4db3ef1793699ee27d65bf8d8eb32e67002a23d1f1584  docs/baseline/ai/defaults.md
740e53e897271b7e9ba2e77a5f70a108ae126b26573a742dd191bd26a1b29a90  docs/design/ai/08-defaults.md
8ed2a342c1d0d8e814e891083bf8559a299f72a68ec06e640f2641c6eb89809e  scripts/check-ai.sh
8581b475085e04df3769c24518f2a6a030ee497696c46b457834cd98b221bcbe  src/ai/catalog.rs
30740b9878c756aed99d71413bb7db73adeb5a4bd02e9eff7cf9c1d15e4adaaa  src/ai/catalog/audit.rs
e972e9ee896720ee8bef93eea29e49dc5f968c58ec41692dff494157e2231581  src/ai/catalog/load.rs
6afb47797e89c114425e8a380982f6900ccf4f22718b94d7aba47bd7b4beec0a  src/ai/catalog/load/default_tests.rs
08fd7cade9953818ff7fcba0125e16e096e4b575f9dba1a8b0bd76a17fb56700  src/ai/http/prepare.rs
7dba8a567aa8318b29e2cfbc2005cdd1d725e7266cc4d46172acb29fd9b27f79  src/ai/invoke/mod.rs
8aeac0e1d85dd297349b4fc11c842df2fe33192850c484e0bfd10cdb832b2683  src/ai/invoke/validate.rs
42452b78a00df4f3d2fa0484ae0e17878b32ad0ebd8827df8dfcbb9508da4a57  tests/catalog.rs
6a8356c6fda07ee4865f9e401f6729071c7c07ac7bc57858288e83365c33541a  tests/model_defaults.rs
9b586321e9e0377c7465961d816a4e4957c4d12d25558a27bc8e0fc5845b0d27  examples/model_defaults.rs
3d4e34b087196023ab5f9c762af66b9396847b7bc0aa6e38e2ba455bb5a316f5  data/route.json
32ee74a943cc72c917783e6c1cb8bc40ff21568820b6662d9baafc07ab3b071a  request.txt
f34fb6492b2d755404eed42f04fd9d143c9bb06e447a5989e045441849ae2cfb  deepseek.md
64172cc627d17b1de6db86aa94377fe98684c28f6af6ab571e4c58568c7d3652  kimi.md
9f9f2c08f071f0c58a5166c1c06f616f7f7c28c4c051d2ba50b2d8da6212081a  results.txt
934a0d16521797c2c4e90bd296c00693e330520b5e2da54cd1c35044b0433293  patch.diff
eb3ba7467ff7153bde8437e11654cf3a3741036202e795c295b87ff5b072c96a  paths.txt
ce689491cc0fd532be82385a26ec3d064d369998218fd9af6beb58a71257bb73  summary.txt
2c50cb9a1c5ccf6651eba145dad9cda60f15b3093c9cf9d830540985457f9dfd  integration.log
2c3c99eeececc520d10bcece22b05b5682f3a4b6fb264e9060ff1ec8eb833327  red.log
3b10604eceb79dd8aa0b39cae0f704d2649d6ec7b752d059dd3943ac9411e3dd  consumers.log
12d485272a766373fd05d6b9122d8060d19e721154d113aa115f6e941993c292  extra-check.log
```

提交前链接检查发现提案移到正式设计目录后基准相对路径少一层。只修正链接，不变更契约和实现。修正后设计文件 SHA-256 为 162af7609be4e7a48719de80a7b959a6ea078fe7c9bc8200690506d7ec6f304a。
