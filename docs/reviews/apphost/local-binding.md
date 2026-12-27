# AP07 · 受信装配者与一次性访问资格

[上游依据](../../baseline/apphost/local-binding.md) · [黑盒契约](../../proposals/local-binding.md) · [交互结束](interaction-end.md) · [受管目录](../hosting/private-state.md)

## D1 退回与 D2 复审

D1 共 35 件，design_a108、design_b108 判未通过。作者和外部两份通过意见只在特定时序下成立。D2 由 binding_d2 修订，design_a111、design_b111 独立复核，full-01 两次超时后以同一摘要重送 full-02。五份结论均通过 G1–4 受信本地黑盒设计。按 R2/AP07-D2 的 request.txt、ranges.txt 定位 01–39 的原文、摘要与完整行区间。01–12 是决策与接入约束，13–20 为独立原型、测试与示例，21–39 是复现、故障与质量证据。逐项处置见 disposition.md。

1. 旧示例的开馆标志可以重新变为真。闭馆时无人访问，服务就不会观察到失效。改为每次重新发放资格并永久撤销旧资格。服务还要锁存已观察到的拒绝。两种来源运行同一套下游，覆盖交权、无人访问、恢复、关闭与旧观察者。
2. 已确认结果的通知失败，不能降格成未决效果。旧夹具不能表达这一区别。D2 区分批准前、批准后、结果已提交、通知后与再次消费的事实。验证保留默认 Interaction 的旧用法。八项测试、两种配置示例和严格 Clippy 通过。
3. 质量记录在 31–39。示例最高 CRAP 从 12 降至 8，16 个可运行行为变异和五个删检查变体均检出，五个字段变异不编译，43 个测试与示例位点未执行。未以编译失败代替检出。不同阶段的重复输出依原阶段日志定位。

## 实施前提

- L1 采纳两组独立评审对回调的限制。Notified 只证明调用，不证明展示。执行方核实实际提交，桥接层在通知时拒显，后续记录、准备、发送、重试、审批与交权各自核验。真实产品操作必须核对实际用户所见与原会话。
- L2 与 AP06、HOST09 汇合时，按真实句柄、枚举、锁序、在途请求、取消、占位、关停、持久恢复及旧使用者补验。入口同型不能替代可信来源，插件隔离须由宿主落实。无真实界面结论。
- L3 质量维护者复跑应选空目录并显式核验断言与管道退出。示例固定输入不代表任意参数验证，正式 CLI 区分用法与拒绝，补错误路径及终端实操。

R2 冻结原件与各次回执的 SHA-256 如下。

```text
acc9533c8f4a04161e90ef4befdb310f2dfc4fe830200a5a9d089b62f4489626  AP07-D1/request.txt
981af6b66b7050dbc947dc18f7d308a78a65fe75d3e62d8796ec14819bab0cb1  AP07-D1/self.md
fc629ea206557251bf4866556c6dc9a4251b6e0fa26f73dc568ea5eeb4581c5d  AP07-D1/design-a.md
df5dbf956eff3264b74d48cd58a480384deb4263a4081bb3c0e022f0ab90bde4  AP07-D1/design-b.md
d0bcf1b8d179f80e8032f464b338f16ae85fb2030baa87151ec4b1026c9e30f2  AP07-D1/mcp/full-01-deepseek.md
597f59b14e0511877739b23f5303cef43aa3d76381ba2fc0d5f40aab3b2c050a  AP07-D1/mcp/full-01-kimi.md
83205bf1481f1af7da69ae85239c7d71df953d4bc6a9bfb0de7ab6d918232a65  AP07-D2/request.txt
02c01afc9c5ba3a9ba6ad765bc455fda378e36e04310f5f58d8ae947d713853e  AP07-D2/self.md
4be58b8b5815f97060fe87cd3383b4e4eab03cbc16c8c6dd50d0e1ee98493dc6  AP07-D2/design-a.md
4f2c4a97e56a06cdaf5479ec496c55612dd3664c2d6c55cfb8e868c60cd5f430  AP07-D2/design-b.md
3a0f9c4e9d4b402c1317d3032db91b1bf43b99f88bcd7201fbcb96d07ab3b481  AP07-D2/mcp/full-01-deepseek.md
bf0f52f281956955655b51b80fa82b4b875fbd0aabac6c50ddf1c47163649444  AP07-D2/mcp/full-01-kimi.md
5e403d7e35ecdfe1771758fdaf8291b4cb885dea497acad4d1fa1a6e0a50ba81  AP07-D2/mcp/full-02-deepseek.md
51b8ad0cc1352f89f41c82d2794708520729a80ef6e22b2527eb3a3815a8fede  AP07-D2/mcp/full-02-kimi.md
```
