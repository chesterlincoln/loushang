# AG11 · 模型 SDK 入口的最后一次宿主复核

[上游与缺口](../../baseline/agent/sample-admission.md) · [S1–S5](../../proposals/agent-sample-admission.md) · [受管装配](../apphost/guarded-turn.md)

AG11-D1 限定通过。作者先自评，独立 Codex sample_a119、sample_b119 和 DeepSeek、Kimi 经同版材料分别明确通过。首件 Shelf417，尾标 Ledger289。01–40 全件定位见卷首与 ranges.txt，01–02 是本轮交付，隔离原型没有正式使用许可。

- S1–3。确认准备与扫描之后仍可能失权。将宿主决定放在建立单次信号之后、计数和交付之前。原型撤权时进入模拟 SDK 的次数从一次降为零。准备失败、既有取消、复核报错和成功后取消分别处理，未决收尾另核。
- S4。采纳锁故障与包装转发建议。受管服务锁故障是 Unavailable，桥无法核权为 Failure::Policy。宿主不可用默认成功证明授权。按 A1 回查 d0f6b3b74 的 src/harness/governance.rs L42–50 及接入评审，确认底本缺复核，新的 Interaction 及实际转发在 AP07 联调，未验前禁止开放受管入口。
- S5。九项契约、开关与租约两种示例、无效参数及越层误引均按预期。六个变异和七次定点删除被检出。Dryer 0.8 未报重复，最高 CRAP 由 12 降至 8，仅指原型。
- AG11-L1。由 Agent 维护者实施时复核三入口、两个观察起点、快照不变性、双信号、预检、重试与清理。AG11-L2。Harness 与 AppHost 在汇合前验证两种启动、原写权、换主、失效锁存、录制绑定后零尝试、交付阻断、关停恢复及错误分类。无跨进程、真实服务或 UI 结论。

```text
86458ff0fac20b2784a39d70fc7f9f788b0d53668dbda2ba5f8166104f288c85  AG11-D1/request.txt
b40309f660b13f981bc341d1f01f054a1061ec2e11caa0e7fc9f0f902bd44533  AG11-D1/self.md
8bed5546e2f960cede07d576cec850e176f6a649b3670b62968d6e4d71a292e0  AG11-D1/design-a.md
57f446322a47363085ba056b85c94b0abf3685df4003d3bc16b20a7470841fd2  AG11-D1/design-b.md
72686abeea46d54a07b641bd0eab2850937251bfe7fcda7d5efd2bb2f99b88cf  AG11-D1/mcp/full-01-deepseek.md
5ad1324aea91b41f0ec1afdceecd168be7a174866fa5b94e070ba68292848a40  AG11-D1/mcp/full-01-kimi.md
```

## I1 实施未通过

2026-12-27 UTC。作者 agent_sample_gate、B ag11_b123、DeepSeek、Kimi 均限定通过独立 SDK。A ag11_a123 提出阻断 A1。卷首及 AG11-I1/ranges.txt 给出 01–95 全件区间与摘要，13–22 为实施候选。两份 MCP 回执均为 full-01。此次评审未批准受管服务。

- **采纳 A1。** 14 号原件 L214–218 在计轮后进入 L327–336 的选择器。锁定的 Tokio 1.55.0 在轮询分支前先检查协作预算。耗尽预算时可以先返回 Pending，越过了 S2 要求的连续交付边界。B 与两份外评对普通时序的分析不能排除这个调度分支。
- **现场复现。** 在受预算管理的任务中，首次轮询只记录绑定和准入，进度却已是 Sampling，适配器尚未准备。预检用例中无效尝试上限没有立即报 InvalidInput，恢复前取消改变了可见错误。对照组在复核中取消仍为零轮。AG11-I2/red/results.log 摘要为 `13ddd01ab1787f4398f5473dfb922ddcd288b76edefc1a3ea8dfa90f5438d2fc`。未见真实外发证据。
- **复审范围。** I1 普通与隔离门禁各 109 项测试、12 次示例运行，27 处变异有检出记录。已测路径未覆盖预算耗尽。保留 D1 契约，重开实施，复验完整与流式入口、预检、双信号、在途清理及同一任务的首次轮询。AG11-L2 还须用新实现检查受管装配、原写权和重开。不能将 I1 当作已通过前置。

```text
20763512605adda7d03cdbc9b26dbdfe72e37ec5a9d954da7400ec8b93a7a4c6  AG11-I1/request.txt
4c584d0c6eee5f86de98099fc923f79708919e77ae05f7e3230f3d5755c2adf6  AG11-I1/self.md
791828488f6c83422b41076eeb3c722de9023f71630b027ba79482b880f4b6b9  AG11-I1/implementation-a.md
9b7e5e0412c7614aa1843c6f0b3582a9a22cb2933e99bef38e3224ccefcafafc  AG11-I1/implementation-b.md
835a03d03cfef7fcc2db6e2bfdbcdb7d29ec2ec8a6a1c86bc47031097071bab5  AG11-I1/mcp/full-01-deepseek.md
8662fb3c531e23de3f9f8d87fcb188f4ddf2eb6a0f3efb50ab73503849290d16  AG11-I1/mcp/full-01-kimi.md
```
