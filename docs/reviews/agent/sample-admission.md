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
