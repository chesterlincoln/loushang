# AI35 · 不完整响应后的下一次提案

[现状](../../baseline/ai/response-matrix.md) · [独立消费设计](../../proposals/response-matrix.md) · [台账](../README.md)

设计 D2 五方限定通过。作者 response_matrix 自评通过，D1 独立 Codex A55 通过、B55 否决。D2 重新自评并由 A58、B58 独立通过 R1–R5a。D1 未送外评。D2 在用户授权后取得 DeepSeek 和 Kimi 同版限定通过。

1. **采纳 B55 的漏检反例。** 截断和恢复都使用相同 ID 且给出同样实参，旧值即使串到新调用也能通过。保留相同 ID，改变两个文件名，逐项检查预览、最终回复和待审批副本。定长 Chat 线路分别替换一项，D1 漏掉全部十次，D2 在对应断言检出 2、4、4 次。只证明测试有辨识力。未发现 SDK 确有此污染。
2. **传输与授权分开。** 本机 HTTPS 两种配置分别验证 Chat、Responses、Messages。D1 每种配置 30 次契约请求、18 次示例请求。D2 只复验恢复相关 18 和 12 次。协议终帧与 HTTP 实体缺失产生不同的处置。任一项错型、耗尽、未确认时均不能把部分提案当可执行结果。调用者只能提出整批待审。
3. **保留限制。** 核准本机受信串行样本的结论。与 A58、B58 一致，连接间时限不足以限制恶意慢写。扩大来源前由试验维护者补总期限与资源回收。修改协议、并发、真实认证、撤权和实际任务时重验 P01.2 与 P01.3。未计 UI、线上模型或全 SDK 质量通过。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
6991ead5359d892641a44f00e7388dd81f23df6e83a1a5bb10f7fdfb7b8256da AI35-D1/request.txt
e62413ccbe474336a61a6804a798ca460d75370ae6d3a94c68fd16a52f238699 AI35-D1/manifest.txt
21811e43c7b6828b59e4691a86449f650f66a9957dd60fdb0abf96a9a3b079f2 AI35-D1/self.md
b412e0f8a8c96479adf1afd423743cba43a6efb76d1083b4642a1edaf3685c5b AI35-D1/design-a.md
a6f66ba874371c4765dbe724fc26e0db4e051f7ad7291e684f3bc7c248301b61 AI35-D1/design-b.md
aa8786d2752ed5b3dd0b720b1b865b7515012b0b9551eed1dae814571a375806 AI35-D2/request.txt
c0bff8b5785f0986ef09958219a704477cc02855003660b425c00ca076089bfd AI35-D2/manifest.txt
ebdd7ae28f0d2ee7457ca8430346188a1dee63fe405bab9d7a6c73f473542161 AI35-D2/self.md
c5730ea76e1944bd80623aaa7c00a38231610b94a2b770fa6c969a467eb5b802 AI35-D2/design-a.md
6a19620daf28f9c7be5dc59551f622f475bf5b33fb2e2d81b747d52fd10a7c86 AI35-D2/design-b.md
```

## D2 指定模型补审

2026-12-27 UTC。full-01 同时调用两方。DeepSeek 明确通过 001–071 的串行受控样本，指出实体完整但缺终帧与帧错型可能同为 Protocol。保留同样的整批丢弃处置。后续交互说明若需细分原因，客户端须使用有依据的脱敏诊断，不能从错误类别推断。尚未验证多项同时残留、跨协议错配或真实厂商。

Kimi 的 full-01 返回连接失败，full-02、03、04 均超时。前四次调用端耗时分别为 297、14、14、15 秒。各次输入含前缀的 SHA-256 同为 `564deaa1161ab30a0840b3c393a06cbea47a1761370b67c323d2bafad44859de`。原始调用时间、参数标识和脱敏回执保存在 AI35-D2/mcp，未据错误推断故障位置。这四次均不计入通过。

```text
b6e86276b1bb549bc63c22608b7400af1c7850e38608309240cf875a3f49d921  AI35-D2/mcp/full-01-deepseek.md
f0e57b5d0c5f54f1c3ad928ec59ba65ea7f4d5b9601b7c4278bf67b78fdb6244  AI35-D2/mcp/full-01-kimi.md
9b6d1ba6827b5c4ea0eed6815db3cb2ae041a797a6e1ea1f4deeb4cfd876eb9c  AI35-D2/mcp/full-02-kimi.md
c3c2779652270995a037eb1c492001404e0374f6c57b97e90d6a67189d4a90a6  AI35-D2/mcp/full-03-kimi.md
953b86d9b2e5e6b99f08255aaf50b18dff4c040997d5a29899aa40254c30b1f8  AI35-D2/mcp/full-04-kimi.md
```

第五次 full-05 按原配置新启 Kimi MCP，204 秒后收到明确通过。核对完整输入摘要与前四次相同，候选 001–002 与仓内一致。对应回执 `AI35-D2/mcp/full-05-kimi.md` 的 SHA-256 为 `5549ea6a2683c3e1fab27e55dee5efe6fb1abd83ef4d0f45d44465af073608db`。Kimi 确认 001–071 及 R1–5a。采纳明确先用本机驱动启动的建议，正式消费由 SDK 维护者补随包命令和真实下游复验。六处能力布尔变异仅有候选，不能计为检出。取消、撤权、总时限、真实服务和工具执行保留独立验收，D2 仅通过受控串行黑盒方案。
