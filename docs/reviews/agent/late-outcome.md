# AG10 · 撤回后核实设备回执

[基准](../../baseline/agent/late-outcome.md) · [契约](../../proposals/late-outcome.md)

## 设计评审

D1 未通过。作者与两份外评在预设条件下通过，独立 design_a104、design_b104 的反例成立。D2 五份限定通过，design_a107、design_b107 另行独立委派。按 R2 下卷名查 request.txt 的逐件摘要与全行区间，覆盖 L1–4、替身、消费端、脚本与验证。D2 的 01–60 逐项见 design-b.md。两轮核对同一宿主的发送、撤回、写回与迟到归属。无正式 UI 或实机结论。

- D1 在准备失败时仍等设备，配置错误可挂起。D2 的 before/repro.log 记录超时。改为并行观察原驱动与撤回，在未启动时允许直接结束。撤回已送出仍等待原驱动。ready.log 中两种配置各九试通过，三种有效配置与四种拒绝的输出及退出均已核对。
- D1 对再次调用的 Policy 承诺忽略预算、预取消与收尾失败。D2 按 L3 的状态矩阵验证已核清、失联、已排队三种情况。原报告不能被迟到结果改写，失联不能自动重试。采纳子令牌、设备提前退出、驱动丢弃和双超时的补验建议。逐项处置见 AG10-D2/disposition.md。
- L5 采纳异常分支和计时建议。D2 仅实跑五处变异，覆盖率不证明全部拒绝路径。总耗时不能证明各段期限。实施作者应在正式例子中区分配置及其他错误，显式保有模拟设备发送端，核对写回断线、重入、超时及退出。当前仅有管道文案证据，客户端接入时另验终端。
- L6 单进程只读替身可长期占槽，不具备回收或恢复证明。P03、Hosting 和应用宿主在真实接入前须复核权限与代次、留存上限、冲突、未决写入对账及停机释放。未放行多命令、产品插件或持久恢复。

R2 原件 SHA-256 如下。

```text
8a3691ee85e041cf609d7722210cfa8eb89ae5802c0295629bbbd961afae7f97  AG10-D1/request.txt
8bf3b5488802219ca6ab6c2c2f2cbdb00fa0918555b1284d10dd958df7be7301  AG10-D1/self.md
8d9edde8149db7db162c812db66044fd6ece998f7e7c6d223f2e4bf099e02c28  AG10-D1/design-a.md
b58f16f0ba7023f1df7b645b63a4f582346916622ea8003dce95ca34cf9e30bb  AG10-D1/design-b.md
bf8b5e2c2bf76d2c52efa7acc924ea54fa42866fb82336c00cd4fb186486fee4  AG10-D1/mcp/full-01-deepseek.md
28fa0e95f782c89def2d06fc0de49e4f1dd611e4a4c9e0ff7c7f72f3b2173bc9  AG10-D1/mcp/full-01-kimi.md
eb1138cd3e92cbaa822a8c5ba52d40bb33198a39ea115a2d14eafc0df12c6bec  AG10-D2/request.txt
ff697d34ceb54d820c02c9900e9efa17a1470c4ea81fa5b2a07261c148635270  AG10-D2/self.md
8d2823f5921e8bd55bc8c861592351ceea23da9ac54aba491f14d5cadf2917fa  AG10-D2/design-a.md
d2a5e2ab5353a1df3195841a0721333d601aa5a960341327076119e91e0bc33b  AG10-D2/design-b.md
c24e9cea14e242b43ec33328bae9aae70f1ac6c90cc027aedeb30aff03ad3ed6  AG10-D2/mcp/full-01-deepseek.md
a3562c1a37c9d48ae63e7e2552dac9fe224e06dcf7ba3040127384f23746f815  AG10-D2/mcp/full-01-kimi.md
```
