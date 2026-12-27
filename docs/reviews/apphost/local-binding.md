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

## AP06、AP07、AP08 联合实施 I3

2026 年 12 月 27 日 UTC。设计依据为 [AP06](interaction-end.md)、[AP07](../../proposals/local-binding.md)、[AP08](guarded-turn.md)。[HA02](../harness/pairing-policy.md)、[AP01](option-admission.md) 及 [HA05](../harness/execution-recovery.md) 的入口与恢复在此汇合。三项分别判定。原有 I1、I2 的失败保留。送审底本 f7146dcc0 加 004–040 共 37 项。121–122 验证交付字节、文档链接和其他 461 项输入。该次统计不包含 Web 资源。AI41 之后的相交行为按 AP07-X1 单列。

### 分项实证

| 决策 | 主要位置和验证 | 本轮边界 |
| --- | --- | --- |
| E1–4 | 015–017、019、028–033、044、049、077–106、163–173、182–185 | 写主、游标、绑定与工作投影从同一状态取值。关停和正常交互分开检查。文本不能证明成功，交互成功也不能证明修复已交付。 |
| G1–4 | 005–014、016–027、033–040、045、050–076、107–112、124–131、145、154–162、177–181 | 访问失效先拒绝。再核对模型、会话状态和受管通道，严格配对通过后才发布。原执行者在关闭或失权后可核实一次已知执行，不能据此发起新写入。 |
| T1–4 | 017–018、020、022、033–036、039–043、046–048、107–120、145、177–181 | 逐次复核准备、记录和发送，保留 AI 的重试策略和 Agent 的唯一循环。实际测试覆盖退避中撤权、交权后受理新操作、到期和取消。T3 沿用 G3 的同一条恢复记录。 |

- **准入。** 127 在受管入口重现错误配对仍能发布。033 末段和 112 核对拒绝顺序、重新打开和历史未写入。145 在重整后的服务上验证 7 项配对和 32 项 AppHost 用例。149 另测目录 5 项、程序入口 10 项和 3 个示例。131、134 是重整前的执行，不能合算为一次合版回归。
- **原执行方。** 024–026、034、038 对照同号结清、未投递、无人报告、在线确认和重复。首卷 109 仅引用旧故障记录，缺同版存储确认丢失的证据。177–181 在本轮独立副本、空构建目录只改存储故障点和对应测试。发布并校验 Result 后报告 I/O 错误，重开只见一个 Result，没有重复执行或追加 Settled。通知失败另有测试，两者分别核对。
- **下游。** 154–162 的隔离 SDK 复跑同一使用程序和阅读室示例，四项下游测试、严格 Clippy 和禁止导入上层的反例达到预期。未注册、丢失原件、进程退出、清理未明均不能推定工具结果。K5 仍由宿主在更换执行者、引入持久证明时复查。E4-L2、G4、T4 的产品接入待 HOST09、真实租约和模型、录制、插件与四端共同验证。普通启动器仍调用 open。
- **质量。** 138–153、174–175 对照职责重整。原准入复杂度 10，拆为初态 5、传输 4 和组装 7，最终 service.rs 最高 CRAP 8。按 DA 行号去重为 337/351，LLVM 汇总为 340/356，保留缺行，不推断分支。保留独立用例中的短固定回答与夹具。变体 2、6 命中传输及模型优先级。采纳 177 对 001 的更正，29 在 033 第 205 行已破坏普通装配，未到受管断言。其他变异未执行。AP06-Q1 保留 019 的单处穷举与每类断言，CC、CRAP 均为 12，AppHost 维护者于动作或显示变化时复查。会话转换的存量复杂度另按 HR06 处理。

### 画面与运行结果

当前 UI 实操为 163–173。作者和四名评审者各自查看 173 所列九张原图，评审员未另启图形程序。按 173 的图片路径查摘要和各回执的逐帧判断。

- CLI、Web 的入口失败、运行中关闭、待审批关闭与重新打开均对照退出码、锁和历史。Web 为本机 HTTP 服务验证，浏览器实操待验。169–170 的 48×16 键盘测试含空闲、运行、待审批、停止、纠正五项。第六项独立模拟输出失败，未设置尺寸。182–185 证实就绪帧只发空或 0 的 SGR，末行 Ctrl+C 动作说明被截，转 TUI01。
- GTK/WebKit 在 1280×900 虚拟屏运行。current-idle、current-pending 是空闲和提交前。current-awaiting 为提交后审批，关闭退出 1，未产生 Decide，文件不变。current-reopen、current-narrow 核对重开与窄窗，Ctrl+Q 退出 0，原历史未变、锁释放。未验证“回到最新”点击。current-zoom 和 settled-zoom 均出现过渡裁切。settled-idle 至 settled-stable 重绘恢复。AP06-U1 由客户端在窄窗、缩放和审批变化时复核焦点、控件可辨识性、全程无色、读屏与异常恢复。

### 复核记录

作者自评及两次补件均有独立记录。四位 Codex 评审者为 ap07_i3_a144、ap07_i3_b144、ap07_i3_c144、ap07_i3_d144。均为未参与开发的新会话，未继承对话，按并发名额依次委派，每人分别审完 001–185 和九张图。A、B、C 收到同轮补件，D 委派时一并收到。E1–4、G1–4、T1–4 三项各自取得五份限定通过。ranges.txt 将 001–176 对应到整件路径、摘要与行区间。两份补件的各项标头含相同字段。原图以 173 的路径和摘要定位。评审者在各自回执记录实际检查范围、角色判断、限制与复验要求。原件位于 R2 归档。

```text
ebbe3a626b12967d39c40deee591ebe24934a58aa31d7b1cfbbb34e0b51cdab4  AP07-I3/request.txt
c30ca75c04b60c778fdc95ee34757b9bfb011adf65bacbb637da7e4982f90bb4  AP07-I3/ranges.txt
01338ad5d6586e5f54855236a5b1bd2ede2e691135d9548604dc10e50c94bb35  AP07-I3/self.md
274f8d77347d7bce4a6e1c9ffff058fc37af232806badd20aec7a3fbeb3c7edb  AP07-I3/supplement.txt
2dcfa19b1203f84acdcccd84eaf7c4ed7631ae10838e21c2ae4955de06eeaa46  AP07-I3/self-extra.md
a50ace030fb6e228fd33efd7c11620f91d6925e0233896ac53e2abd8ae192e2a  AP07-I3/keyboard.txt
39f662851c9461a02173074b65018561366671524706f87a436ae6c74b0c3e8d  AP07-I3/self-keyboard.md
74dc152d45f3429a28abb8817def3daf09dc53cec41548d56dd7600561a65b60  AP07-I3/implementation-a.md
cc4e5ab5b3d7de0d2ef75f96d29761003f4d840e4d3029c813653a61f1a56e2b  AP07-I3/implementation-b.md
256e2c25c682612594d35b568e89912993bb0904a51f6501e4bd56720c9526c1  AP07-I3/implementation-c.md
725fe082fc4002386314baeb281398b013b78b2fa25c788b49d80a73872157dc  AP07-I3/implementation-d.md
```

### AP07-X1 · 合版的用户拒绝与未结束的模型流

按 3d65a5dcf 加 I3 的 37 件核对，测试树清单含 502 项及一个额外消费程序。另对照两次提交与 I3 实操树，四件 Web 嵌入资源逐字节一致。消费程序只构建库与示例。作者自评后按名额并行委派 ap07_x1_a146、ap07_x1_b146、ap07_x1_c146、ap07_x1_d146。四名独立评审人逐人核对 001–042 和 043–048，X1a、X1b 及限定集成均有五份明确通过。实现判断及 UI 判断仍查 I3。

1. X1a 的本机 TLS 服务分别通过 Chat、Messages 和 Responses 向受管 App 提议改动便签。用户拒绝后各有一次继续请求，调用标识、写入参数和拒绝内容与消息对应，关停后便签仍为原文。应用交互正常结束。
2. X1b 给出完整工具参数但缺少各协议最后的结束确认。三次均只收到一个请求，未发布审批提案，结束原因为模型协议错误，应用判定未完成。控制 HTTP 正常结束，未模拟 TCP 断线。043–048 增加 Responses 的正反例，532 字节共同前缀后仅正例追加 225 字节完成帧，排除中间事件提前失败。初次打印摘要缺少函数，排除后重新验证。015 已更正 013 的日志下标错误，验证原始六份输出和精确失败原因。
3. X1-L1 由 AI 与 AppHost 在变更协议、审批或消费路径时以同一输入重验。保留 015 的完整输出核对，不能只查 011 的宽松错误子串。需要固定 Git 底本、同版 I3 原件、离线依赖和启用断言的 Python，不将回环结果算作真实供应商验收。原件和行区间查 manifest.txt 与两卷标头。

```text
879d69f0bacca2d5bc9cfb18c42a4b5a6e6e0285a64342edfca0e88710579c2c  AP07-X1/request.txt
baf43dac45980a3c2def89b8f07ead2da533270ac7684edf781b666314f6a55c  AP07-X1/manifest.txt
e4a72a6ef74c67deea769873b87d7d3a29e16153a656a26fb96b89b64ef1a596  AP07-X1/self.md
2f1d250f6645888ca13f0070152b3f32a7229f106ee4b96bdb6c710372982169  AP07-X1/supplement.txt
4edc5724c48ed1ef142d3f66294fc053276bfc9ae890188790ecbdbafdf67ef5  AP07-X1/self-extra.md
fa5ac2d84ffbe148d8a9ba3c18959c45e539217892f001a756c9b67366978ad3  AP07-X1/integration-a.md
af8d02a9e978ff481331f66daf82518ee7e5f4adf9c5e1f221f59502b5317a1e  AP07-X1/integration-b.md
9b1ca2bb40a3e636cde39268e03e4a47647481968c1fef87ce6ced06c590ad96  AP07-X1/integration-c.md
d35fb3f3917fdc91898b0c23ef178f315196a919d589ba075a2e8c7a0fdf5748  AP07-X1/integration-d.md
```
