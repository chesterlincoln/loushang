# AI12 · 工具、请求约束与预览一致性

## 设计 D1

基准 66c923826 与 lane/gui@0ab5bc1c26d9。在独立 AI 工程做公开行为实验。原版六项负向测试均失败。首次原型修复后仍有一个 Protocol 失败，因模拟适配器对 ToolChoice::Named 仅返回正文。修正为按指定名称发出完整调用，增加明确名称断言，再补用例。未放宽原断言。原始六项版本见归档 AI12/initial.rs。本轮完整测试见 prototype.rs，独立示例见 example.rs。

Codex 自评通过设计。对使用者来说，撤回当前工具定义不能阻止合法读取历史，也不能让新调用继续指定它。约束一致，默认拒绝未配对批次，只允许显式修复。原型的全上下文复制不适合正式实现，需借用进行严格校验并保留 AI10 预算。测试需在正式工程联调 AI11 新摘录与批次边界，补齐三协议和显式修复行为。调用选项和最终报文的推理细节仍在 AI13。

```text
deepseek | 2026-12-26 02:20:45 UTC | 2026-12-26 02:21:52 UTC | returned
kimi | 2026-12-26 02:20:45 UTC | 2026-12-26 02:25:10 UTC | returned
5bdd76469e63d29f7d5eff72e224db6928bb1d8fb46b15c6034e8ae29ae16691  docs/baseline/ai/request-validation.md
79cf4f32dc1c3e512a11161c86c8c3d7bfb11f00193880ae449ec376b010b426  docs/proposals/ai-tools.md
5b4dcd65fd6e62e4b8fe90a06025a12961a8a478aeed2428645fffb68174098c  request.txt
99cdb9355fb8e9d08b2e0dfe937876dd54c6e6cfac80aa089465f24167616641  deepseek.md
2002fa89934720615e80764552e0322b17751d036ae523db42326de658a034b6  kimi.md
cf383816227985f94488800077178affa73f22b4d6c0214643eefd4ee16ba16e  results.txt
19809ffea50fbe3e6d0ac7c34b6fb00cb3f8753d1037e774f5268cb25a93976f  prototype.rs
c4820751678e45d13519c11a88ad87f282368591f1741baf09e50d3c03590baa  example.rs
a2aadbb7033c008ee025dc1400702b52e986489311e2868a7fbffd2f05f966e0  patch.diff
0fde0ecb10ee456ce804c9f671fe84545fff1e181ea839d934083180f625e63e  isolated.sha256
87e1ceb6f341bc000acf352c048b5573b9b82a398c8c1a72fb70629822db609d  red.log
4a6ac01a647bdf181d7988885e724f4a34132eedf678298b7b9d66b59a280655  failed.log
```

两方完整收到尾标并独立通过公开设计，原型不可直接合入。采纳严格模式使用只读借用、仅显式修复接管历史、限制负载、核对 schema 资源的要求。正式联测将验证三种协议、带摘录的配对、Auto 选择实际生成调用时结构化拒绝、报文一致、预览不改历史和大输入。新增资源规则按设计增量复审。全工作区另在 66c923826 核对。

## 设计 D2

Codex 在同一 66c923826 独立工程追加预算原型，复核通过设计。128 个签名、单件 JSON、文本合计、节点数、深度分别约束不同放大路径，预览及 SDK 对修复前负载一致。正式实现必须避免原型中的 to_string、上下文复制和累加，用借用、有限计数写入和安全扣减，不能把规模限制描述成安全执行任意 schema 的沙箱。新增两组边界和历史修复用例后十项通过，示例复跑。另在 66c923826 默认工作区复验 215 项通过。

```text
deepseek | 2026-12-26 02:26:58 UTC | 2026-12-26 02:27:20 UTC | returned
kimi | 2026-12-26 02:26:58 UTC | 2026-12-26 02:28:25 UTC | returned
5bdd76469e63d29f7d5eff72e224db6928bb1d8fb46b15c6034e8ae29ae16691  docs/baseline/ai/request-validation.md
a6276ff30afd1309447b62341a863754e611b96befe48f9102f2bb7b3ee9c749  docs/proposals/ai-tools.md
6136dd0584b0c6ec006d199982fd0a33811de86f38d6756079b74f4d87f85d14  request.txt
d97a88254fa626b12142163f859a296cb6685bf2874262aae35d2a63ea4cfc3b  deepseek.md
d9486c43def3c17fbd60d327a240ea8938d032f2118e0a0c12ffaee3c60728f9  kimi.md
b4dce5a8d5920a4ca3b499e03118585f3e4bfd8d288c56a692f3927fef853c04  results.txt
ce59de1112b3d296745feb1ee7db090c60a490feb3c0a823094b6f6e6f87dd92  patch.diff
526f8de962e2f1c809529897b947cde8fd8677c84d2ca85a72af4f3b96ff0453  prototype.rs
c4820751678e45d13519c11a88ad87f282368591f1741baf09e50d3c03590baa  example.rs
7d6adb23dc528cc4dfcb289b1839b42cb70f3e7652a3e25376a47c89457d32ad  integration.log
9ce854b636efd53ab0b4ed753fd8451fb3ada0bae52c3342d57cce64b0c7fe39  isolated.sha256
```

两方均确认完整尾标，增量与整合设计通过。采纳安全扣减、限额 Writer、严格借用检查、旧输入迁移与诊断、补测新助手摘录的要求。实现尚未通过。

## 实现 I1

Codex 送审前自评通过。基准 b391ea5bc。调用者的上下文不在预览中复制或修改，原 SDK 明确修复仍可用，三协议回环验证了预览、记录与发送正文一致。AI11 摘录分隔不同批次。工具定义撤回、错误选择及大请求有对应诊断，结构化 Auto 不执行意外调用。保留编译 schema 的时间和内存限制说明，未将此视为不可信代码执行环境。预检按角色和预算顺序，ID 索引借用原值，删除位置与既有顺序一致，限额写入器按 UTF-8 与转义计长。

主工程格式、check、严格 Clippy 通过，允许 bwrap 的环境执行 cargo test --frozen --workspace 通过 236 项。tool_preview、resume_text 正常。独立工程 158 项与 13 个示例入口通过，live 未提供参数且未联网。

DeepSeek 首次针对五视角明确通过并逐项覆盖末段运行结果，但仅返回 [AI12-I1]，没有完整复述 [END AI12-I1]。为核实材料接收，保留本次结果并再次单独送相同原件。

AI12-I1-r1 为 deepseek 对 AI12-I1 原始请求的重试，正文和标识均不变。Codex 核对原件无变化。

```text
deepseek | 2026-12-26 02:35:42 UTC | 2026-12-26 02:38:31 UTC | error
e9de570d3192c6dd8e29a2f144bda74bf1c7c80451aaa1a27d50398e8e844ffd  request.txt
80b6e44fe1ab0472ba04e5387eb33d50f65eae8e85f9cf86293c3713e01a4e03  deepseek.md
```

R1 返回超时，按同一原件重试。

AI12-I1-r2 为 deepseek 对 AI12-I1 原始请求的重试，正文和标识均不变。Codex 核对原件无变化。

```text
deepseek | 2026-12-26 02:38:43 UTC | 2026-12-26 02:41:32 UTC | error
e9de570d3192c6dd8e29a2f144bda74bf1c7c80451aaa1a27d50398e8e844ffd  request.txt
80b6e44fe1ab0472ba04e5387eb33d50f65eae8e85f9cf86293c3713e01a4e03  deepseek.md
```

```text
deepseek | 2026-12-26 02:33:07 UTC | 2026-12-26 02:35:28 UTC | returned
kimi | 2026-12-26 02:33:07 UTC | 2026-12-26 02:41:37 UTC | returned
de279dc5580b8a079021b079b8351aa42800a1d1a4b1a1a4e2db92fd156abe70  src/ai/http/prepare.rs
aeca539880cd3bd59d34a0c610fc8f3b3c35327ba4b40c41b037ea315b60b08c  src/ai/http/tests.rs
21323650e28a580ad0ca07a6252916f1d6c050da319fbfb6f39a4bf6362db39f  src/ai/http.rs
34347e7765372acd9c06740cb2de993f36f317aee2b11659e6b26c552d98aa6c  src/ai/invoke/mod.rs
768604d8c910d2fbf82f265d8d1533c39f18443b02dc876f646783cbf1aadc2e  src/ai/invoke/validate.rs
11d92417c5429a84c4f45290d8cde1525d7808791a32e9f35986dda76e5dcc07  src/ai/invoke/validate/limits.rs
49a14f1c939eb306ec923a2928aa0bba72b706eb383bee11394082863db1966a  src/ai/invoke/validate/pairs.rs
4aebb737f2ea2404411238d3de7eb5e018a22ccfc67eda66fe6b446e7b4cecaa  tests/request_preflight.rs
c4820751678e45d13519c11a88ad87f282368591f1741baf09e50d3c03590baa  examples/tool_preview.rs
396787ac917459080c6487f815cc105fd8050c2cee6a59e8965cc981a8ee1147  docs/design/ai/12-tools.md
5bdd76469e63d29f7d5eff72e224db6928bb1d8fb46b15c6034e8ae29ae16691  docs/baseline/ai/request-validation.md
112191d12f522f363605d782117f77851c66919e064bf4e863d330cb1ac7e7a1  scripts/check-ai.sh
cc0fb9609945cb52247956d1762ec6b1c0b7a2ef9fc26697da363d39c2fabc72  docs/design/ai/README.md
e9de570d3192c6dd8e29a2f144bda74bf1c7c80451aaa1a27d50398e8e844ffd  request.txt
e121d5452c3f49b30c6cdf39ff77c0f3e17c28fa2dd103d21fc0ef682be71e11  deepseek.md
d2137f965999b2707f14f1f7d3ccd7895add55a747ff8913034c250cf604328c  kimi.md
96c151af4aafc0f0c5fde21ce5b084c1f33763f75e0f923ab2556043a08b0a9c  results.txt
1deee577a464342939850c68c9f720bb70fda06a7f5d576302ba19a0dd1881c0  patch.diff
3ae1e8ae6c6b839fef77dd8bdc1c39a9aa8c7a3cc83dca0cec6d6d6accf74a6d  module.log
32636bcd6ca081d5fd9c11bf1005eb7298eaba9ab1931ed96232c7143413491b  integration.log
359e3ac93619b9de24c43065975bd4e7fae0894737ec14883ccca9589664a6ba  ai-only.sh
033bb0ed7d97ee9759a16405f1c333c53f384027420f6dc04648f991c3dba884  ai-only.log
```

R2 再次超时。Kimi I1 五视角明确通过，并具体核对到文末三协议六组对照，但尾标多了 -REVIEW。两方意见有价值，仍补做同一版的关联路径完整性核验，核对最后一段、最终实现和跨段合并。超时不作有效结果。

## 实现 I2

I1 送审代码、设计、验证与材料清单未改。I2 仅追加核对尾段和关键连接处，I1 原文已完整提供给双方。Codex 复核相同六组录制、实际请求及严格预检、规模复核的顺序，确认不改变授权与配对职责，I1 与 I2 合看通过。要求复述末段唯一校验词用于确认接收。

```text
deepseek | 2026-12-26 02:42:00 UTC | 2026-12-26 02:43:40 UTC | returned
kimi | 2026-12-26 02:42:00 UTC | 2026-12-26 02:44:53 UTC | returned
de279dc5580b8a079021b079b8351aa42800a1d1a4b1a1a4e2db92fd156abe70  src/ai/http/prepare.rs
aeca539880cd3bd59d34a0c610fc8f3b3c35327ba4b40c41b037ea315b60b08c  src/ai/http/tests.rs
21323650e28a580ad0ca07a6252916f1d6c050da319fbfb6f39a4bf6362db39f  src/ai/http.rs
34347e7765372acd9c06740cb2de993f36f317aee2b11659e6b26c552d98aa6c  src/ai/invoke/mod.rs
768604d8c910d2fbf82f265d8d1533c39f18443b02dc876f646783cbf1aadc2e  src/ai/invoke/validate.rs
11d92417c5429a84c4f45290d8cde1525d7808791a32e9f35986dda76e5dcc07  src/ai/invoke/validate/limits.rs
49a14f1c939eb306ec923a2928aa0bba72b706eb383bee11394082863db1966a  src/ai/invoke/validate/pairs.rs
4aebb737f2ea2404411238d3de7eb5e018a22ccfc67eda66fe6b446e7b4cecaa  tests/request_preflight.rs
c4820751678e45d13519c11a88ad87f282368591f1741baf09e50d3c03590baa  examples/tool_preview.rs
396787ac917459080c6487f815cc105fd8050c2cee6a59e8965cc981a8ee1147  docs/design/ai/12-tools.md
5bdd76469e63d29f7d5eff72e224db6928bb1d8fb46b15c6034e8ae29ae16691  docs/baseline/ai/request-validation.md
112191d12f522f363605d782117f77851c66919e064bf4e863d330cb1ac7e7a1  scripts/check-ai.sh
cc0fb9609945cb52247956d1762ec6b1c0b7a2ef9fc26697da363d39c2fabc72  docs/design/ai/README.md
cfe472d24b6b26ba6d46d0fae2f8e4668f22bc02a6213989fb5a07a79cecb5b4  request.txt
9d12356bddb75b264b1d23b55c87cc412f1b5c562e940fb81b486134937b7786  deepseek.md
13368cb8818775058c8a37d0ac394d0b3a65b05e873ff03b4e8187f7c931d5d6  kimi.md
96c151af4aafc0f0c5fde21ce5b084c1f33763f75e0f923ab2556043a08b0a9c  results.txt
```

DeepSeek 和 Kimi 均复述了唯一校验词，五视角明确整体通过，无阻断。I1 给出完整变更、用例、关联代码和结果，I2 同版复核最终调用顺序、所有新校验与测试、三协议正文和相同结果。已逐件核对两轮 SHA-256 与本地一致，原文件无需再变更。三方设计与实现通过。受信 schema、外部提供商支持和未来插件授权的边界仍按设计执行。AI13 及 P01.2b–d 独立验收。
