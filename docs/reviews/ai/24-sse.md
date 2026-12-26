# AI24 · SSE 帧与错误信号

[基线](../../baseline/ai/sse.md) · [提案](../../proposals/ai-sse.md) · P01.2d

AI24/before.rs 与 red.log 记录 3 个可重复的误收，AI24-D1/negative.rs 保留当时分帧实现，intermediate.log 为 87 项局部复验。同步 AI23 之后复跑。AI22 末尾用量改 ID 和不相容的 stop_sequence 均有独立反例。

## 设计 D1

基准 fd41d0c91，Codex 自评通过。首行 BOM、错误及错误后的伪成功、重复标签、心跳、按帧计数和三个行尾边界验证通过。事件名在单次 JSON 解码后与类型比对，保留未标注事件的既有兼容路径。调用示例示范丢弃未确认的预览与读取已发布用量。隔离工程严格 Clippy、201 项及 interrupted_stream 示例通过。
送审前对照发现隔离工程的旧版 chat_messages 测试缺少后来增补的单故障断言，before.log 仅作初验。同步后重新通过 201 项、严格 Clippy 和示例。Codex 复核最终材料通过。第一份草稿未外送。

```text
Codex /root/ai24_d1_a
UTC 开始 2026-12-26T03:56:21Z，完成 2026-12-26T03:56:38Z
任务 /root/ai24_d1_b
开始 UTC 2026-12-26 03:56:25
完成 UTC 2026-12-26 03:56:44
dca6e6a15f95719777e6b9cf306f595e472c7e15e340fcb18e04610b509fe2e3  docs/baseline/ai/sse.md
f5e2bf4cda1a09ed6c0ca21a10cdc4719d7213b4db7fdf1a0bbfed84d390d7a1  docs/proposals/ai-sse.md
04055c9a4dbc5fcd77f240fbd1862acfec1a0228f55a3f503d9fcdd30c0c13e6  request.txt
2f6bd19130fca38ce333edebd29e967f4b06b0403232d412136517eb7f04dbb5  agent-a.md
c17f6bb1aabd2e2a2f40619f46c6897ad713328e85ba8a1a4700cd182d8a51d8  agent-b.md
a097dc9c8236e2fc0ddb5d56509f99e3e114d6f7015068ba48dd23ef8ed3b41a  results.txt
4c0b3edd9bd9e9e937812419c874c3506b9edb8f3f7d311086e42b9c0a85c891  patch.diff
f8999023ae3bdb479714ef1a54cd7163b2a8621f10aadfaacccd8026c6a0a9ab  isolated.sha256
ba17f102d7ef572006dbfb1e10b0a63a0df69331a5640d48d1c69b3fdc080dd8  prototype.rs
0628fe75be284307c885754365ae7a1aa430ccbe226ec51da11bd6b9fe5e020f  more.rs
f5e2bf4cda1a09ed6c0ca21a10cdc4719d7213b4db7fdf1a0bbfed84d390d7a1  proposal.md
93f217c0e06736e8aec6e1d1c8bc67beacc75e62b89b42e9e03cbebf7cc8a21a  before.log
477f4672ae65c4f9dae4ffa08190380ecf1d26b62834000a459feae42a28ddb9  intermediate.log
d8001c84be8f1f099b640fc205608d30893e3eba40d571e08506a47a5a93676d  negative.rs
```

D1 两方均未通过。接受 A、B 对 8 MiB 整块优先与分包无关矛盾的意见。D2 用测试 Adapter 控制完全相同的字节分割，先把原按块判定提取到 receive 复现。独立尾换行返回成功工具和输出 7，同块到达却返回 Limit。见 negative.rs、fixture.rs 和 red.log。修订为只解释预算内前缀，终态或协议错误先到先定。另验终态超过预算与预算内错误，均保持此前用量。

## 设计 D2

基准 fd41d0c91，Codex 自评通过。整帧上限按非空行累计，整次上限按预算内前缀判定。单块与最后字节独立两种切分均确认预算内终态及用量、拒绝越界终态、保留预算内 Protocol 分类。临界条件不改变使用入口。隔离工程严格 Clippy、202 项及 interrupted_stream 示例通过。

```text
任务 /root/ai24_d2_a，Codex 独立 agent，基准 fd41d0c91
UTC 开始 2026-12-26T03:57:55Z
UTC 完成 2026-12-26T03:58:13Z
任务 /root/ai24_d2_b，基准 fd41d0c91，UTC 开始 2026-12-26T03:58:00Z
UTC 完成 2026-12-26T03:58:21Z
dca6e6a15f95719777e6b9cf306f595e472c7e15e340fcb18e04610b509fe2e3  docs/baseline/ai/sse.md
c07792de9537549253e1c871025dd6a373b5cd170691e2fc75436938169efac5  docs/proposals/ai-sse.md
f8753e3d374b4715b990114b06c965c32901fe3aa9b0302319366c53dc5d2bd5  request.txt
815f5cce54067b40f208b0bf946c254fa49093009078044a651b33b24504707f  agent-a.md
7686db0467e196af09eb5cd87d725e090613819abe64198d75ec6a8ea1b19047  agent-b.md
6e263e304526c51ea541c77598626f8d91802430a2713db49c00d04a12bb76f7  results.txt
7f7f825ce9c153834b639a523f36d268086bfbafc8c79b58bdd58e0842e1f3c4  patch.diff
c871db183fb0493bc22adeaeec64864e5d42bdd4229b475dc7074634af42d3ec  isolated.sha256
62db019a8dce6800a9624ab3c956ab11964e448d307f0412b78fe75ac2a1b519  prototype.rs
f8da4f034bd429120ecd281cedb3d0d95e7532561cb60d72aab872a1c5b7d9d0  more.rs
c07792de9537549253e1c871025dd6a373b5cd170691e2fc75436938169efac5  proposal.md
f8da4f034bd429120ecd281cedb3d0d95e7532561cb60d72aab872a1c5b7d9d0  fixture.rs
2853f3403ccc4f6f3297b654b5fff8da3eca862db8be99df77b928ce945c0e68  red.log
1c73672f625e4f2debeed5f5d32360fda8f5f71c606b36305f6f24789636815c  negative.rs
```

D2 三方明确通过。接受 A 关于互换合法标签及拆开多故障用例的建议，接受 B 的同一 ID 成功对照及 BOM、CRLF 可控分包。正式引入前六文件逐个对照 D2。另补 AI23 建议的两项独立期望。

## 实现 I1

基准 fd41d0c91。Codex 自评通过。D2 分帧器和解码入口原样引入。主动切开 BOM、CRLF，互换已知终态标签，分离重复标签和中途 BOM，补同一 ID 成功对照，均通过。补 AI22 指南的结构化截断及 AI23 具名工具的 beta 原值、按独立目录声明选择 strictSchema 分支。格式、严格 Clippy、137 项针对性测试及示例通过。

```text
独立评审 A · /root/ai24_i1_a · AI24-I1 · fd41d0c91
UTC 开始 2026-12-26T03:59:22Z，完成 2026-12-26T03:59:46Z
任务 /root/ai24_i1_b
开始 2026-12-26 03:59:27 UTC
完成 2026-12-26 03:59:48 UTC
844aa904b8ede91e7b67e7f8f712e4271e903a6624004f54b5d3bcbbca43a4dc  src/ai/http.rs
45c1ec013eb6913b19e9c6b855c26a568e9c88eb85d6fd097a023f62b0d9afaa  src/ai/http/decode.rs
62db019a8dce6800a9624ab3c956ab11964e448d307f0412b78fe75ac2a1b519  src/ai/http/sse.rs
a9f306999d6a773c41eccffcd214cf8f15c27714aa5c36d7cd1e8a8195217615  src/ai/http/tests.rs
778e1cb90e328f5d78f06da6cdcd5ad12f314633d062a091d746bb70d4f9b41a  src/ai/http/tests/frames.rs
70f2bb9d0039e54562234fe8f64590b28d59ba0cfe43741a4232ce0303e93997  examples/interrupted_stream.rs
dca6e6a15f95719777e6b9cf306f595e472c7e15e340fcb18e04610b509fe2e3  docs/baseline/ai/sse.md
c07792de9537549253e1c871025dd6a373b5cd170691e2fc75436938169efac5  docs/proposals/ai-sse.md
6af9a5fcd954efdd9e89f339c9e062ca47be2ba37b360185b4cb585f657c48df  docs/design/ai/24-sse.md
d48c80609ea564d95b1ccfe5ef18b52bcc478dfa501c6398c74d97b6f9e9493d  docs/design/ai/README.md
76f5398b8953420d569953c87af8ed02d6fc21fa945edf503649bc124a7cd2db  docs/design/ai/22-chat-messages.md
e053c242c3ea32e76bfa26acac7ef17ca73f3eed470b6106364d43da6f1a62f2  scripts/check-ai.sh
17fda621120e596b7c3fda88065063a20dc041e1056e10fa06e61ef7dae1362b  src/ai/http/tests/outbound.rs
520500f991147c3a05a5308fa5e0b7d225ec3ea3e774fe5d31b5ae278ec975ae  request.txt
5568cb3a56b079430f52c0426e545818fa3ffa8e4af2b648844a15f43f3f7e13  agent-a.md
dd86f2c63fd07c6163339827ba0610b6efea74f8d806677bfd493499015d09f3  agent-b.md
59b57b3fe2ca38367c60b171da4c308a210d35ad0603afea718a4e2a6c76cec2  results.txt
820cf3ad1183756ec9dfdfc631e0022962aa7dfb3d831be93f00e1c30bb85459  patch.diff
59b57b3fe2ca38367c60b171da4c308a210d35ad0603afea718a4e2a6c76cec2  module.log
```

I1 三方明确通过。分包与帧上限问题已在原反例上复验，AI22、AI23 的跨节点建议已有回归。A 将关联集成项记为 46，按原日志 14+21+6+2+1+1 实为 45，加 HTTP 92 合计 137。两方均建议独立核对 Responses 的 text.format.type 和 strict，采纳，归入 AI25 同一 Responses 线路联调。端点在线服务和实际产品使用另验。
