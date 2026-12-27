# HA02 · 会话启动前的工具配对策略

[现状](../../baseline/harness/pairing-policy.md) · [准入方案](../../proposals/pairing-policy.md)

**D1 旧制复核沿用。** HP1–3 的受信宿主直接调用设计通过。实施由 Harness 补测未决状态下严格配对的同号同题重放、非默认选项传递和两条入口的写者检查。D1 最终六项没有同次完整日志，不沿用为实施验收。R1、R2 继续开放。

- 旧版重建选项时丢失配对选择，冲突配置仍产生六项记录和三次离线发送。没有证据表明该例执行了工具。采纳 HP1–3，在操作受理与重放之前拒绝非严格配对。合法调用保留当前重放语义，独立 AI 的显式修复仍限其自身历史，不得据此确认会话中未决的执行。
- A 核对五项准入及一项追加历史测试、示例和编译拒绝，B 对照三种记录方式、两次采样绑定、重开及合法与非法重放顺序。冲突配置没有新增记录或回调，确认无旧受理后可用原号纠正。两处变异在同一旧版断言失败。五份构建各有 74 件输入。改动函数的局部 CRAP 均低于 10。多工具批与所有未决重放组合并未穷举，不能根据完整历史成功发送推断具体配对值，传参还须看受审源码。
- 采纳双方与作者的 HA02-R1、R2。AppHost 必须先于启动与占用操作号拒绝错误选项，避免误报存储故障。Harness 在合并写者检查、采样与执行授权时复查顺序和同号语义。真实模型、四端、交互可用性仍待验证。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
5679869a0edd316200695c2ecc20524553727efb21af10c4f97fdf7b88cff94d HA02-D1/request.txt
1d7e3dbafa53888a15bd8b16f3da38fde61b182a5e0eae1e2c4f63efdc4ebdca HA02-D1/manifest.txt
ea976f6279703ebf50b9f1473647edbd4258a79b7cb0262d25832369d9bf616b HA02-D1/self.md
67df32382151c7c67cb1518a0d144bdc39fd6f9935e3cc1614474cbfda4fcf4e HA02-D1/design-a.md
73c9c553a9fe442095dea58bcdf1239fd58cde4bd340890ce35a5de4647e66d0 HA02-D1/design-b.md
```

## 原卷复核

2026-12-27 07:22 UTC，/root 复核 HA02-D1 的 P01–56，原作者及两名独立评审依次为 strict_pairing、design_a41、design_b41。变更前 DeepSeek、Kimi 各自的 full-01 均超时，full-02 同卷重试均明确限定通过。原始通道为各自 MCP。逐件重新计算卷内行数与摘要、拼接前缀与正文，核对失败和成功回执中的输入摘要，并从 R2/reviews.zip 回读。五份仅支持同一冻结原型和所列设计范围，无未处理设计阻断。当前实施代码与原型不同，须对照已合入的写者路径独立复验和评审。本次没有发出外部评审请求。

```text
282033feeb838f70e39619f45517aed3016a5e1e6abc2f7d4c98da164da70ca9  HA02-D1/mcp/full-01.prefix
282033feeb838f70e39619f45517aed3016a5e1e6abc2f7d4c98da164da70ca9  HA02-D1/mcp/full-02.prefix
152639b2d2a1840a00e33a2be4f82baec765abfee32bf94bf7be2e3636aff36e  HA02-D1/mcp/full-01-deepseek.md
cdeca6566bd70823d1b919a69dc6277beb6782adbd608fc60223ffb246badf80  HA02-D1/mcp/full-01-kimi.md
f604bd0ea32f09e0d53713fdc098ec7d9403b850f569e69bd0d1ead5b5d16e53  HA02-D1/mcp/full-02-deepseek.md
8323f6adbc2e18152e004390a2d116c7b98405534de3a1226717cba96cf4fd1e  HA02-D1/mcp/full-02-kimi.md
f08ab8f8b64c8ce3c2a472ca70fbb05d319eff8c7d58da86517910092be00d56  check-three.py
ef33a279dd07bdd1e81b98cc6cb8a499c45495af367d0392461ef953b0039190  three.log
```
