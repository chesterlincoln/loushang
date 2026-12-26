# AI06 · 历史推理来源

## AI06-D1 自评

原目录与分层能力共同暴露同名切换场景。Codex 在本地以离线自定义 Adapter 合成回复并只准备请求，观察到不同地址同 ID 的内置路线上出现旧推理字段。未发送任何请求。内存原型以私有完整模型值限定推理复用，SDK 交给适配器之前过滤，HttpAdapter 直接准备时也独立核对。两项测试及示例通过，正文保留、跨来源和同来源不同配置均隔离。模型声明不等价于最终账号与工作区权限。调用者仍须选择可共享历史，禁止把整个上下文无条件送到不同主体。工程上正式实现需注意克隆成本，补工具往返正例、伪造公开字段与缺失来源测试，复查历史重建。自评同意这一限定范围的设计。

DeepSeek 于 2026-12-26 01:06:48–01:07:28 UTC 判定 D1 未通过。采纳关于可写 reasoning 字段的阻断。向已带来源的目标回复复制不同内容，原型错误生成了新的推理字段。新增的 5 项复验中 4 项通过，该项失败。需同时核实绑定和内容，并核对所有构造与编码路径。本轮不能进入正式实现。

Kimi 在同一请求 01:06:48–01:10:24 UTC 允许继续设计，但明确测试不足、不能合入。尽管其认为私有来源可抵御字段复制，实际失败证明仅绑定模型不充分。D1 未通过。采纳对 Debug、相等语义和全部入口的检查意见。

## AI06-D2 自评

Codex 复核修订内存原型。同一模型且原始推理内容未变才允许转发，原始内容摘要仅用于一致性校验，不作权限依据。运行时按值接收上下文，三个入口共用校验，内置编码另核实来源，宿主恢复不带推理来源。运行 7 个场景与示例，覆盖从项目回到内置、同址不同来源、同源配置和标签变化、合法工具回传、公开 ID 和内容修改、结构化调用、调试输出脱敏。作用范围限历史推理，正文、附件与工具结果的工作区权限不能靠这里保障。自评设计通过，仍需核对其他专家结论。

DeepSeek 对 AI06-D2 不通过。把工具名称、参数或 ID 改掉而保留原推理，导致错误复用。先用测试复现，9 项里该项失败。另一条关于实际 HTTP 绑定的疑虑经源码与请求错配反例确认已有保护，补入送审材料供核实。D2 未通过，未进入正式实现。

Kimi 对 D2 的同一材料允许进入白盒，并建议补测无来源、字段变化和配置组合。D3 的独立送审在这份回执到达前已发出。对 D2 的意见分歧按实际工具改写试验处理，D2 保持未通过。D3 采用完整值比较，取消 D2 仅对推理取摘要的方案。

## AI06-D3 自评

Codex 将约束收紧到最终助手消息和完整绑定。改用只读值快照，省去对可变结构计算摘要时遗漏字段和编码差异的风险。仅有推理时额外保留一份内容，随回复释放，克隆回复共享原始快照。配对可能删掉无结果的工具，因此将检查移到修复之后。10 项测试与示例运行通过。公开内容被修改或缺少来源时只能转发已授权的可见内容。会话权限、调用者主动转写和第三方自行构造请求不在 SDK 自动重放控制范围。自评同意进入实现复核，原始附加内存与脱敏需在白盒阶段复查。

### AI06-D1 材料与尝试

```text
deepseek | 2026-12-26 01:06:48 UTC | 2026-12-26 01:07:28 UTC | returned
kimi | 2026-12-26 01:06:48 UTC | 2026-12-26 01:10:24 UTC | returned
041f09693fad4ac8dcfc97edf2ab127b6543e80d94f2f091379c53b5eefd8cb1  docs/baseline/ai/history.md
74a47317907a22ad2d5262e65b0dc6dca7525abda05bd68aa697b00f4ab48128  docs/proposals/ai-history.md
753367721347a3e771dc3d81aa63f6188c6a2aa5cabf22aa0a3f60e5d32e29f8  tests/history_binding.rs
a2d14d1552e584fbb6946320d2e9f92b4c85ba62c25beb5e56beb1362cad5956  examples/history_binding.rs
04912d231303a8da9ade0e5a906fba39f1dbefb8e1b1f7f3df8cf5b4c94c1c2f  src/ai/invoke/mod.rs
5d47f445aedd7f6a7f152e4b4892dec3c20b1b4d8578372a2a550c971638cf8f  src/ai/invoke/validate.rs
6dcb3af972256b5b3238edcc57f8d6f115af21a8b6c62933f5a23b1e407dd50d  src/ai/invoke/assemble.rs
6e2842f472a9ec57c7f231a3224cfb0064d84632db5d7267f50038b80adfd086  src/ai/http/prepare.rs
9d4d3f89cea31243d0a8163d32abf72592da5e1ad82cd3e97d30caf21bf044b3  src/harness/runtime.rs
17219a82dbddc1b61f28ca007eed92f1063f425e20540d7e816f1099f872b2cd  request.txt
24058ef8fd7bca4c95597a78a43e5b7006dd2ee40ca7f9644793865e606de642  patch.diff
84b9364c2c83b650d6b9efdc81dcb243c47f2e6588e3bff4069b1223d0bb90e1  results.txt
ebcda1c680c39d9be69ba3163dccca6962a44f4bf2abbb3cf7a61388ffc382dd  deepseek.md
ed7dab93bdb06c895203d7f91167eae3d8da43cf7a6a677d004de47fcf2b4ca9  kimi.md
```

### AI06-D2 材料与尝试

```text
deepseek | 2026-12-26 01:11:04 UTC | 2026-12-26 01:11:46 UTC | returned
kimi | 2026-12-26 01:11:04 UTC | 2026-12-26 01:13:22 UTC | returned
041f09693fad4ac8dcfc97edf2ab127b6543e80d94f2f091379c53b5eefd8cb1  docs/baseline/ai/history.md
9588931173cf27efd1d67c6d14691026a468cdcfa3b50b19b25037f089d085c9  docs/proposals/ai-history.md
5e6b1aee0a772a8aaa071fa421d83f09fbb87704e9131e17b7898b5cf8c44801  tests/history_binding.rs
a2d14d1552e584fbb6946320d2e9f92b4c85ba62c25beb5e56beb1362cad5956  examples/history_binding.rs
7bcab5476fb3b4528375bb64bc2ec2bedf90556529d8fdfb4ee3aceaefa0ba44  src/ai/invoke/mod.rs
5d47f445aedd7f6a7f152e4b4892dec3c20b1b4d8578372a2a550c971638cf8f  src/ai/invoke/validate.rs
f430968e6d6c83d6fa47a10dc9d43fa806ac64c38c72c071ed839cc0567e9a4a  src/ai/invoke/assemble.rs
6e2842f472a9ec57c7f231a3224cfb0064d84632db5d7267f50038b80adfd086  src/ai/http/prepare.rs
9d4d3f89cea31243d0a8163d32abf72592da5e1ad82cd3e97d30caf21bf044b3  src/harness/runtime.rs
cb66cc75f0d7f8c71776608b1c827b5883fb50ea409412766f31104184eab494  request.txt
2c4a4d9b54a3e5c1e6bf7bbea9b125c841fc509e5fefb02cceded9a5437a19ff  patch.diff
d930b37c4d6cfb40a6a6d765fa58df0931fc09f173ed817a47c5df9d5b8b9281  results.txt
fa856eb62e9073f1ca7088e3052ca25219a978444259c25e28f4243afe5f05ec  deepseek.md
b1334b6952f01041e7dc5721904b63a7e650744fefb4a8541d537a822f6a9df6  kimi.md
```

### AI06-D3 设计结论

2026-12-26 三方均明确通过 D3。DeepSeek 与 Kimi 核对了完整绑定、最终助手字段、公开准备入口及作用域。采纳补测无来源、图片、停因、工具顺序和 Responses 路径的建议。正式实现限制来源写入，核实共享成本和公开相等性变化。项目未规定最低工具链版本，不据此承诺 MSRV。整体回归留到交付，先验证变更和使用者。

```text
deepseek | 2026-12-26 01:13:05 UTC | 2026-12-26 01:13:33 UTC | returned
kimi | 2026-12-26 01:13:05 UTC | 2026-12-26 01:14:32 UTC | returned
041f09693fad4ac8dcfc97edf2ab127b6543e80d94f2f091379c53b5eefd8cb1  docs/baseline/ai/history.md
a7e14ab7e44c81a9817c9e7e283ec37188f47914ec62acfe801bc4871c46c55d  docs/proposals/ai-history.md
0d3735a79b1ed55b390d8c5fb0e93edff9dc7508f998444090f470443170d7e9  tests/history_binding.rs
a2d14d1552e584fbb6946320d2e9f92b4c85ba62c25beb5e56beb1362cad5956  examples/history_binding.rs
0720846c5c6977a466ce9000aca3a243757d5ac2896497f7df15eae67ea5498c  src/ai/invoke/mod.rs
f2695ef808fb81a14689a54631e70876d03788992dd5feb48b0e12939f23a0f1  src/ai/invoke/validate.rs
0ef3cf424ba68aad9a4e10b252c230b12cdaf1a343982008b233452f4929adb2  src/ai/invoke/assemble.rs
6e2842f472a9ec57c7f231a3224cfb0064d84632db5d7267f50038b80adfd086  src/ai/http/prepare.rs
9d4d3f89cea31243d0a8163d32abf72592da5e1ad82cd3e97d30caf21bf044b3  src/harness/runtime.rs
a90b5a7ed86eb46c588640a6393f2d995b8f0157ca7e8cc51f407566e61db979  request.txt
087213bd8556374f583a66c7160ef190d79e5631a9ab34679d0b10cddef7dc9c  patch.diff
79b6c47e6edec70b3429cf26fec33e00701f6af13a33c767595f7e720c3f8f31  results.txt
63b5d4bd3aea297c6204d5f424206247ea0bf6f3bf0c77ea120cfd35f0ba9c40  paths.txt
8cb2077c47175ab0f9e53e3f9ca43963f479ecaded4a7e808b1e1c159970ce4e  deepseek.md
50fb8d2ea525c934420c8291a87dd76545645f7c733d708a3d4460c4f8eaf079  kimi.md
```

## AI06-I1 自评

正式变更基于 582b7c28e。Codex 复核了私有来源的创建和释放、宿主只读恢复、配对修复后的过滤和内置编码二次核对。原型共享快照结构保留，来源字段收回 invoke 内部，宿主只能经 restored_text 恢复已选正文。无来源非空推理、停因、图片、工具次序、Responses 编码和 Arc 共享均有直接断言。单个含推理的回复保留一次额外内容复制，代价与模型和输出大小相关，不能承诺恒定内存。SDK 不能辨认相同配置背后的真实账号变化。rustc 1.100.1 执行格式、Clippy、AI 内部及跨层相关 94 项测试和示例通过。自评通过范围仅为自动重放推理的控制。

## AI06-I1 实现结论

三方明确通过，限于[SDK 的历史推理控制](../../design/ai/06-history.md)。DeepSeek 确认三个调用入口和直接准备路径、私有快照及对外行为，Kimi 确认同名、同址、来源变更和内容修改的边界以及合法工具往返。两者均未提出新阻断。D1、D2 的反例已纳入测试。九个文件与提交前差异均已比对送审摘要。材料与原始回执保存在 R2/reviews.zip 的同名版本目录。

除 94 项相关测试外，sh scripts/check-ai.sh 复跑 93 项并运行 8 个示例入口，两批有重叠。live 以无参数方式运行，未调用真实模型。另通过桌面特性构建检查及 agent、governance、apphost 示例。未验证同配置更换账号、工作区或宿主授权、客户端接管，这些仍为 P01.3 必交项。

```text
deepseek | 2026-12-26 01:15:32 UTC | 2026-12-26 01:16:01 UTC | returned
kimi | 2026-12-26 01:15:32 UTC | 2026-12-26 01:18:14 UTC | returned
5429487068bf50ab842dc26505467c113716ed7314751b5c0207551e73e093d0  docs/design/ai/06-history.md
844874ad5711a325d54aca9c54411ec5a8538e7c59a71e540616b43108c2cf1b  tests/history_binding.rs
a2d14d1552e584fbb6946320d2e9f92b4c85ba62c25beb5e56beb1362cad5956  examples/history_binding.rs
5f4020dd327ff147d153bfa92b10b82f1bfc49ffcc1dd7a4b9e99ff8e72c69c5  src/ai/invoke/mod.rs
a04c3b4a1d8c1b1f8fbdf5bc0d3c5e777e12c38c2810898c3cc8f644f991452b  src/ai/invoke/validate.rs
0ef3cf424ba68aad9a4e10b252c230b12cdaf1a343982008b233452f4929adb2  src/ai/invoke/assemble.rs
f5a5fff3a937d46dc9a8e9fec1d12360ceea42203e50c60bfb4e34e74ce37393  src/ai/http/prepare.rs
8161ecd0156713ce93f76b3e58f1ce85b4695ae93e84e704a20557924e241632  src/harness/runtime.rs
073316441674e3aff2ec15b003e9f77cf44903c6d2c5869dbce5a56dd341db91  scripts/check-ai.sh
088272ee63db03f054522548d15fd194eede0bb0726ffb57ebc826c8a7949f0d  request.txt
3ffe9843dd1956529a4235df1b46be8f97e2f54354ce615f1aa52b4d33deac1d  patch.diff
7c2900f2827cd8cae66d200145912ccecf6f0bd7b630a678a2c8f6c6445959ed  paths.txt
a2ea8241f2e79428d51688796e62a2ea7a6d938dc1befcb132c718d09c67c896  results.txt
15173c14a1cc956f106d1269e13edde2cbb6d2ebc651b3179a6b618af9ce621d  consumers.log
d6bfd3e1b252269ff724d1adf5456172574a1fc34a68888104390ddd817d9d3c  module.log
ff774877c1737eeb25dcdf4ac1eb246b0c1961259ae8593f2679455f22f0ffb4  deepseek.md
2c312c5bfb154af6ffe2abb164066a55086c18e8d4ba1a9ab15f10ddde0bfa7a  kimi.md
```
