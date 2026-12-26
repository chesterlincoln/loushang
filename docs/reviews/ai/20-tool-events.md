# AI20 · 在流中识别工具提案

[上游依据与缺口](../../baseline/ai/tool-events.md) · [设计和验收](../../proposals/ai-tool-events.md) · P01.2c

## 设计 D1

基准 dd8de1490，隔离原型先从相同 AI19 工作树构建，再核对提交后差异。Codex 自评通过。用户能在确认前辨认候选，终态与操作权限保持独立。非穷尽事件可扩展，运行时早于发布检查工具集合和名称，保留按 ID 匹配和按索引排序，128 个工具与已有字节限制继续适用。两处原失败转绿，隔离工程严格 Clippy、145 项测试和工具事件示例通过。示例只使用公开接口，根据索引展示片段进度，按 ID 识别已完整提案。双模态交错的正常顺序已覆盖。第二轮再核对主动取消、命名工具成功和入口联测。

```text
# AI20-D1 · /root/ai20_d1_a · Codex 独立评审 A
开始 2026-12-26 03:22:47 UTC
完成 2026-12-26 03:23:02 UTC
# AI20-D1 独立评审 B · /root/ai20_d1_b
UTC 开始 2026-12-26T03:22:52Z，完成 2026-12-26T03:23:08Z
4181a31d902c2f2511a0aafe412b650cd29f89858540e8479cf78fbb8fcd7e79  docs/baseline/ai/tool-events.md
ede2b6bf890683e6f1761ee89ecf15f6376b4f79269f45030234fae89334b047  docs/proposals/ai-tool-events.md
911c5a796f231418ae8b7c49cd8868580fdefc0589a05b070d937a27fdd1dcba  request.txt
98aa6acaf590bfaa6b6ba7ca26100b80561a4e49a8f70fa6d2d4bd6f5eea8f8b  agent-a.md
cee4234c2d5e40459d8a6e4e5b2340f58f991eff8236a25aea012317d8e157c7  agent-b.md
915832ec8057f72f40b9ba2b33020543089dca5722968c1b58f280de60cffa80  results.txt
00099f4196cc4dc1c4e58bd677d973e7580598d12a5476cb62bd2ee848d9996c  patch.diff
38b79324f5f16d2b8d07af87b56a3c68273c49618af7edf7a5d36cac54019357  isolated.sha256
57dd386d48926786fc738df58baac4104f05df2387288c3bc56fb8b83a2a8a3f  ../AI20/before.rs
ab2f406beee1013d23d62ee0dbdf300898d18ad7c412ae60290efb9ffb5a7bda  ../AI20/red.log
b131cae2966e82c2b54cc56f9d20e5cadb02feb3a6c81e55183f18e01c94c448  ../AI20/lock.log
```

两份同版回执均明确通过设计，Codex 复核通过。采纳上限优先、受权显示 ID 的说明及推理交错、仅接收身份即取消、适配器忽略已有错误等建议，进入正式实现。

## 实现 I1

基准 dd8de1490。Codex 自评通过。按设计先核对身份再发布，取消及错误不会生成成功通知。已补具名选择、身份后取消、推理交错、忽略发送错误和上限优先断言，并提醒调用方控制事件的可见范围。公开示例使用虚构 ID，展示候选与等待审批的区别。格式、严格 Clippy、AI 库、Agent 与相关调用目标合计 156 项测试通过，tool_events 示例实际运行通过。无外部服务。

```text
# AI20-I1 独立评审 A · /root/ai20_i1_a
开始 2026-12-26 03:24:12 UTC，完成 2026-12-26 03:24:34 UTC。
# AI20-I1 独立评审 B（/root/ai20_i1_b）
开始 2026-12-26 03:24:13 UTC
完成 2026-12-26 03:24:29 UTC
6f63424269a998f5a004398fec010a11dc38057119177ee493beffcd2f87f985  src/ai/invoke/mod.rs
71c9332e138478ba597588a7add8995e8db9ca4a6616b79b73ee556bb1036745  src/ai/invoke/assemble.rs
9238b18d7de568da0beef5ff9031552df3f10760c5c050071a23211782428977  src/ai/invoke/runtime.rs
a2e0f74c4c89a5bd3c9064d65999d724b63af36be930fedd29f92f2a1ce83548  tests/tool_events.rs
701273a2716f99319ab757a0cec807aea24636e154ae5e562f1ea25180597935  examples/tool_events.rs
4181a31d902c2f2511a0aafe412b650cd29f89858540e8479cf78fbb8fcd7e79  docs/baseline/ai/tool-events.md
ede2b6bf890683e6f1761ee89ecf15f6376b4f79269f45030234fae89334b047  docs/proposals/ai-tool-events.md
57b8c4bf5e825fcd2bc7c7417c8e1e2473f6a0260fb3dfad9bf6c45632b5d535  docs/design/ai/20-tool-events.md
305077e68134cf42b36f0794f11ec0ac407fa15d0f5ac360261b3b405ddea43e  docs/design/ai/README.md
4098dca81c26361e4c9ce22ddcc201a8529efd7742d3b12f3a69a941055e7969  scripts/check-ai.sh
14e060a99059a0378bbf8ce88173063669eddc60aedaa7cc26e849e58b29abbe  request.txt
4f0e71ec1232345a56ddbe85f3bf530cbafc4202d45f9674d9de822eb824d5f0  agent-a.md
9a5217579155f98aab0a4681584b721125aaa60be459799b74f31a1cc1d9de88  agent-b.md
49b06dea649480a4c7e8d09de43c9e8cec3150d0f8337e874e1c14e5cb58718b  results.txt
68b9f81b484561a0cac746a7f4e29d91a22bd25541427f6a50eb7be58648ed1b  patch.diff
49b06dea649480a4c7e8d09de43c9e8cec3150d0f8337e874e1c14e5cb58718b  module.log
```

A、B 最终回执均附同版摘要与尾词，五视角明确通过，Codex 复核通过。A 提出应让 ID 与索引的排序相反。B 提出仅收到身份后发生 Unavailable 也不能重试。两项采纳，分别在 AI21 的并行工具协议和故障联测中验证。当前工程优先按 BTreeMap 的索引排序，Assembly.count 在身份接纳时加一，已有分块时不再尝试。
