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

## AP07-I1 受管绑定实施未通过

2026-12-27 UTC。AP07-I1/request.txt 和 ranges.txt 记录 Bridge47 至 River59 的 001–134 全行、摘要及重复件。004–023 为交付候选。合卷另审 [AP06](interaction-end.md) 和 [AP08](guarded-turn.md)。作者 /root 及两份 MCP full-01 外评对 G1–4 给出限定通过，独立 service_a126 和 service_b126 各自否决本项。核对反例后撤回原作者通过判断。

- **采纳 A 的 G3 阻断。** 017 L378–404 丢失原写权或无法确认结果写入时仍能通过仅复核交互资格的诊断入口。另查中断记录写入失败，发现同类问题。三个用例在原实现均失败。原测试甚至要求在失权后显示提示，与 G3 冲突。保留原有未决、重新核实和零重放要求，新增零诊断、禁止后续交付和中断已确认的正对照。
- **采纳 B-G1。** 产品检查暂停后，另一线程完成接管，原检查返回后仍会产生新提案。原会话记录出现 proposal、stop。提案和观察入账前须复核资格和取消。原执行方结清在途效果必须仍能进行。要求核对实时增量、新写主继续提交和重开回放。
- **复验路径。** AP07-I2 的 governance-red.log、proposal-red.log、governance-check.log、integrated.log、mutations.log 保留对照。I1 的历史覆盖脚本存在中间映射缺失，接受 B-Q1，不用旧脚本推算修订版覆盖。按修订源码重新取证。I2 尚需同版全体复审，未启用受管启动器。

```text
00b3558913b3441c18c07fbf465021a3c46db304204ce1662c78a2f62b063cb6  AP07-I1/request.txt
c338f553efb95634e07135d7fc4fa74038748dde43828b76665dc2e17ccf3a9f  AP07-I1/self.md
2599399351649e9de75b3ec83b07c4a018552d227c5d945803c80cf5dfedd0a6  AP07-I1/implementation-a.md
b10d7525db3bc12186ca3eba8bc66aa0a6a52f40f8461d7b2a52cc10c580fba2  AP07-I1/implementation-b.md
e7a58ebed7cbd04a4f9a26c130c5b0ea50d2914c5db0bbf86fc0fb85b30b6419  AP07-I1/mcp/full-01-deepseek.md
2277cb3f42fe43dd630159e2d84f902390322fab3b94b5fe26471573f2830cc4  AP07-I1/mcp/full-01-kimi.md
```

## AP07-I2 · 受管执行后的证明没有随执行方保留

2026-12-27，AP07-I2 合卷 001–129 及文末补件 130–131，Birch13 到 Elms83。作者 /root 与四端实现者 ends_impl128。新建 service_a131、service_b131 均未继承讨论或参与开发。作者先行记录，随后分别交两名独立 Codex 与通过各自 MCP 调用的 DeepSeek、Kimi。范围和行号见 ranges.txt。004–031 为 28 件候选，032–041 为驱动与协议，042–067 目录，068–100 及 130–131 为四端过程和窗口复验，101–129 为运行与工程、消费和封卷。两名独立评审与作者查看本地截图，外部模型只审查文字与清单，无画面结论。

| 实施范围 | 作者初评 | A | B | DeepSeek | Kimi | 复核结果 |
| --- | --- | --- | --- | --- | --- | --- |
| AP06 E1–4 | 通过 | 通过 | 通过 | 通过 | 通过 | 限本地交互退出，合版暂缓 |
| AP07 G1–4 | 通过 | 未通过 | 未通过 | 通过 | 通过 | G3 受管核实与 G4 实证不足 |
| AP08 T1–4 | 通过 | 未通过 | 未通过 | 通过 | 通过 | T3 依赖原工具执行者的恢复 |

**合版未通过。** 采纳 A-1 与 B-G3。初评核对了失权后不再追加、不发通知、不重放，以及手工取得凭据后的四种结清。后者在 020 L315–428 先在 App 外创建决定并取证，绕过了 014 L373–402 的 Worker 和 017 L336–422 的实际批准。真实流程里，批准后没有调用 take_execution，会话丢弃后无法重领。007 L17、21、27、041 L25、32–35、039 L32 都要求原执行方核实。只有冻结无法履行这个责任。两位外评对限权、停止及持久前缀的肯定保留，不据此放行。

### H-02 与 APP-02 复现

同一候选另由 handoff_repro 在 HA05-old 复现。input.sha256 固定 199 份输入，apphost.with-probes.rs L1090–1252 增加两组公开路径，run.sh 与 run.log 保留实际命令与输出。均从受管 App 提出和批准第 3 号提案，执行和清理完成一次，关停且释放产品后重开同一会话。

| 唯一差异 | 持久事实 | 重放、备注与结果 |
| --- | --- | --- |
| 原资格保持有效 | 同调用的 Result 为 saved，Finish 成功 | 同答复去重，反向冲突，Idle，执行一次 |
| 工具进入后撤销 | 有批准和 Interrupt，无 Result，重开取证返回 State | 同答复去重，反向冲突，备注前后提交均 Busy，再开仍 Unresolved，执行一次 |

这两项测试的通过证实了缺陷。由 HA05 回到黑盒设计，核对持有者、批准后立即保管、丢失回执、凭据释放及重开后的结清。修订 G3 和 T3 后再复审实施。不得授予普通 Client、插件或后来的控制者补签权。

### 已核实的改进与保留限制

- G-I4 与 G-I5。101–104、119 复现并拦下已失权的诊断和交权后迟到的提案。检查返回后在提交前复核绑定和取消。对照实际交权、另一写主新请求、拒绝和持久重开。撤权和外部写入并非原子操作。
- T-I4。021、105–108 复验退避中途撤权、记录阻塞及 249/250/251 毫秒的取消时序。单次记录、零发送与清理符合契约。不能推断远端效果。B-Q1 接受，下一轮补直接 Checked::record 和 Bridge::notice 的独立调用断言。多制品目录按实际构建输出配对，避免用名称排序选覆盖制品。116 的分段复验不当作一次完整构建。
- E-I3、B-E1 保留无副作用的 Action 穷举渲染。CC 与 CRAP 12 超标，016 的四种结清和同文异义测试逐一核对，新增动作或改变展示前由 AppHost 维护者复查整个映射和终端标签。DeepSeek 提及的 9.4、9.3 仍低于 10 的目标，后续职责变化时再测。B-E2 和窄窗限制见[退出记录](interaction-end.md)。

```text
b106560cf8a31703c9ede92f631ce7bcaa8f1bb4dcc898ffa9366af11f22ceb3  AP07-I2/request.txt
6b5a35c6c3db2339c80fad2114fd22e9154d38b3c1016e48e99832fcc9fa8ca2  AP07-I2/self.md
d44467bd0ed867cabdeba8a001be4467e2a90b45014b5d5241dcd38b4c2e0590  AP07-I2/implementation-a.md
34156aded2a96a1790921234a7affa3f189454447fdbfc0a78bd487a40a3dd39  AP07-I2/implementation-b.md
510f29fc44faa6cc4c98a95ea471e29047b4172ef829e934b8d735bb9fac1f45  AP07-I2/mcp/full-01-deepseek.md
b2e02a96f55c4827da689c0d0754dcb6bf79dfa8f0b2c0eb1acf172674751500  AP07-I2/mcp/full-01-kimi.md
```

另存复现实验输入与九张实操图。

    f1be1c499600faa8abd47dce0270bb3ad958a0d0fce9c946264c591aaf512514  HA05-old/SHA256SUMS
    60cd342a5fed6357b788bb195e0686afaddd0f571dac3254e4f100957f18a20e  HA05-old/run.log
    c0de1b1586ad52381c42561940fa262bf8f8a2176e84078e18f5be87fca6b8cb  ui-env/current-awaiting.png
    1a1b550fa7d3490e7104e8fe97abe7385565e8737298443cdd2796fb94c3b961  ui-env/current-idle.png
    ba17a17944cf0501b50f8fe72140f182db0fa68cbde455bbd24ce48d4cfb2463  ui-env/current-narrow.png
    4aa62317bd2fb08c2bd0c7e34a903eb6e32129f16bcfde0428cb154896e67044  ui-env/current-pending.png
    71439ca76d3952fbb75c451112cb60a8a1a98060aebb6e78ae473afc97a2c7f6  ui-env/current-reopen.png
    d20986bb2546bb45beb83a1a01883f0f232facab03c152312fc90fd0f9af6dbc  ui-env/current-zoom.png
    1a61838650c74c479e98d51fdb451f36110d9e134b021448392837bdb8d1beb4  ui-env/settled-idle.png
    9987a1eaa075edd5b2091a8983070f0eea8273f18f7e4c0dcb9bd5572605130b  ui-env/settled-stable.png
    2a30a81269526604e531ece1553f247caa74a68551db1b4697a9549f86959edd  ui-env/settled-zoom.png
