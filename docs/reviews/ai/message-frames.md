# AI36 · Messages 同一调用内的交错提案

[现状](../../baseline/ai/message-frames.md) · [设计](../../proposals/message-frames.md) · [逐包台账](../README.md)

D2 设计五方限定通过。作者撤回 D1 的通过判断。独立 Codex A63、B63 均否决 D1。D2 由作者与两名新评审 A66、B66 分别通过 M1–5。D1 缺外评。用户明确授权后 D2 补齐两份外评。未改正式代码。此项只保留原行为，[AI31](event-decoding.md) 的元数据收紧仍须独立汇合。

1. 旧入口 CC 68。私有分派独立处理公共帧和 Messages，现有 Decoder 核对块、结束与协议用量，Assembly 累计用量、正文和最终提案。D1 原版与原型两种本机 HTTPS 传输各 33 场景，同一序列完全一致，各运行三条示例请求。第 1、14 个变异会让事件名冲突和重复块均误报完成，已由明确断言发现。误引 Agent 报 E0432。
2. 两名评审均指出，文本与推理混排和单独的工具提案无法证明同一调用内三块交错。采纳。D2 在两段参数之间放入正文与推理增量，逐条核实九个事件、两个计数、最终回复和待审批内容。两版本两线路各四项与四次示例请求。去掉工具打开期间的一次文本增量后仍为 ToolUse，但同一测试制品正确拒绝缺项。
3. 同时采纳终态和权属修订。相同的流内容，HTTP 完整结束缺协议终帧时得到 Protocol，实体传输损坏得到 OutcomeUnknown。两者均不得提交提案或据此自动重发。未实测超时。修订稿以 D2 第 95 项为准。
4. D1 四份与 D2 两份构建清单合计 290 处输入。D1 两个新文件 CC 与 CRAP 最高均为 9，事件入口 CC 为 6，Dryer 0.8 无候选。LLVM 汇总 135/136，唯一行号 125/126，另补未闭合收到结束帧的行为，不计入覆盖。未给 D2 测试或全部 SDK 套用此分值。正式示例移除多余 async-trait 开发依赖并复核锁。SDK 与宿主维护者在后续节点核实真实账户、慢写、取消、清理、交付与四端。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
8b2e39107d9052c6965f888cd78c495cf115b18608a68ac418b2aa7f4b1d87a1 AI36-D1/request.txt
5375c4b6268b21f41d3a3b77b0e36e35d2c7db6a1df06dea151776b933c94865 AI36-D1/self.md
40faf2b207386a782fe7e056043f74590bc79c27b098e421882cb636aa90cf32 AI36-D1/design-a.md
5c17a2303a7e10801eea83309014655d1185be1da78b9e5252814ec56b3d62d5 AI36-D1/design-b.md
047eb422c8e79d98eb5e75d4eac2f1584e0d958fbd5941098bcf7c06bf766127 AI36-D2/request.txt
3a0832b4a0b8728ec16536db1a9097a5d79ce10603ebd1d289490329b1a74ccd AI36-D2/self.md
6bf80dc9ed58d65acc116d3e843d4bc24a5111ee5a88a67a7b4d12888ef7b936 AI36-D2/design-a.md
c40295bb6b990dfd9e6347ea3160b4347760ae2dd6135707ea488199cf8aef10 AI36-D2/design-b.md
```

## D2 指定模型复审

2026-12-27 UTC。按原件 #1–109 全行与跨件关系复审。仓内基线与提案摘要分别匹配 #1、#95。两方 full-01、full-02 均超时。按同配置重新启动两条 MCP 连接后，full-03 收到 DeepSeek、Kimi 各自明确通过。三次包含前缀的完整输入 SHA-256 均为 `3b77dc7f00f0942000e6c97e5ab8c795f087adb06741b88bb17c0e78a954073d`。逐次时间和失败原文见 AI36-D2/mcp。

两方均认可同一调用内的九事件核对、不同实体完整性的失败分类、整批确认以及丢失一段文字的反例。结论仅限 M1–5 的本机 Messages 消费设计。接受两方对夹具依赖和质量范围的限制。实施时由 SDK 维护者将未闭合就收到 message_stop 加入常规回归，移除示例多余依赖并核对锁，在当前树重测实际改动，保留可独立运行的入口。包级汇合再验完整 SDK、取消与期限，真实线路和交付授权仍未验收。

```text
872a1233bc633796148df76083d9c7f7a99f151ae00517cee2f9703e612af06f  AI36-D2/mcp/full-01-deepseek.md
44f6816e5ec5671488788279c546a17c11a7fffda9d21ce2f505bb43b249348d  AI36-D2/mcp/full-01-kimi.md
b8eb9bc4e2e82145fbb3c65d4797dc211688eb572837121f702d8c6905f40f45  AI36-D2/mcp/full-02-deepseek.md
ee72aad6d96cdfb5f923450a59a0ada45ff16d74eca20c978a9e6a89e85beebc  AI36-D2/mcp/full-02-kimi.md
802eac8479cbd0251b445843fcf2200dfc7393ef9be9611a019575d015fa1b6a  AI36-D2/mcp/full-03-deepseek.md
d6e20265cceeb2cdc855afed129299cad1b25a55b8f25a4a47f9447dd9072e36  AI36-D2/mcp/full-03-kimi.md
```

## AI36-I1 · 合版实施

M1–5 的交错块、签名及整批结束在本机合成范围取得五份明确通过。共用的 Responses 回归存在未登记工具导致的假阳性，联合候选不合入。按[联合证据、各方结论及 R5 复验](response-events.md)复审同版交付及跨项影响。未验线上兼容。

## AI36-I2 · 本机协议范围通过

M1–5，交错预览按实际到达顺序，消息和块分别校验，终态统一确认。作者、两名独立 Codex 评审与两位外部模型均复核通过。见[联合材料、逐项结论与工程复验](response-events.md)。继续保留既有复杂度、真实网关与生产接入限制。
