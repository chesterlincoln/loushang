# AI11 · 回复来源与历史摘录

## 设计 D1

lane/gui@0ab5bc1c26d9。以 AI10-I1 独立编译的 src/ai 为原件，在临时目录应用 patch.diff，独立工程源文件见 isolated.sha256。prototype.rs 和 example.rs 保存独立测试与 resume_text 的原件，stream 只含补丁所示差异。此前在 AI10-D2 原型上先做可表达性实验，before.log 记录旧 API 的编译失败。本轮使用正式 AI10-I1 内容逻辑与原版目录，未调用外部模型服务。

Codex 送审前自评通过。回应实际用户的历史选择需求，保留已有以完整回复续聊的入口。新增非穷尽分支不应泄露内部模型目录或伪造停因。以一份不可变的三段 ID 与协议换取来源在标签变化后仍然可查，授权层仍需额外的事实。测试覆盖三协议、三个完成入口、仅摘录不可配对、预算与隐私，两个示例分别演示重建和读取回复身份。正式开发同步替换 Harness 的内部构造，原恢复测试须断言顺序、正文与默认不带入。独立工程的三项外部用例与一项原有来源单测通过，单测的名称过滤在外部用例产生零匹配，之后单独执行了全部 excerpts。

```text
deepseek | 2026-12-26 02:13:22 UTC | 2026-12-26 02:13:56 UTC | returned
kimi | 2026-12-26 02:13:22 UTC | 2026-12-26 02:17:28 UTC | returned
dfcc54adf3611aec582060ad0bc0d22efd547247eefc7706306cf7e69a75b52b  docs/baseline/ai/excerpts.md
2c05b2e97b7231d5bcbad43172fe5e21f63e067d97de1ea470eadb907c2201c9  docs/proposals/ai-excerpts.md
940c6a466fd2296b5359af6a976293d745ee80a75e3ea02aabd88a4b8138ece9  src/ai/invoke/mod.rs
0ef3cf424ba68aad9a4e10b252c230b12cdaf1a343982008b233452f4929adb2  src/ai/invoke/assemble.rs
c2e54db12c0d8ecbf6f8c284acda4164fedc685447b2fb1f7803a7859428f598  src/ai/invoke/content.rs
ef0ad83c5b1bfeb59268ebc2e436ac25c93a9c6819a5dbf39857b523c5397c26  src/ai/http/prepare.rs
0bb2272f5eb3dd860432a6b3d0ba4fba26a27441b3b1f49a1d9b82845b2fbb3e  request.txt
ee98bdb9d8f96110168cb0442685e9e0a3006ebc6137df68cb13e7e42d12024e  deepseek.md
ebff5373439f0a08e3e13f8e4b2bcc0ccbc3128724503305b1af2c92df357a90  kimi.md
62d174452003f824a035868b342a21cbf74d7b0592644a46f7199ec3c8be71d6  results.txt
a1158c6deb4afc4832607ad512b31f3868928975d6d308bbe3d66102cfbfe5c7  prototype.rs
ed07e3f5a5136202d94e0c07a13a25647d2df95dd1872deef33a4de8072775cd  example.rs
ea5ea09f4594fc2a881be1a9dadf9d4210c3e35076c82c6bc6539865bac5816c  patch.diff
96cc0af3b1b5aed2b19ce400f7dd8719afe1007b58a62278f941712dafa32cfa  isolated.sha256
fca5355dcfbe1d8716c3ef1a034bd05a449e0343a2676bb00ec9d7de663896a8  before.log
```

两方均收到完整尾标。DeepSeek 否决，要求证明身份字段、适配器明确拒绝和真实 Harness 的编译与恢复，补充调试迁移。Kimi 通过，要求实现阶段保持原有绑定、开关、轮次和长度边界，复验全仓。D1 独立工程没有编译 Harness，故运行记录真实但不能证明同一补丁可用于主工程。D1 整轮未通过。采纳证据补全要求，改在完整源码副本集成验证。

## 设计 D2

Codex 复审通过。以 66c923826 的 Cargo、src、web、data、tests 和 examples 独立重构建，原 SDK 侧输入接口不变。新增完整三段显示与解析证据。公开适配器有可观察的拒绝路径，调试迁移有说明。在同一副本上连通已有 Harness 与 Agent，重启测试精确断言角色和值，拒绝非授权重放，内部测试确认仅保留最近四个成功轮次及前 4096 个 Unicode 标量。37 项针对性检查通过，两示例实际运行。授权主体、跨工作区与旧日志政策仍须 P03/P07 联调。

```text
deepseek | 2026-12-26 02:18:14 UTC | 2026-12-26 02:19:18 UTC | returned
kimi | 2026-12-26 02:18:14 UTC | 2026-12-26 02:22:02 UTC | returned
dfcc54adf3611aec582060ad0bc0d22efd547247eefc7706306cf7e69a75b52b  docs/baseline/ai/excerpts.md
64ab49d1e8e1b5b0e62f83fd417a12389af0a5c6547fb024debe7f36b0365655  docs/proposals/ai-excerpts.md
4495d897ab11f92c81ae14475b958ab281bb59cb016337b8fecb9ee5208f9b23  request.txt
1df62eae66c17121e87f76f86133838464f97654368dc5ebff31529c3ceaed8d  deepseek.md
3c3468976707b0d4e3bff26c9eb709e118ac2fdcd66a1c60e6dd9f966ca8ebbf  kimi.md
cc2f866476512baf0b365c3bcdcc82d4957e14c144de5e65ca8770edd5c6105b  results.txt
ee8b045cef51a6dc393ff51774f99fc11d52a509722975a3f266920ca5002377  prototype.rs
ed07e3f5a5136202d94e0c07a13a25647d2df95dd1872deef33a4de8072775cd  example.rs
a77e0bcc4cb27b614c14906b612634fcb0004c5a012de2b1425e2c6301d91b91  patch.diff
8864303ead4d8a32a0d99c59748e2fe33eca9042ab9965c22e4974389d0490f2  isolated.sha256
0d502aa118f83801b5e8daeaa138396f4f2b4324e3a7fdcecf9db35ce21f58d8  integration.log
```

DeepSeek 通过并提醒明确保留位置、验证未知角色。Kimi 否决，指出旧 Adapter 可能静默忽略新分支，且要求保留通用无调用和推理断言、全量复验与 Clippy。两者均确认尾标。D2 不通过。采纳默认拒绝策略，原逐值断言已排除非预期消息，仍补回通用不变量。保留统一生成入口，明确四轮和截取策略、Debug 与比较迁移。

## 设计 D3

Codex 复审通过。D3 中 SDK 识别授权摘录，经受信适配器显式无副作用的能力声明后才放行，不支持者在记录与准备之前失败。旧扩展无此消息的请求照常工作。补回历史通用断言且保留精确消息断言。独立工程启动器提示说明 4096 字符和最近四轮边界。格式、编译与严格 Clippy 通过。沙箱中 bwrap 无法创建命名空间，导致四项 Coding 测试失败。相同源码在允许用户命名空间的环境用 cargo test --frozen --workspace 复验，222 项通过。另运行 stream、resume_text 示例。

```text
deepseek | 2026-12-26 02:25:26 UTC | 2026-12-26 02:26:04 UTC | returned
kimi | 2026-12-26 02:25:26 UTC | 2026-12-26 02:28:16 UTC | returned
dfcc54adf3611aec582060ad0bc0d22efd547247eefc7706306cf7e69a75b52b  docs/baseline/ai/excerpts.md
52cbebfd5ef6600e3b8b13783927070f446fadb11d2a49df44bdae70bdaa765a  docs/proposals/ai-excerpts.md
41b18ab74e8b8a2e674fd19604bc2599f274b7c8c7a4bf657e4821ef434a3efd  request.txt
5dca68642d182d9db8961e36828419ca062c582e3441dfd866be16d3fc2ba029  deepseek.md
e453a851c30dbecc3d026a5b63c8c3db6c4b0de5fbb990c87b411be464dbb32d  kimi.md
e7ab67eaeb5245fc213ee7cff61e3223fc8091ceea012e3a6f14035f6b3fc6ad  results.txt
a1dc326303688e0fdd4a50214dcd1415b165bc3a2c576ddf913ad70dd5cbfb65  prototype.rs
ed07e3f5a5136202d94e0c07a13a25647d2df95dd1872deef33a4de8072775cd  example.rs
ca6e6bd17c0490a77a1d1f412b62e8c923e8f38a088a7b4326314311c3a42db3  patch.diff
2e430429453484a73d7153cb3d8fb6aab63d3b2b453d576183eaf1e9a78e7d75  isolated.sha256
e39d11210b90e8c3e71ef597349ea130cef907e1a1ea1e0077cd588e41b61fc9  module.log
808098b6f8233afa947721ec545f7462f2aad5a38766bb5ac986e4d581147854  integration.log
90bb3e361eb969aa8d1e34e1c492a6e47bdce146096d95db2e36957a643e4911  extra-check.log
```

两方确认完整范围和尾标，五视角明确通过 D3，允许正式开发。采纳第三方迁移、CI 与提供商验证建议。本节点以三协议本地服务端实际接收的字节进一步验证。真实厂商契约与宿主授权保留为 P01.2d、P03/P07 的联调义务，CI 环境归 P09。

## 实现 I1

Codex 实现自评通过。治理端使用公开摘录值，模型绑定和默认关闭不变。旧适配器三入口默认拒绝，有明确声明的自选适配器按原位置接收。回复来源经单一装配出口初始化，不含凭证。新增三协议回环收包检查普通和流式报文的确切顺序、正文和无额外字段。外部适配器独立 prepare 也测拒绝。主工程使用允许 bwrap 的环境通过 223 项，格式、编译及 Clippy 通过。独立 AI 包 145 项和 12 个示例入口通过，未再报告 restored_text 警告。主工程运行 stream 与 resume_text 通过。真实第三方服务与完整会话迁移未在此验收。

```text
deepseek | 2026-12-26 02:30:10 UTC | 2026-12-26 02:30:58 UTC | returned
kimi | 2026-12-26 02:30:10 UTC | 2026-12-26 02:31:27 UTC | returned
dfcc54adf3611aec582060ad0bc0d22efd547247eefc7706306cf7e69a75b52b  docs/baseline/ai/excerpts.md
dcb6f981e0b9d08ba248c1dd4c34be56969398223a8b6e54d935571b4c990d8c  docs/design/ai/11-excerpts.md
60fe04e2041b603e5b70b46407999f2d0c12e7f05c7e429107e8b19916ec6f84  src/ai/invoke/mod.rs
01dcddfae46a238b82ca5f3fe4ef6a53fb8bfa9c8eeac28b75505dcca56d813c  src/ai/invoke/assemble.rs
a3b206cef374bf80e6ec5212636c62542cb4437155731f66e0fefa3367d2823a  src/ai/invoke/content.rs
452c520770fbcd69b8b88adf971f6d7bd4c14301442af1d1cbe12ef13ca77cd9  src/ai/http/prepare.rs
324723b48d7cba3645127f9404a3d021e8162994327cf1fa87cea391688cc1bd  src/harness/runtime.rs
b29ccc882c967c737f269ed6c657606ce712319d85d7370fc5b84802ba6892ae  tests/governance.rs
79ff4b1c146453edf68ee2bafa835bd66db708d7fa4c4b68c2d41eb5651d54a2  examples/stream.rs
b27dbe590fed1432a5719974a2785f59dc532ca164297f7770d734a535ff6a42  src/launcher.rs
464981227e3a003ddf267dfdce7b7c85bb08bbc1377b1c0fd309fcad5d8f5868  src/ai/invoke/runtime.rs
36c3f978bed7cf6e7f1c07b224e01fb883b97bb0b378d0e2a2a544b80e529281  src/ai/http.rs
8d69bfa71f0f1f6d0ebb85945dd80822350e66e468eb1709b31554e0f2f04f0b  src/ai/http/tests.rs
e3fd7c8095b33dd72a985d1474161d4061c21eb8c6051cc0ebe1d743ded0ba60  scripts/check-ai.sh
fd34a7536e325e54031c45eb263962e950b954baeb9ec9d141b6232b2c8f00b0  docs/design/ai/README.md
ed07e3f5a5136202d94e0c07a13a25647d2df95dd1872deef33a4de8072775cd  examples/resume_text.rs
b3040b52813d27911957373df67bc1246ded80d4709ac521404728e83c9d4c19  tests/excerpts.rs
d77ce8d51c6f73cc36e3bb8604312d2595d4376c941f1d0a1a723ef8373e56f5  request.txt
cb17f7f690f237cfcaa05b77f35f69c145000c96e16023ba99a8b715819afe5c  deepseek.md
8417f529947541940d36c80225f9e892dd63ad28aaa19c401ec2f14116ad2f8c  kimi.md
e2dc6f373c642bac3b399b8eb1aa77d3d7e9af537a41a1969825c2549334dcc3  results.txt
6d0ae21a568848b110273a137f9d5df05d7aa0ad4171f7c8b82b4172e7f32950  patch.diff
b3040b52813d27911957373df67bc1246ded80d4709ac521404728e83c9d4c19  prototype.rs
ed07e3f5a5136202d94e0c07a13a25647d2df95dd1872deef33a4de8072775cd  example.rs
3e53cf7aa1866c56da33cd223cd3cd2d27b3b776eacfe04451e1803a724de1c8  ai-only.sh
ccd0674bd9787043dad4e97612fdb04aba0dd2114f9bb5393e2101f985dd1328  ai-only.log
e69f4a205546c4b06958131d0c88164699d0b87ddda9b7fc8c86079ae7894555  module.log
e4201b9fe997038e64ff66285800eb2cc5889152cc15b64ab7179e192f5023ae  integration.log
```

DeepSeek、Kimi 均确认尾标并明确通过五视角。两方均认可默认拒绝、来源、历史边界、调试迁移和实测证据，未提出新增阻断。回环只证明三种普通与流式调用的实际收包，结构化来源由自选适配器验证，不能据此断言三家服务都支持结构化。D1/D2 否决保留，D3 与 I1 两轮通过。参见[正式契约](../../design/ai/11-excerpts.md)。
