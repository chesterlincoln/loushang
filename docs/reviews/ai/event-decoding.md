# AI31 · 协议事件边界与复杂度

[现状](../../baseline/ai/event-decoding.md) · [E1–3](../../proposals/ai-event-decoding.md)

仅独立 SDK 原型。**设计评审未完成。** AI31-D1 的 request.txt 为逐件摘要及完整标称范围，self.md 为作者静态与实跑判断，mcp/index.md 分开索引原件、尝试及各回执。原型不与 AI30 新候选混用。

## D1 取舍与观察

- E1 的第 1–8、14–23 项。采用上游一次终态的要求。先在旧工程固定 62 项回环契约和一个公开用例，原型同名 62 项通过，示例末六行一致。使用者仍取最终调用列表。没有新增公开类型或 UI。
- E2 的第 7–13、19 项。原来两次按名字选择字段形状和操作，改为在协议内部做一次解释，再更新同一 Decoder。保留对业务字段、未知类型、关闭索引和不一致终帧的检查。分离消息块状态，保留有界索引和不同协议的约束。不引入动态注册、公共事件类型或新队列。
- E3 的第 21、23–27 项。对复制的三个源文件使用与 QUALITY-01 相同的 Crapper 及 Dryer，Rust 解析 3 份，46 个函数，44 个进入重复分析，0.8 无候选。event 68 降至 14，response_event 45 降至 18。message_event 为 25，Responses 的 change 为 20。原有 chat 38、usage 33 未改。仍有单函数圈复杂度超过 10，未达到 CRAP 低于 10 的目标，覆盖率留到包汇合。禁止把拆分记作质量通过。
- 先使用 Mutator 的 240 个候选中的 6 处，零起算 73、87、224、232 检出，95 和 239 的首选负例仍通过。分别补关块后新索引与旧索引、内外条目号相符与不符的成对对照。相同两处变异各触发测试失败，恢复原文后新旧实现各两项均通过。只核实这六处。格式及独立工程目标 Clippy 通过。

## D1 与 D2 退回

D1 首次外评中断。后续 DeepSeek 限定通过，Kimi 和两名独立 Codex 各自指出 E1 保活或进度能夹带输出。采纳。真实回环放入 Messages 的 output、Responses 的 delta 和内层 response.delta，三组均见到候选和成功工具回执。D2 改为逐帧区分外层与配置，不递归禁止业务参数的同名字段。三组均在首次可见事件前拒绝。67 项定向检查通过。另增 reasoning 标量负例后仅重复三组。D2 定向四处变异均检出。

D2 两名独评再指出标注没有核对正文身份，以及旧版 62 加 2 项缺实际对照日志。两项均采纳。实测标注在工具条目上冒用身份或对已有文字用另一个 ID，随后终态仍成功。不能仅凭最初授权或合法外层键名接受这类流。

## D3 限定原型

作者与两名新独立评审员核实 28 项均限定通过。E1b 要求标注只引用已存在的正文键。不得创建条目、分配正文 ID 或冒用工具号。response_id 仍由整次响应统一绑定。保留配置扩展、快照和简版正文，新增对明显错层的拒绝。清单 1–13、20 对应协议边界，14–19、21–28 对应实证与取舍。对照表重建出原始 62 项与后补两项，69 项中另有三组元数据、两组标注。逐项对照合法前导帧与不加前导帧的完整公开事件及回复。两组 D2 错误成功在 D3 失败，旧对照、示例输出与严格 Clippy 通过。

对 D3 三文件重新测量。48 个函数，46 个进入 Dryer，0.8 无候选。新标注方法圈复杂度 10，进度 11，现有高复杂度函数和实际覆盖率仍待处理。四个标注变异逐一命中测试。没有把这些数据当成 CRAP 达标或整个 SDK 验收。当时两份外评待补。D3 现已完成限定设计评审。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
c819d1f7f794daea8cb064367a0c500917d0922173032a41da2516f72cccd3af AI31-D1/request.txt
0aa663907a654f37667712fe6e0fd8736c3443ef00fed7eba7041728e2ddf68c AI31-D1/self.md
2a090562c9cb9ee6b54314fef7563e4218645169c72ce533bc80f14f6d240623 AI31-D1/mcp/request-01-deepseek.md
   2026-12-26 13:45:28 UTC -> 2026-12-26 13:45:56 UTC error 3d16e5d3978ff03092f99192730d1f79d10a478ca82d4045136b65055b44218d
6db60b4e9d5f8bad73c49592474f041fbf694c6efc65ce5095e2c7e2d57dd9b1 AI31-D1/mcp/request-01-kimi.md
   2026-12-26 13:45:28 UTC -> 2026-12-26 13:45:43 UTC error 3d16e5d3978ff03092f99192730d1f79d10a478ca82d4045136b65055b44218d
4ea88baaad0b50d75851dafa89390e3a132c568287b3953e4a76a61b6d9780cd AI31-D1/mcp/request-02-deepseek.md
   2026-12-26 13:50:25 UTC -> 2026-12-26 13:51:58 UTC returned 3d16e5d3978ff03092f99192730d1f79d10a478ca82d4045136b65055b44218d
7dceb2cf0806c088fbf8d6e0cc230791bf8e12c8e38608895fafc1137ba2595c AI31-D1/mcp/request-02-kimi.md
   2026-12-26 13:50:25 UTC -> 2026-12-26 13:53:10 UTC returned 3d16e5d3978ff03092f99192730d1f79d10a478ca82d4045136b65055b44218d
6c062d1930c01268d8617c62a26232f25208eadc400dacd199a1cd7ebd0eacc3 AI31-D1/mcp/scope-01-deepseek.md
   2026-12-26 13:46:54 UTC -> 2026-12-26 13:47:21 UTC error d6794141860bce9627cda3c16e7a12798b7fe5d32e405fe09176ba3a4f1bbbc3
4976598e90a60b33aae70f50dc5625962ac195b750bf6a0f413620dec1f8c603 AI31-D1/mcp/scope-01-kimi.md
   2026-12-26 13:46:54 UTC -> 2026-12-26 13:47:08 UTC error d6794141860bce9627cda3c16e7a12798b7fe5d32e405fe09176ba3a4f1bbbc3
a99b0f5488882e0ece475df615d4dcd01b41b28840dce35a8691b40fce23da1b AI31-D2/request.txt
efa1dc4e7c41cc7e10ae1bd21f86488049b6e14226659ab53165f77310a5675e AI31-D2/self.md
80b6f5369569a95561c90bbd5b4a55f7c1199fa61aaf4858e9986c2219b8bb1c AI31-D3/request.txt
c5f917d71d0cef17124a9742457a078124bf34aab10412af93d6929df0c20fa0 AI31-D3/self.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
7d340ee12b57eaa6d14b00ca4a20bd547e4adfa52a3a2e109af4a5555eeb8b8d  AI31-D1/design-a.md
2f24cf65907fcfaf546a66d167cdfc68c8e4961f9c189ef3fc74a80e44bc2a90  AI31-D1/design-b.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
9c1b8bec6d79ece6654fb2064d336228b3bb81e3bdd10741215ef182d78d5f84  AI31-D2/design-a.md
28fcde63b38c0decee249d2bdf635613dddf883be135b10ca640df4172c9a1aa  AI31-D2/design-b.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
4a0784e91391fb99d656cb83cc8d5d152ebc7b7f39f837472504d7a3fd80903a  AI31-D3/design-a.md
ad5d3437d47cf09b5051f75018f218c9421b5a879d93e7d7a6fc063eb892f38a  AI31-D3/design-b.md
```

## AI31-D3 设计补审

2026-12-27 UTC。作者及原两名独立 Codex 回执与原卷摘要已核对。基线和提案与送审字节一致。DeepSeek、Kimi 各自通过 MCP full-01 复核 1–28，E1、E1a、E1b、E2、E3 全行和跨件关系，均明确通过本机隔离设计。完整请求含指令 SHA-256 为 `f96da2632204da252046d0a1f339e66771510f9b5415f0fa086bda17aa5e7b3e`。各时刻见回执。五份结论仅覆盖本节点设计。

两方均确认控制帧不能生成输出，标注只可引用已有正文，不得通过新的条目 ID 取得归属。接受两方补测建议。正式实现需区分显式 null 与缺省内容索引，核对正文已关闭后的引用、推理拒绝和简版绑定迁移。SDK 维护者须在 Responses 使用文档说明非空扩展字段收紧、迁移到 metadata 或独立适配器的条件。Chat 复杂度、整包兼容性与线上回归另验。

```text
fc60f2dec5a2bca046f56455df62be8f7ddc9f1c255919f2e544549e55db4d8a  AI31-D3/mcp/full-01-deepseek.md
7714977ac8156a02dfff01bd8bb473aafc83191a5e102b7aee07e454dc468d69  AI31-D3/mcp/full-01-kimi.md
```

## AI31-I1 · 合版实施

E1–3 及 E1a/b 的公共入口、名称与错误时序在本机合成范围取得五份明确通过。共用的 Responses 回归存在未登记工具导致的假阳性，联合候选不合入。按[联合证据、各方结论及 R5 复验](response-events.md)复审同版交付及跨项影响。未验线上兼容。

## AI31-I2 · 本机协议范围通过

E1–3 含 E1a/b，异常事件在发布前停止，协议标签和通用错误分开判断。作者、两名独立 Codex 评审与两位外部模型均复核通过。见[联合材料、逐项结论与工程复验](response-events.md)。继续保留既有复杂度、真实网关与生产接入限制。
