# AI27 · 发送前的逻辑输入与正文

[基线](../../baseline/ai/input.md) · [提案](../../proposals/ai-input.md)

## 设计 AI27-D1 通过

以 0b3fe5f5b 为 SDK 基线，项目并行变化不涉及 AI。原型隔离使用 AI26 的单模块工程及主依赖，未改其他 AI 文件。完整性记录见下，isolated.sha256 对应两份原型、外部消费者与清单。三方基于同卷，均覆盖产品、架构、Rust、Tests 和 Examples，独评按卷内运行证据核对，无外部模型调用。五项测试、示例、格式和定向严格 Clippy 通过。

- Codex 自评认可准备事实与终局分离。受信范围必须覆盖逻辑输入。正式实现归并请求构造，补实际协议与超时等反例。
- A 确认重试与否决行为，指出按消息条数无法发现内容变动，需核实工具、隐私、旧允许路径及在途超时。采纳，补充正式验证。B 确认默认转发及跟踪隔离，要求复用构造并检验取消与授权，采纳。
- 双方均建议示例也核对本地协议的正文目标。保留并重跑原件，再补正文校验。补充敏感边界与回调可能跳过的说明。这一步不会替宿主授权，也不承诺 HTTP 已发送。A 于 10:23:17 UTC、B 于 10:23:31 UTC 结束。两者均明确通过，未出现阻断。

```text
- 身份为 Codex 独立新 agent `/root/ai27_d_a`。仅审 `request.txt`，未调外部模型，未读其他文件。
- UTC 开始于 2026-12-26 10:22:45。校验词 `Water18`、`River81`。
评审结束于 2026-12-26 10:23:17 UTC。
实际身份为 Codex 新独立 agent `/root/ai27_d_b`，未继承主对话，未调用其他模型。开始于 2026-12-26T10:22:50Z。校验词 Water18 / River81。
5e116446afb9189ed8d0c20312213028bd5c8dcd336170011e673b4c4d0de5f7  docs/baseline/ai/input.md
12b14e207bde665ebe3f00daad32ac99d6f7cae4a68dffa7b98665ca121effc1  docs/proposals/ai-input.md
f06db252ccef96cc18c8505a3930536789e8a63d674f207ca83d8ed03fd7420b  docs/design/ai/02-invocation.md
fe821f993fbb60ec82fd566d1d89d049cfb474edf03eff1240ccc63931195d3d  docs/design/ai/16-observation.md
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
0810fb562abae4db9c1a79ec83da532c2c763c60975ffdf9ade58eb1ff892a0a  src/ai/invoke/validate.rs
496056ac6dff3c1649f2fb9af7314d06ceb37db18bc78be4ec79bad567a254b5  request.txt
28c4e3c948afd78d0fd5b3ca7959dc365e4e6333a6e299143ca264a43d01ffaf  agent-a.md
ce7cb7732709b3fc692399068160a879d04fea8d18dab43f80434c1d04af2aa6  agent-b.md
b786fc5649b2bc278d8b9c186ed9ec7a6c4bc3ad403703edba22af05b38877f8  results.txt
f359a515228664dbc194b955e16f84204da85c4bd135300792a80b8e251d45cb  self.md
3725487016412a1eb6d2ce22c3a8f21cfcf02f05995c5c61fc260edcb47a4f6f  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
457d810d1d3b4ad6ee5543877efef44b810c4892f7a1c6cdedc932305f7cac96  capacity.txt
ebb45d2da42934d812f3cd85604ac467b5c4ca21f34a222e8061af25afaf1311  closure.txt
19774713832ca5391cc19a8d7897dff8a04f4ba387a3f2f12875bc9c4e9d758e  diff.txt
```

## 实现 AI27-I1 通过

三方核对同一版 22 块。D1 完整原测五项及示例在正式源码通过。主仓 66 项含 Agent 取消与模型生命周期回归及一个示例。精简独立 SDK 格式、检查、严格 Clippy、329 项测试及 28 个示例通过，live 未传参，未联网。以上有交集。五个故障分别检出旧入口替代、新视图缺 schema、重试编号错误、空正文、拒绝被忽略。

- 自评认可同一请求来源、不可变借用和同一发送前期限。默认转发增加一次异步装箱，没有复制整份上下文。核对三协议准备、完整工具往返、同名模型私有推理隔离、旧端口重试和取消与超时。不能由回调推断执行成功。
- A 确认产品、架构、实现、测试和示例符合契约，建议补丢弃挂起流。独立工程补验 64 轮，记录 future 的释放守卫均已触发，每次只有一个取消终局。
- B 认可配对和限权、调用生命周期、故障检出及示例。建议并发核对与强调丢弃时序。独立工程补验 32 组，共用同一记录器交错放行和拒绝，64 个调用号与正文和终局均匹配。文档补充提案中的锁与重叠提示，不改变协议。容量设计原文摘至第 46 行，后续容量控制与持久化仍须在 Harness 验证。
- 两位独评按卷内日志审查，未重跑工程。额外两项以未改的 SDK 在评审后实测，摘要另列。全部意见按实际证据采纳，均无阻断。

```text
评审人为 Codex 独立新 agent `/root/ai27_i_a`，未继承对话，未调用其他模型。UTC 起始 2026-12-26 10:28:39。首尾词 Water18、River81。唯一材料 `request.txt` 共 160704 字节，实算 SHA-256 为 `d11e00c2ea6e3c75fb4b7a3f62e19eb7987e491d8adb57a8b5aa18a15d46b9d7`。
UTC 结束 2026-12-26 10:29:27。
- 实际身份为 Codex 新独立 agent `/root/ai27_i_b`，无父对话继承。只看本卷，没有调用其他模型或读取其他评审。
- UTC 起始 2026-12-26 10:29:47。首词 Water18，尾词 River81。
UTC 结束 2026-12-26 10:30:44
5e116446afb9189ed8d0c20312213028bd5c8dcd336170011e673b4c4d0de5f7  docs/baseline/ai/input.md
12b14e207bde665ebe3f00daad32ac99d6f7cae4a68dffa7b98665ca121effc1  docs/proposals/ai-input.md
f06db252ccef96cc18c8505a3930536789e8a63d674f207ca83d8ed03fd7420b  docs/design/ai/02-invocation.md
fe821f993fbb60ec82fd566d1d89d049cfb474edf03eff1240ccc63931195d3d  docs/design/ai/16-observation.md
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
0810fb562abae4db9c1a79ec83da532c2c763c60975ffdf9ade58eb1ff892a0a  src/ai/invoke/validate.rs
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
6df7b079b738f3a742a8dd9f50affe75ff33e43c4fa221ed935974d371dffd44  tests/input_gate.rs
baad05bfb416c6771a182d0e5685b0dc3831ccdb9613491a78c3e733c3894b74  tests/input_privacy.rs
aa0df2ac7579c836ab87fcef5ca00145aafc88872e76abbde1b26241a151f9ae  examples/input_gate.rs
eeec8fc43717db5cb2d9116b6712a8f3d85efde82704b48c06b20126da576412  scripts/check-ai.sh
3874b08a0298408e49e26893ab5db1409e0dc7d2bfd20e4b687fd7494dfd6806  scripts/check-sdk.sh
08ae515d0767eac785dcb69446c2540d96d6c0f1b52813bd8ca2ae76de99da5b  docs/design/ai/27-input.md
d11e00c2ea6e3c75fb4b7a3f62e19eb7987e491d8adb57a8b5aa18a15d46b9d7  request.txt
f6d61ce6a28cc85d2bee95aa39239f9d51db32363ef244aa392dd4dd06fce9f0  agent-a.md
888bbf260ae65d4d1c004208a38583da2d750c15c112d51bde533c071faed4c3  agent-b.md
15a1901a203c11e4aaf4e8f91c5acf38d478c455386344f5f9201a5e1d5dc47e  results.txt
a87cb0b8a3bd96235bc72f834b66b06cc50eb129a2674205c2e7e063fee81917  self.md
f43e5443aeef022dab95cff2b5a157437f251e66d3242aa85a34635069d6a09f  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
457d810d1d3b4ad6ee5543877efef44b810c4892f7a1c6cdedc932305f7cac96  capacity.txt
ebb45d2da42934d812f3cd85604ac467b5c4ca21f34a222e8061af25afaf1311  closure.txt
7cbdac42b46535689f70553a45cea9ed0a1a33ada2f11d3f326100a3cac1da72  diff.txt
07c422b4d726230846b60b11dea7b56ffe49509d77b7a4222d704fa7bb1f5488  negative.py
d631031baac662e28940de57b71b350f7d04f2464f9d1c50a543b58c72eeb619  negative.log
34b55b4154d0f735c284cc90c59c4025401d061d83b9f826add4a05c22ba7c55  drop_gate.rs
b0eb8e2ce771cec1579949c84914f1d97446cd7ca20d6a032cb608d27f732b4a  drop.txt
6c906125df982e5f78420aa39ac497e3f6b18516f1916543530f788595ece689  concurrent_gate.rs
60c42e17150bb6c5b63af9d733aee4b6ddc8ae764e62ae7539b82b713cc56dee  concurrent.txt
```

I1 通过后仅补充上述第 4 点提示，最终使用文档 SHA-256 为 `f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8`。
