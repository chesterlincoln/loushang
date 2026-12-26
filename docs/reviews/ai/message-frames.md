# AI36 · Messages 同一调用内的交错提案

[现状](../../baseline/ai/message-frames.md) · [设计](../../proposals/message-frames.md) · [逐包台账](../README.md)

设计未通过。作者撤回 D1 的通过判断。独立 Codex A63、B63 均否决 D1。D2 由作者与两名新评审 A66、B66 分别通过 M1–5。两版均因外发审批限制未送 DeepSeek、Kimi。未改正式代码。此项只保留原行为，[AI31](event-decoding.md) 的元数据收紧仍须独立汇合。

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
