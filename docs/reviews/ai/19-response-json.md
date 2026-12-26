# AI19 · 模型响应的 JSON

[上游与反例](../../baseline/ai/response-json.md) · [黑盒设计](../../proposals/ai-response-json.md) · P01.2c

## 设计 D1

反例最早在 4cd3b8ba0 核实。隔离原型重新同步 fb5a5d82e 的 src/ai/，送审依据包含原型差异、全部新增源、调用方、示例和执行日志。第一次扩查未复制 routes 目标，保留 failed.log，补齐同版代码后通过严格 Clippy、90 项测试与 structured 示例。记录见 R2/AI19-D1，早期失败记录在 AI19。

Codex 自评通过。消费者在完成前不能依赖工具片段，批次拒绝及普通文字的边界可表达。检查在转换前进行，外层与嵌套载荷分别限额，沿用现有错误及数值类型。三协议本地 HTTP、分片、转义、嵌套、截断、边界值与普通文字均有验证，示例允许使用者区分报告不通过和格式不可信。正式实现再复验 SDK 入口处的超限分类、三协议的合法对应项及批次累计。

```text
# AI19-D1 独立评审 A · /root/ai19_d1_a
UTC 开始 2026-12-26T03:15:56Z
UTC 完成 2026-12-26T03:16:13Z
# AI19-D1 独立评审 B · Codex /root/ai19_d1_b
开始 2026-12-26 03:15:59 UTC，完成 2026-12-26 03:16:16 UTC
7889fa2f10094b6f01972e0cf1ccbf8f690f3d1fba323f2f136c5bf54d3d5485  docs/baseline/ai/response-json.md
ee5f69be77eef54d05a7c41023337eb7c89a48477e83ba4cd754dc951f7ae377  docs/proposals/ai-response-json.md
dfc09d928b13ac5a5c49bae606f304c13a7b5cb43719f1da724d70f18d4b1139  request.txt
e7be50f2ff966943049f223869d776a24aeb49db61df777d6338785900e039b5  agent-a.md
fa3b5c79945a3cda2aba62b413ec81bb6d211f9fec56ca6735c048d503f4fdee  agent-b.md
376fb4e5f3bb2c191f2bc8c1829a1c6c152851aa54d2d1c635c4eca6eede52f0  results.txt
ac34face51478fbf3566d9f29750ec947a11f1fa8446cc90cc04b1f5665707d7  patch.diff
997e12ba974f1ba0f96e1ba8bfdca3744c2feaa87275426a088f3a00de6fffda  isolated.sha256
9d01cda7d54c307927fd864622b8f47411e6e477630ca5eaa34677ba01615152  intermediate.log
04ebd0943cd9d1c34c12823030c941402dcb351bd2905346d4b3061035ec4071  failed.log
85aa54d6ebced2f6ff57b52f1e9b594442a10e567734df6d1070f957b8108289  ../AI19/first.rs
594618ff30c3497e83d5fb19f92475a2f26c10ddac0b13c256fb863078fb369f  ../AI19/first.log
f2b6bb100af46e3db64a3ee90dec65f1ff1f1946cdd52e3c3dd32a1053dc0bb1  ../AI19/before.rs
04eefa7a3043183a52954a270756fbfc11bb9296473d76bd7f336ef50af85bb1  ../AI19/red.log
```

两名 agent 均针对 D1 明确通过并建议查验下游特性合并。复核发现启用 serde_json/arbitrary_precision 时 1.25 会被自定义 Visitor 读成对象，影响能力复用，Codex 撤回 D1 通过。当前主工程仅启用 default、std、float_roundtrip，现有构建未触发。保留失败证据，以新原型重新送审。另采纳两项建议，直接从公开调用核对工具批次累计超限，明确 SSE 单载荷范围。

    68c44cab3e7cfc0ca515ca202ce0e8d60a736f0e88bf663a810d4a6830c64332  extra-check.log
    7c20c8f2379a0893ac3ecf49e989cfff3cc9fa32ce2525d37a0f0d386a7745ee  prototype.rs
    9e7fb9f6d119f333f13abf5e738f402531921a1195da6e4a001df4cd81c26338  more.rs
    ee5f69be77eef54d05a7c41023337eb7c89a48477e83ba4cd754dc951f7ae377  proposal.md

## 设计 D2

基准 fb5a5d82e。Codex 自评通过。仅由 Rust 处理容器边界和剩余额度，具体标量解码交给 serde_json。借助流迭代器的消费长度保证边界推进，避免把合法业务字段当作数字。隔离工程常规 94 项、合并特性下针对性 12 项通过，公开示例分别运行。新增容器分隔与无效输入反例，批次的 65,536 与 65,537 个值从公开入口得到预期结果。保留两组数字特性测试，未声明整个 SDK 支持所有下游可选特性。

```text
任务名 /root/ai19_d2_a，Codex 独立 agent A
UTC 开始 2026-12-26T03:18:04Z
UTC 完成 2026-12-26T03:18:21Z
# AI19-D2 · 独立 agent B（Codex /root/ai19_d2_b）
UTC 开始 2026-12-26T03:18:08Z
UTC 完成 2026-12-26T03:18:35Z
7889fa2f10094b6f01972e0cf1ccbf8f690f3d1fba323f2f136c5bf54d3d5485  docs/baseline/ai/response-json.md
41f3f290a9cdd097c0ae6242dcbddb54897f4ab825006e528f2302d1c1c51da3  docs/proposals/ai-response-json.md
b8be5e4837503e28167b1b598a6fce495fab2eae8150b6128f073c5dcb672a22  request.txt
1ee1460ec6e28ddc9642352e5fa56c1eaa41fc6052da58646bee4842ea7e5c36  agent-a.md
b69d1c14e8c8cf608d6421b2a46073ba9378d73c506c2b3fb75d7882790319cf  agent-b.md
569162499b199f2dbf635f8a68e3129bc7dc6917b4020895272f7fabd83c1a42  results.txt
ac34face51478fbf3566d9f29750ec947a11f1fa8446cc90cc04b1f5665707d7  patch.diff
2815f17cc77e5e5109e34b771ce5a4d0633b71a95cdc55fd9c0dcaf878425824  isolated.sha256
68c44cab3e7cfc0ca515ca202ce0e8d60a736f0e88bf663a810d4a6830c64332  failed.log
```

A 通过并指出边界处的错误优先级，B 明确否决，提出刚好 65,536 值后多一个逗号的反例。Codex 复现，原型误报 Limit，采纳并退回设计。保留 AI19-D3/negative.rs 和 red.log。已补外层 HTTP、公开结构化和内部分类的超限与缺值对照。

    be6c8ceecd3279dad858dc936a769431036723a7783c38764bb84bb5baf9d96d  prototype.rs
    eb4b272ebe7606f20a8542945e14da6044a10da0c3485ad216eee9d4e7205e9e  more.rs
    41f3f290a9cdd097c0ae6242dcbddb54897f4ab825006e528f2302d1c1c51da3  proposal.md

## 设计 D3

基准 fb5a5d82e。Codex 自评通过。先确认下个值有合法起始字节才扣减限额。既能区分尾逗号和多余值，也能避免为错误分类继续处理超限内容。公开使用者获得明确错误类型，三协议共用入口，错误不泄露原文。默认 97 项、合并特性后 15 项通过，示例均复验成功。未将边界错误当作不影响批准的建议跳过。

```text
# AI19-D3 独立评审 A · /root/ai19_d3_a
开始 UTC 2026-12-26T03:19:26Z
完成 UTC 2026-12-26T03:19:43Z
# AI19-D3 · Codex 独立评审 B（/root/ai19_d3_b）
UTC 开始 2026-12-26T03:19:31Z
UTC 完成 2026-12-26T03:19:48Z
7889fa2f10094b6f01972e0cf1ccbf8f690f3d1fba323f2f136c5bf54d3d5485  docs/baseline/ai/response-json.md
73a78a2a57ff3a8836506386fc4c3301ce52d7a90cd2deed4674d6d5b1ce6b98  docs/proposals/ai-response-json.md
73c526dc0d6998fc40b7eda62cee2f1b656a3891e7ecd6c4b8c2bc46fcaee111  request.txt
e65b9b290c287e595ca6ff130235a230421a044bc3a6327e953b4c40f9d54fe7  agent-a.md
330db8950bdfeda01f9aab991752add41023b63a5ef0c93622e950ce09112ca9  agent-b.md
7c199e797b959a4079e95329425e5f13b9d5696c92e617eae396c2f0629b9fa2  results.txt
ac34face51478fbf3566d9f29750ec947a11f1fa8446cc90cc04b1f5665707d7  patch.diff
b3bcdc7b15febc88e9b22270b5a05f79b27804d4a0d133a432eddaf10e35cf46  isolated.sha256
fd294a42ab000d55fdc27cd96c1b4f661b187fa222ea40e0c623d8a3f701d7db  negative.rs
0a45d3fd1294e0cd7c144522257ffe6c8b2d908d48ad1ef79d5162b384d25297  red.log
```

D3 两名新 agent 分别确认五视角通过，核对词与摘要一致，Codex 复核通过。正式实现保留同版方案和验证，采纳补测额度耗尽后残缺数字、字面量与缺值重名的建议。补全限额、审批与自定义 Adapter 说明。

## 实现 I1

基准 fb5a5d82e。先核对 D3 的 9 个源码与示例文件摘要，再加上耗尽后的不全字面量和重复键优先级断言。Codex 自评通过。工具与结构化歧义在确认前被拦截，HTTP 在分派前防止重编码丢失信息。按合法起始字符判定超限，保留标量特性。使用者文档区分模型陈述和真实检查、审批与外部适配器责任。通过工作区全目标 check、格式和 AI 脚本检查。主工程和剥离上层后的独立 AI 工程各 236 项，分别运行 20 个示例入口。独立工程额外启用 serde_json/arbitrary_precision 后定向 15 项及 structured 示例通过。live 无参仅验证不联网提示。

```text
# AI19-I1 独立实现评审 A · Codex /root/ai19_i1_a
UTC 开始 2026-12-26T03:21:28Z
UTC 完成 2026-12-26T03:21:45Z
# AI19-I1 · Codex 独立评审 B（/root/ai19_i1_b）
开始时间 UTC 2026-12-26T03:21:32Z
完成时间 UTC 2026-12-26T03:21:49Z
839812396e319a08e224db581684a852fc50c03937d657f530163842ebd94b19  src/ai/mod.rs
0ae1a42714c51b41d0b4c7fce762e0decc212e88cbf4e9b696f6f1adb73e69a9  src/ai/http.rs
1c7518458dcc5fba2ab6e8ef05f92b469144427a0bdb0667b5550abc583e2f12  src/ai/http/decode.rs
b9c6602c91b12f9fa34e287414c94ba4dbbbd5ff5054aecf9e7f96d005d13f16  src/ai/http/tests.rs
01a149f36a6ffabaec9f90c30c11b076d21f97d5737a89b5ebbee2326a1e0e64  src/ai/invoke/assemble.rs
e5c275bf87b9799fecb737b319aa3929cf69dcb3beb1b00c1ad5a28d7f3d0540  src/ai/response_json.rs
c795964e556228bcc4a13220f9a3070ac4c09347295b1ad6d6948667e2afcb35  src/ai/http/tests/response_json.rs
91779b788ac851186a1d62161f0992b21313051ec4810737c95e1c578268f30f  tests/response_json.rs
7dfd6853a06fa8974e86d97596673f6684efaa15f91f1f6d8ac4405e76864ae6  examples/structured.rs
7889fa2f10094b6f01972e0cf1ccbf8f690f3d1fba323f2f136c5bf54d3d5485  docs/baseline/ai/response-json.md
73a78a2a57ff3a8836506386fc4c3301ce52d7a90cd2deed4674d6d5b1ce6b98  docs/proposals/ai-response-json.md
b710359197499501a725da632556cb01603e9c5272011b14b4ab88fa8e0f450a  docs/design/ai/19-response-json.md
f9a37b5250f4c72baafa535a190111592fe47b92ed61233bc84e1b6bc267028d  docs/design/ai/README.md
cb9883d1366022c2c32e6cf782ee35f0b33da8b22ee9e5808c7ff5083b8bc035  scripts/check-ai.sh
6a533009cbb2d3958335456b5ff72e3ae0e496b38ad2d55cca3150a37070d28f  request.txt
780029a8a528bb12b0d57dd857e270c31c3f38bd1da2c8a06d78128e803f50b4  agent-a.md
d89391570986c2a2d64c20e00f0ef22abe50bc0224ff8a0cabce5c85c6446e44  agent-b.md
aeeaefed315519a2c92137ffef8e2c3e3f6f4c3088dddcf13ff74e128c99ffb6  results.txt
17f55d21dc7ec2777f472dbfea2d9cd615b6ffadfd511e08d004bc8751cdedcf  patch.diff
849ffb321113f8819acae58831f763f249f64a16a8df500eb089225b8d14ce19  module.log
fe06c04d2abcd424df63e1c9f012b5a23be0179e3da5049ba0a47d59920cca26  ai-only.sh
4887e9ec277be28fe2dfdd7f3d8a15ef67ea6928d2974296f1614acfd8a4d4da  ai-only.log
22ca027aa210d70ff01bff1e4a2d7843bdf534889760ac0d363e08f4be395817  extra-check.log
8c6450198dcebc55c0333b407c3aa14937cbf6a1326656fef31d2b2400204b83  extra-check2.log
```

两份独立回执核对摘要、尾词一致，五角度全部通过，Codex 确认通过。归档 extra-check2.log 补列合并特性实际命令与特性树，独立工程执行 cargo test --frozen --features serde_json/arbitrary_precision --lib response_json、同参数 --test response_json 和 cargo run --frozen --features serde_json/arbitrary_precision --example structured。P01.2d 的 Responses 接入测试再补跨事件拼接转义重名参数。未验证线上兼容性。
