# AI29 · 工具结果回填的边界

[基线](../../baseline/ai/roundtrip.md) · [提案](../../proposals/ai-roundtrip.md)

## D1 · 严格预检的公开契约

2026-12-26，rust/main 的 c58db0f80，lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。R2/AI29-D1 归档正文在 Water18 后按区间列 26 块，到 River81。1–8 为需求、依据和调用者，9–20 为独立工程和校验、接收、组装路径，21–23 为公开测试与示例，24–26 为实测、上游依据及逐文件映射。原有上下文和定义沿用 c58db0f80。新测试在旧 SDK 出现 E0599 后用隔离代理复验，新增三例、严格 Clippy 和示例通过。编译夹具时误用 Box 的 From 转换已修正，保留诊断。

Codex 先自评，DeepSeek 和 Kimi 随后分别通读全部标注区间并明确通过。三方同意只读、严格、无适配器的入口，共用出站检查，保留两种预算。未声称真实执行、授权和重开。采纳两方的示例注册和 DeepSeek 的入口文档建议。采纳 Kimi 对历史不变及最终两个受影响测试目标的复验建议。完整 SDK、最大历史下压力及运行内存随模块汇合，不把原型结果外推到未运行的库测试。未附的旧版模块仍需单独覆盖。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
c322423ea41e6bf642da9afbabe84dc97f885babe6a6c184ecab8f3d2250f122 AI29-D1/request.txt
caf220831244b5af2ee969784b8a9bea2530cbbffa13bac6977a070941afa556 AI29-D1/self.md
a7aff425d500e536d5fd45a03c9acc234d5c069d1275b4cdcfbfcbd920f31682 AI29-D1/mcp/request-01-deepseek.md
   2026-12-26 12:57:08 UTC -> 2026-12-26 12:58:17 UTC returned cd06bb5e95aadcfabdd812463e184a2611c7461d9931b15f3685aedcd17f0e33
a449f080324fff170d90c2f19a70146e1d1b7c23771e07dd1776fe43ef4a5d1d AI29-D1/mcp/request-01-kimi.md
   2026-12-26 12:57:08 UTC -> 2026-12-26 13:00:16 UTC returned cd06bb5e95aadcfabdd812463e184a2611c7461d9931b15f3685aedcd17f0e33
```

## I1 · 正式 SDK

[公开用法](../../design/ai/29-roundtrip.md)。归档 AI29-I1 与 D1 相同基准，1–10 为依据、设计、HTTP、脚本与数据，11–22 为独立工程及源码，23–25 为测试与示例，26–29 为验证、依据、映射和复验命令。38 份文件对照主仓原件完全相同，独立清单、入口和锁与 D1 一致。没有把仅列摘要的背景当作已逐行评审。

- 行为。移除原型和旧导出，由公开方法承接严格预览。 HTTP 先比较绑定再预检，真实调用按实际配对模式重验，两种预算均未放宽。新增测试把构造完整结果和增加已有配对分别封装，保留单调用与双调用的断言，显式逐条比较预检前后的消息。
- 验证。主仓格式、脚本语法、指定目标严格 Clippy、13 项请求与 10 项回复测试、独立工程 3 项增量测试和两个环境的同一示例均通过。首轮拒收一共准备并发送一次，次轮预检拒绝不再准备或发送。仅核对模拟传输。结果原文及命令在第 26、29 项。
- 评审。Codex、DeepSeek、Kimi 各自复核 29 项，对本次实现明确通过。两位外部评审确认公开入口和修复途径职责分开，未引入第二套预算。采纳混合 schema、工具定义与历史共用上限、多字节累计、调整后继续请求及同步成本测量建议，留模块汇合与 H-05 回验。解析器性质测试留给入站健壮性专项。未做真实工具执行、持久恢复、工作区全量或 UI 声明。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
1e880f002df3ab3bc91d8cd6e30ffe83257e7fd8694cd38541a125d867546db4 AI29-I1/request.txt
348d850e54272a92d00ad9deb200960ab89512cf73ce7a627ec12ef462a7c7a0 AI29-I1/self.md
d53a927e763268ca9d5c2747a209951040950e82f66816b53ca29727c5eda6be AI29-I1/mcp/request-01-deepseek.md
   2026-12-26 13:02:15 UTC -> 2026-12-26 13:03:50 UTC returned 5524d8b58febb3b724ac99016613d30fb91eb9216793f195aa5ee302f34d822e
98dd8247ef0b26eb25211ae5df561eb381ce7b04bc06deb59200559d418f8388 AI29-I1/mcp/request-01-kimi.md
   2026-12-26 13:02:15 UTC -> 2026-12-26 13:05:16 UTC returned 5524d8b58febb3b724ac99016613d30fb91eb9216793f195aa5ee302f34d822e
```

### RULES-R8 独立补审

historical_design_a、historical_design_b 分别通过 D1。implementation_a2、implementation_b2 随后分别核实 I1 的 29 项和独立副本，均通过限定实现。两轮分别计入作者和原 MCP 回执，跨阶段合并补充意见不计入。设计补审的公开说明和脚本登记已在 I1 落实。采纳恢复时读回原配对的建议，由 H-05 与工作区持久化联验。合成示例的本地变量不能保证重启不丢失。更大历史的内存峰值、整包静态质量和变异仍留到汇合阶段。

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
74ee92936f6c44c1bd065430fc003b4900127bc06a7e0f820ea110530f1d5ea9  AI29-D1/design-a.md
6d8c5d391de59674831b3a9a90898c51c5a5fa9ca58de0cb1cae4fcd8eb5d1fc  AI29-D1/design-b.md
```

独立 Codex 实施评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
75529b907d0cc9768420016dd9234fb0703986a71d33d291a63a408d8c25b98e  AI29-I1/implementation-a.md
57af207250f1ed9172de99a8e066a3366754258447456840e8e7f96e911bcff1  AI29-I1/implementation-b.md
```
