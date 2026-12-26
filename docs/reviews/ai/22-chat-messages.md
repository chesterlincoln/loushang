# AI22 · Chat 与 Messages 接入

[基准与反例](../../baseline/ai/chat-messages.md) · [黑盒设计](../../proposals/ai-chat-messages.md) · P01.2d

最初的五项独立回环故障在 6f53bbf71 复现，见 AI22/before.rs 与 red.log。在隔离副本验证设计的同时，同步最后通过评审的 AI21 版本复跑。AI22-D1 的 intermediate.log 与 more.log 为最初两次针对性验证，before.log 和 extra-check.log 为同步过程中的回归结果，最终结论仅基于 results.txt。

## 设计 D1

基准 d71f85f8d，Codex 自评通过。单候选的身份与停止原因分别核验，终止标志不能覆盖既有错误。对完整和流式消息按层级核对输入，避免把业务参数当作错误。五项失败转绿，补 AI18 两次用量事件及满队列取消的观察和记录断言。示例仅展示归一化终态，回环负责验证真实 HTTP 映射。隔离工程严格 Clippy、194 项及 stop_reason 示例通过。

```text
# AI22-D1 独立评审 A（Codex，/root/ai22_d1_a）
UTC 开始 2026-12-26T03:41:37Z
UTC 完成 2026-12-26T03:41:56Z
任务 /root/ai22_d1_b
UTC 开始 2026-12-26T03:41:40Z，完成 2026-12-26T03:42:06Z
40f9c373e6ebe7cdad686a8ee502005f5a6e702a05a86939559e3c70741f789c  docs/baseline/ai/chat-messages.md
d27a1a9889dbff7064d32fd314e5dedb4aade33d91b7656d6445f135b8548267  docs/proposals/ai-chat-messages.md
380acb6de68a945ca740f806c184278cb398aeeb8ed47687c2aa5feef6506bc8  request.txt
0e19ea6443436b69104f01e9a9e533f630f36cd82251c4a55bde29e5970b8d9a  agent-a.md
de9fd6a074b3a25b68daa15c9b005b332131cbbd3641b4236e69e90fa6097a52  agent-b.md
f3f7ad14643408977f32242888bfa654106556eba0f60b7441a15207670f78ee  results.txt
12eccb49fb596c4f6cabe7f44cedcaf8cff2eba58657281dcb920972ab662e7d  patch.diff
7c691d2bd2687eec59afbd8eb1a0b0c3324508d49e74aec0934ea0c803c63cea  isolated.sha256
b57541d2fef3b856388dd396bdd280a113e1a3686acb5c70d588e38a89b639aa  prototype.rs
75a4075139ae0e8a0eb68d0c470ca9f64686d8cca434f0e81d83f869c8ba807e  more.rs
d27a1a9889dbff7064d32fd314e5dedb4aade33d91b7656d6445f135b8548267  proposal.md
eca7c249c502637a65511a7aa59b7c59307b7cd33aa14c6be04f11170ed54fe5  negative.rs
6b2165d27dbd8a86d103d865f95c5ba70a18e8c4da21a6b42d4756f4849b4490  more.log
978a5032d64bd4349c03c55a6ae70449da8cace0af14b7b782363d911c398cfa  before.log
cfb08e8726b13a9a6d62313cf531e8c5a2aa58b6f199fc0c4592e8eb62377017  extra-check.log
9f4e9f8ef113a565aebb8e8aeaca645e80413e56486648b62a4c40572a28b281  intermediate.log
2a8bc6d72631b1c33edd078234f1d6e1c11a5bcdf9be3b3eafdc3075f344d804  ../AI22/before.rs
e8d0428bb648824f0870a8cec188a05f6b596065c7752341ebc0448f4f0d71da  ../AI22/red.log
```

D1 两名评审均否决用量对象可隐藏错误与停止原因，A 还指出 Messages 的终止增量可吞掉文本。Codex 在隔离回环复现两处错误的成功结果，采纳并退回设计。新增完整和流式工具、损坏用量不发布、保留前次计数与合法空输入的 Schema 对照。保留旧有 Responses 入口防线，并添加调用失败时丢弃预览的示例分支。

## 设计 D2

基准 d71f85f8d，Codex 自评通过。两项独立反例在 D1 复现误收。分层约束用量和结束字段，先检查工具输入类型才展示候选，保留业务 JSON 的自由度。检查 stop_sequence 与原因的一致性。空参数依 Schema 接受或拒绝，损坏用量不前推，模拟错误时示例丢弃暂存信息。隔离工程严格 Clippy、197 项及 stop_reason 示例通过。

```text
任务 /root/ai22_d2_a
UTC 开始 2026-12-26T03:45:42Z
UTC 完成 2026-12-26T03:46:05Z
任务名 /root/ai22_d2_b
开始 UTC 2026-12-26T03:45:46Z
完成 UTC 2026-12-26T03:46:09Z
40f9c373e6ebe7cdad686a8ee502005f5a6e702a05a86939559e3c70741f789c  docs/baseline/ai/chat-messages.md
fc637a745d264474aab528deba76d157fbe0a3fda8ef3d07c76c62d6ee1a2f23  docs/proposals/ai-chat-messages.md
6750e2fbc4513c9d05d0f2a4e6339ec4da86c012f2b929b8a44cfd4a44139385  request.txt
b91a972af1809ec82cf711a37d81d5a63923f1835e7d9ab4274e884ac308346d  agent-a.md
440a7941cdaafd208fc0bb969fc29523fe75257746c4b16f09e0bb4587b2d96b  agent-b.md
2e441d945c1f7ec5bc8446b49aec98117783c2f89e60f3e0d2eb3dba815c54fc  results.txt
afe0047bb3abe6f22a714d12aaea236369682b4a64b760fb286d71ad4b9fce73  patch.diff
576c7bbdfc6bc68fac52863183c0fbfa0d891efd0c87fdd704fa120d10c134e0  isolated.sha256
b3f4aea61b61e9e66a3c913ec7021468bf1fd77f23f0e277ec2062f9e767c673  prototype.rs
f334cca52bcfc2d10cabdbd46ef30d127511ad98bafd79cbe3a0a426131682ca  more.rs
fc637a745d264474aab528deba76d157fbe0a3fda8ef3d07c76c62d6ee1a2f23  proposal.md
1637544f2330c20d0fa7c9681d3b507458d55b7958430efd383e6deaa4901f3d  red.log
27bad19911ad8973c75b990d6b091cb0f4f454ba0b30c57f508f22ae448ec7dd  negative.rs
```

D2 未通过。A 指出明细套明细，B 指出缓存计数放入输出明细、停止增量含 token 数。两个测试在 D2 复现，工具误确认并发布输入 3。采纳按层限制已知计数及明细、补三协议共用入口、业务参数同名及成功提案示例的建议。D3 限定可识别键，不递归解释厂商扩展。

## 设计 D3

基准 d71f85f8d，Codex 自评通过。用量字段按协议与层级分别收敛，三协议完整和流式损坏用量不再确认工具。检查两项新增失败回归转绿、同名业务参数与合法分桶计数可用。示例对照最终交付与失败丢弃，待授权是终态之后的独立操作。隔离工程严格 Clippy、199 项及 stop_reason 示例通过。

```text
任务 /root/ai22_d3_a，Codex 独立 agent。UTC 开始 2026-12-26 03:47:16。
UTC 完成 2026-12-26 03:47:40。
任务 /root/ai22_d3_b
UTC 开始 2026-12-26T03:47:21Z
UTC 完成 2026-12-26T03:47:47Z
40f9c373e6ebe7cdad686a8ee502005f5a6e702a05a86939559e3c70741f789c  docs/baseline/ai/chat-messages.md
ae822b9d79d6109848dd98366247aa02fe59261825c83ba560b05638f0f3c871  docs/proposals/ai-chat-messages.md
374d5eed137d91a999d72f57b8dbce987ba53fccfcc720a3b1ac5fc92c9c75b1  request.txt
eb91580add49a1adf97d8a7eef809a36a0b9ff2c84a62ba7619821d3dc0038f8  agent-a.md
3883c61d8bdfa107e2fe8af2727647a73afdb1ec19fb6809d4186925de48e446  agent-b.md
5a009cd9adede45fc632af45aae15f1781553d772888ef5d52bc1ff712a1cc39  results.txt
460ac3a45638c2f2605a4471cefd17c907a55067c2cc3ff278ca0a988af5dee2  patch.diff
7a45be6ea026003496b7ad14deb75a4b5839f2b216c3451ab830a8396ab99876  isolated.sha256
2f21d69f99a76ec7a04a4a015538ecf51109f3da4a1c72e435f7f0c20f058047  prototype.rs
d1fbe1bcd9afb964a0ef77c2fc495ff657bc1c64c8765a8fd540aaf1305659bf  more.rs
ae822b9d79d6109848dd98366247aa02fe59261825c83ba560b05638f0f3c871  proposal.md
df52ec25a45bf2365cd06ce107bed0c2efca950664f1b921471e1e4cdaf622e5  red.log
f3d07cd93560acca25ae33389baa71167bc5c1abcd5a5cccd8849689361fa44a  negative.rs
```

D3 未通过。A 指出工具身份错位，B 指出停止原因旁夹带内容增量类型。D3 复现错位 function.id 仍确认工具并发布输出 7。接受两方建议，增加完整及流式冲突、原用量保留和业务键豁免断言。示例补充适用范围。

## 设计 D4

基准 d71f85f8d，Codex 自评通过。针对两种协议明确识别的字段边界，冲突身份、增量类型伪装成结束信息时不发布最终用量、不确认工具。D3 失败回归转绿。工具业务输入可合法包含五个同名字段。原型只演示消费过程，独立 HTTP 测试核实协议。隔离工程严格 Clippy、200 项及 stop_reason 示例通过。

```text
任务 /root/ai22_d4_a · Codex 独立评审 A · AI22-D4
UTC 开始 2026-12-26T03:49:01Z，完成 2026-12-26T03:49:25Z
任务 /root/ai22_d4_b，Codex 独立评审。基准 d71f85f8d。
40f9c373e6ebe7cdad686a8ee502005f5a6e702a05a86939559e3c70741f789c  docs/baseline/ai/chat-messages.md
7747e564edabc2410e4463d854cd9bd06b3770dce1a0529d25b41ba4bd44d05c  docs/proposals/ai-chat-messages.md
0faf749228360a5ce7cb827e18bf87bb5fb96ecb977c9ad090d4eee33bcd599a  request.txt
851d14a0d90e079182794988293710ff27b796c94cefceac1754579886060e80  agent-a.md
a1f7b359caff19e55ae07b6eeca973a4ecb94439928c1cc454056c262de560d4  agent-b.md
7486010c01edf11554950001457b2f5f55e3793cd92507fb9139c5f01138cf2a  results.txt
584955630b7bdacc43ea5d91af8369134793d2cf6fee99c81374d5429c934c8b  patch.diff
4f05c6ca291f483f2cc26e784a316be5227b1c1df444114da3548a565196a5d0  isolated.sha256
524f36d72648eb655a4006f93ac01ad1735e1a663052f157c660ca0aea065263  prototype.rs
9a88237b536f07a08fdc839abf7b56ae29952a73cd8c17a32808b1e1aeb4893c  more.rs
7747e564edabc2410e4463d854cd9bd06b3770dce1a0529d25b41ba4bd44d05c  proposal.md
6b7b3c7d4ff44c482ae91f693895261ca45a2289867826c5725f28170d831efa  red.log
9a88237b536f07a08fdc839abf7b56ae29952a73cd8c17a32808b1e1aeb4893c  negative.rs
```

D4 三方五视角均明确通过。A 建议在 HTTP 层补两个协议半截参数后截断，B 建议补多个文字块交错时的顺序。均随正式实现验证。正式引入的协议和原型五文件逐一对照 isolated.sha256 后再追加回归。

## 实现 I1

基准 d71f85f8d。Codex 自评通过。D4 解码器和公开示例原样引入，业务参数仍由工具约束。正式 HTTP 验证截断和文字到达顺序，补 Responses 外层响应 ID、工具名或调用 ID 改变时，参数增量和确认两条路径均无新片段且只尝试一次。workspace 全目标检查、格式和严格 Clippy 通过，主工程及独立 AI 各 299 项和 23 个示例入口，工作区 377 项通过。补入逐协议单故障断言后，两边分别重跑受影响 20 项通过，源码树一致。live 空参数未连外部服务。SSE 事件名与帧大小另外登记在 AI24。

```text
任务 /root/ai22_i1_a
UTC 开始 2026-12-26T03:51:56Z
UTC 完成 2026-12-26T03:52:19Z
任务 /root/ai22_i1_b
UTC 开始 2026-12-26T03:52:00Z
UTC 完成 2026-12-26T03:52:24Z
524f36d72648eb655a4006f93ac01ad1735e1a663052f157c660ca0aea065263  src/ai/http/decode.rs
9f585459f7935404790edca76e1b17d972262930b90c090523a94ae079cf5d2a  src/ai/http/tests.rs
9d415a89fae86c19c6248ab33fe027e4c47a774b0009ab57adb308324b274466  src/ai/http/tests/chat_messages.rs
8bb753447eb8a62c5ae9d9cab90da87bf4c4b1db82429ae175abc531acda9ecd  tests/usage_queue.rs
6d714450d4e65c34811d7fdc2dbe5ae479ce40eceb78f0bbd337404856606f4a  examples/stop_reason.rs
40f9c373e6ebe7cdad686a8ee502005f5a6e702a05a86939559e3c70741f789c  docs/baseline/ai/chat-messages.md
7747e564edabc2410e4463d854cd9bd06b3770dce1a0529d25b41ba4bd44d05c  docs/proposals/ai-chat-messages.md
9f5d7335ce1067db5b79d938478fe72fda3c906078b2f0e6cb5d598b1aa4c510  docs/design/ai/22-chat-messages.md
9852105106746352642551fa5f2786ee06531788af4c1bd46f95fa7688e33530  docs/design/ai/README.md
6a2043db3bd497fc179731080b4fb59804c0fee186db845940bc01fdc81dceb2  scripts/check-ai.sh
a9534d3eb7a66fb64df7b2007a731df2da645bb3732444b6dd5370f73474eddb  request.txt
ddbe485439c82bc5156b9166c07f1a337bfb89b895b846e5dc1a234603aa0043  agent-a.md
19e5aeec514d89dbe05d96e93051a573d20aa100ac095de1d04279740347194f  agent-b.md
05a70de5bf6cf3daaadf79430ac989b7a1d51894e479da599dd1d17e92202bd9  results.txt
e5a18a2d6074b24eb475fd9413f3794dd71a7352f0ffa5b99d6ea6f3aea797c0  patch.diff
2e4b6ee94bc78d1f55d4e4fccfb59c70dce678b99fcfa8c8f8a9df0ac5ad2950  module.log
5fa968dc82a3cda7951ae471def1557aa2ccb12ab1a92f0cb20a2a6383a0b481  ai-only.sh
3763fe580a2ae77a919cb662f44d7ec3af343363d68bedd72dcd39a47aae579b  ai-only.log
e7145fb5bb57a2253fc0efc57c548637d551f83588ad8fab7ca8815848fe88f2  integration.log
0eb2f879d020ebde7ade3c19545bd570fcf0ba6c9605d989165d60a1496af8d2  extra-check.log
```

I1 三方五视角明确通过，范围为两种协议的 JSON 解码、公开事件和共用用量校验。A、B 分别核对候选、末帧、缓存、满队列与失败无重发。接受 A 的末尾用量改 ID、B 的 end_turn 夹带非空 stop_sequence 补测建议，安排在 AI24 的帧联调。协议字段扩展时同步检查 fields 清单。两方建议明确结构化截断，随该次联调在指南交叉引用 AI19。以上不改变已验证接口。AI24 的独立错误事件等问题仍阻断整个包交付。
