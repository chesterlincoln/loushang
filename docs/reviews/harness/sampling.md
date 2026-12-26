# HM01 · 主任务采样绑定

[基线](../../baseline/harness/sampling.md) · [契约](../../proposals/harness-sampling.md)

## HM01-D1 未通过

SDK 以 0e5c53c60 为基线，原型作者 Codex /root，独立消费者 /root/sampling_consumer。初编发现工厂和写者借用期错误、示例和测试把引用传入需要所有权的位置。分离借用期、克隆冻结模型后修复。去除不相关的依赖，修正隔离 lib.rs 排序。重新以逐条成功为前提执行格式、检查、严格 Clippy、七项测试和示例。未使用 Python 实现、测试和示例。独评限卷内实测依据，未另跑 Cargo。

自评与 A 认可位置和否决链，A 建议写者替换时直接断言无准备或发送、核对同步核验代价、说明计数与用途。B 同样要求直接断言，并发现阻断。旧调用选项未传任务取消令牌，Agent 等待重新调度时 AI 可能已进入发送。受理后记录成功的同一调度内取消，实测新旧两入口均发起了一次离线发送。采纳 B 的结论，此版不通过。D2 保留两次红测日志和修正前后差异。适用范围限主请求和工具后续，其他用途仍待验。

```text
- 实际身份为 Codex 独立 agent /root/sampling_d_a，未继承对话，未调用其他模型。
- UTC 2026-12-26T10:37:33Z 至 2026-12-26T10:38:21Z。首词 Water18，尾词 River81。
- 身份为 Codex 新建独立 agent `/root/sampling_d_b`，未继承父对话。未调用其他模型。开始于 2026-12-26 10:37:40 UTC。
评审结束于 2026-12-26 10:38:36 UTC。
1e8aecc61bf11f262849b755e4284d29c0d611ea9cd95a4e418913b9d21154f7  docs/baseline/harness/sampling.md
973ec8b4684bc389a116fb68d2ebc92b8c7e6c0e4b55ead5b8e0e25c990744c5  docs/proposals/harness-sampling.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
d7d04dfe0d3cd294aeb524e7cbab891e28e93c271c3239ef056ab53cf37c7e74  docs/design/harness/02-governance.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
8563cc6fdb46c746f6baa4e436b40d50b531802cb79539e5f70d6987b5186166  src/harness/mod.rs
ec5892338f96ff1ab108947b7adaa56ae8396a6b33d8c852059007a154173c4d  src/harness/storage/identity.rs
ee6916bec85701c3431e085b0ec1d4b01fe741f99b1d5ab44e3e2028a7d07c90  src/agent/drive.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
9891d3138e18b873cd1a4eb25ca0e3271c6c615fabd8bb5f3f0b50989eead2aa  request.txt
83c0fd9279116ea7a0ea7b616f51a49d5c8ee639815db5d415abd8f846943013  agent-a.md
72b48d73b957815ad0428327f0f70621c3e2d6ee5f077f27d69f58b9a13a29de  agent-b.md
3df3ccc0301dbf3f754a7c9f45da60ea80af69e1bcd512a014e475088d977cbb  results.txt
5f30f0e42b70b12c36ae32d78921adf1008c619e8e615e77d7ea2e946ed584d4  self.md
c45ad43dc009f33987256ffce467d3857b9ea4b9194f7143417eebdc8a500f4e  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
a4972dc916d445a08bb47695d1c1e44ac252814bc2764a7362d3ce95b3948022  capacity.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
2ed1ef997caae518c26a5be1fdc2cdced5dc087198292ca22c15c5d0dff818b2  diff.txt
5864702a0019a07d0a9d654b5aaa7cb864ead1b1d044cec080ec92ab333a30e5  lock.txt
aa26d16f475e495ab61ada58e8cbc931129c0cc4633d1e84710e8c4d904c930f  formatting.txt
db25dbf59b353c6911dfac1c102a38ff8a226f629457631523122b7fb30c3d03  first.txt
```

## HM01-D2 设计通过

旧实现由 Agent 在调度时向局部令牌转发取消。AI 工作任务可以在同一次轮询内从记录进入发送。新版用原任务令牌作为每次采样的父令牌，保留 Agent 对每次局部取消的所有权。两种入口各一项红测，D2 共用断言均核对一次记录、零发送、取消终局和空闲会话。换根还直接核对零准备和零发送。八项、示例及定向工程检查通过。独立复审者均为不继承上下文的新 agent，按卷内实测评审，无外部模型参与。

- Codex 自评确认记录位置、取消和存储拒绝，不改变重放。A、B 五个视角复审均明确通过。A 建议放宽尝试预算观察是否重试并计数准备。B 建议多工具混合审批后核对最终序号、区分已绑定与已开始采样的轮次。两者对用户文档和大历史成本的建议均采纳。其他用途与 Profile、Mount 必须在实际扩展时单列。
- 另在原型的临时私有库插入 24 MiB 文本，关闭旧历史转发，调试构建单次从通知到绑定 202.064539 ms，含持有者与整段历史摘要校验。此为本机单次读数，不是上限。后续真实宿主必须隔离同步会话工作，实际负载仍待验。

```text
- 实际身份为 Codex 独立新 agent `/root/sampling_d2_a`，无前序评审对话。未调用外部模型。
- UTC 2026-12-26 10:39:58 至 2026-12-26 10:40:41。首词 Water18，尾词 River81。
独立评审者为 Codex 新 agent `/root/sampling_d2_b`，未继承评审对话。开始于 2026-12-26 10:40:02 UTC，结束时间见末行。仅使用同目录 request.txt，未调用其他模型。
评审结束于 2026-12-26 10:40:54 UTC。
5f2c4cdba16e1ec425135ecb41597ccedd92ba6c90f982aa96b70b3cf0597c78  docs/baseline/harness/sampling.md
f65be1699f16d992349b1b0c0ad1f9b2326b65838113efdc263238af1d05382d  docs/proposals/harness-sampling.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
d7d04dfe0d3cd294aeb524e7cbab891e28e93c271c3239ef056ab53cf37c7e74  docs/design/harness/02-governance.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
8563cc6fdb46c746f6baa4e436b40d50b531802cb79539e5f70d6987b5186166  src/harness/mod.rs
ec5892338f96ff1ab108947b7adaa56ae8396a6b33d8c852059007a154173c4d  src/harness/storage/identity.rs
ee6916bec85701c3431e085b0ec1d4b01fe741f99b1d5ab44e3e2028a7d07c90  src/agent/drive.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
b8f64086d202e931dd35fa9b8022c2f49ed0f8a1c683e33e8c3e387937c007c7  request.txt
a029aa84200fc708e77322a7a5ea26a20757959dd8661b25cb639db66fc8f7ce  agent-a.md
70aa7e718d2d269b4b48b713cced2b40dd5cd1310307dd441c0c93b57114102e  agent-b.md
746d4038a3f73118171242073f442f87bd1bbc468bb99920c194ee6a0fe91247  results.txt
cc4e245b9177f61d6c66a598a09d8652b84e8511df853d372b9a50d80d29c4ac  self.md
d9d0699913a3425e2d8b7046326597aa7808d4f6d46eb53e2b4fe6d318c10671  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
a4972dc916d445a08bb47695d1c1e44ac252814bc2764a7362d3ce95b3948022  capacity.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
d8def46a99cade7baa7c469f5d8e96d67257a2cbbe7fb5536c2593ed2bf53e6b  diff.txt
5864702a0019a07d0a9d654b5aaa7cb864ead1b1d044cec080ec92ab333a30e5  lock.txt
a3c10dca4895c83e5b7d7b43be617b58fc341403c0ba87640e1f4593fb8547e3  old.txt
3ca6896403bb4c5231776129a39f42c45c1ba99ba4ccb6ac98d8f99ab66cc316  red.txt
ef08853da539c31adc81fb956461676a801f1f3c87aeede64855bfc92aa417a8  initial.rs
a461b40d40c4533e551c9e931ebdda34fef7f676aa2c551e44e78aa85a2123e2  old_order.rs
93373db857656a38e00da55c559b9180852e8ac60b1ffbcbf42a48626f5f6a1b  size.rs
df39eb9030050589a3e1f4a3a1a68acbe820e5e3127ce146e9b4af623c4ce47e  size.txt
```

## 实现 HM01-I1 通过

主仓 04121becd，另有并行工作记录节点。D2 原测试和示例原样在正式实现上通过，随后增加三次预算内的准备计数、轮次、取消及产品修订和工具集漂移断言，独立消费者另写混合审批。首次编译受 Action::Result 名称遮蔽，私有方法改用完整类型后重新验证。定向格式、编译、严格 Clippy、独立工程 12 项、主仓 101 项及两边各一次正式示例通过，有重叠。主仓覆盖唯一循环取消、治理、会话、写者与 AI 生命周期等。两位独评核对完整同版 28 块与运行记录，未独立运行 Cargo。

- Codex 认可写者在采样前核对持权和整批完成，任务取消可在原调度内生效。混合批准和拒绝两种顺序都在第 7 条事实后重绑，只有批准项执行。A、B 均认可产品任务和层次、工程与测试及使用路径。三方均通过，无遗留阻断。
- A、B 同时建议补验工具结果后替换目录。已在独立工程实测，第一次借出只执行一次，原第 5 条结果仍可只读核对，替换目录没有新文件，未触发第二次绑定、准备、记录或发送，外层 Storage。补测初版有未用导入，移除后严格 Clippy 与测试均通过。
- A 建议显式设置单次尝试，B 建议修正读者指引的标题。采用两处非语义说明改进并重新运行示例。两者均提醒用途和装配须另验。后续队列、Profile、Mount、独立持久提交、实时延迟分布、跨端限制均不能从本次推断。
- 24 MiB 合成日志、当前线程运行时、本机单次诊断。调试构建从通知到绑定 226.025233 ms，通知后另一线程稍后取消至收尾约 2.904 s，发布构建分别为 58.451432 ms 和 426.230187 ms。另一次发布构建在 bind 内取消，绑定前 66.008705 ms，取消后到失败 Finish 返回 517.118272 ms。两个探针使用同一存储实现。同步时延受磁盘、调度、构建与历史影响。含睡眠的诊断未加入常规时序门槛。

```text
实际身份为新建的 Codex 子代理 `/root/sampling_i_a`。本次仅读取指定的 `request.txt`，没有调用外部模型。UTC 开始时间为 2026-12-26 10:46:01。首尾词为 Water18 和 River81。
UTC 结束时间为 2026-12-26 10:46:58。
- Codex 独立子 agent `/root/sampling_i_b`，未继承主对话，未调用外部模型。UTC 开始于 2026-12-26 10:47:10，结束于 2026-12-26 10:48:11。
5f2c4cdba16e1ec425135ecb41597ccedd92ba6c90f982aa96b70b3cf0597c78  docs/baseline/harness/sampling.md
f65be1699f16d992349b1b0c0ad1f9b2326b65838113efdc263238af1d05382d  docs/proposals/harness-sampling.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
d7d04dfe0d3cd294aeb524e7cbab891e28e93c271c3239ef056ab53cf37c7e74  docs/design/harness/02-governance.md
9c970f1c03e86797aaea2eb6d1b61c0e4afc363241a432e740e48ddaf148be9c  docs/design/harness/05-writer.md
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
8563cc6fdb46c746f6baa4e436b40d50b531802cb79539e5f70d6987b5186166  src/harness/mod.rs
ec5892338f96ff1ab108947b7adaa56ae8396a6b33d8c852059007a154173c4d  src/harness/storage/identity.rs
ee6916bec85701c3431e085b0ec1d4b01fe741f99b1d5ab44e3e2028a7d07c90  src/agent/drive.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
e5a7f49c0a41cb3448400d8618496ed6a8a1e11ab1c5a8c7ad5578379324361c  docs/design/harness/17-sampling.md
08e2ab7f1e9a04e60f7b9498ce5b2d262ef77bf0686f7bb178b8d0a9f695f4c2  src/harness/session.rs
47df120e6d5dca21fb85d1a576e57e3a40ed0eab950e84ae90e5adead272f884  src/harness/runtime.rs
01e9f8e20a9203387c780ec8bdc43b247870ce0f81947df21c75606d5f90597e  src/harness/governance.rs
18c30b0144803c619f679365644f35361f1c7162ac2fb6f4e1c8985c0baea2f7  tests/sampling.rs
90a813750ef9cc7f19af356a4104a4b8bb9ad8eb3d5ad249d00f80affd0e3c17  tests/sampling_group.rs
9373d72756a841e5b542eff1d2fa4f7a9959116fa73acb76711818442b3c0d45  tests/sampling_boundary.rs
96113a73738e04c580920d36679a1b32dd6a04ad0accd9cb1547972865749b42  examples/sampling.rs
1c9c7ccea1fef472315645ed5c185b47288f2bb66b1fa4a3f2c7ce30543da574  request.txt
212b46ac45a36cd39e5574c30c6ccdc849dde32f7057d9ff3a9126269051ef52  agent-a.md
f964356dcb11ebe5c164dae024884e32f7ab7291e9ef382e8d6c8cb3a1b9e8e2  agent-b.md
8c7a1ee55a92fe5dfe225537a423a6de49e305af48bae71bd893e9c8f3c1e2ee  results.txt
413d25c7c87daa98a983b9071f5bfb271d6683276c730a374b9f243dcf2bbf4f  self.md
6deb57b2d5058ae8c35cd70586c0d3c2475c72c81c6a116e555a7293515df320  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
a4972dc916d445a08bb47695d1c1e44ac252814bc2764a7362d3ce95b3948022  capacity.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
1acc05793747adbe5a097bce7019bedfe7df09e4f3d038f278890003c6c5dffe  diff.txt
5864702a0019a07d0a9d654b5aaa7cb864ead1b1d044cec080ec92ab333a30e5  lock.txt
4b981e9fdafb85c745be3f13a5eaf1b2c33fce5e279e1e1de337c9554b451878  large.rs
bbe853b7cbee65591cf4569e07ad00af917fe68e3cb8f1e278ae5fdbb79fdec9  close_after_bind.rs
913c0be77c087236bea284ec625d19cf5ceca471e4221447c6d1a34be0346284  after_tool.rs
e4e8e6b4907d6dbdc0c6c264a9935127d004336afe400cde27e036865eb8c984  after_tool.txt
```

复验后的文档、示例及独立运行记录如下。

```text
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
55d9dca7e2a87775e6b0b399d93286f97b4c45b40ff0b7d66e91db8723ef87d1  examples/sampling.rs
a05fba37275907b8541ca706217fbca1770256f439064a36ae38688bc3ef57cc  amended.txt
```
