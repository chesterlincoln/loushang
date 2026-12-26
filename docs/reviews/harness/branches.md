# H09 · 分支与祖先副本

[基线](../../baseline/harness/branches.md) · [协议](../../proposals/session-branches.md)

## D1

Codex 设计自评通过。原位置、选中记录与本地序号分明。实例锁阻止抢占活跃写者，待批仅为原历史，拒绝执行中与失联的来源。静态副本有保密和删除义务。用两次分支后移走最初父日志的试验证明 API 能独立表达所需副本，Mock 仍在同一进程。覆盖同号请求、新会话无批复权、空版本、深度、旧扫描、丢回执后重号。独立 SDK 严格检查、12 项原内部和 5 项新增契约测试、外部示例通过。原型按测试目录名保存进程内表，仅供串行演练，不具备保证不串用旧目录、限制存储或原子发布祖先的能力。正式版须以独立格式解决持久恢复、完整绑定、原子发布、损坏与体积限制；以 H08 实现通过为前提。模型采样及应用策略未验。

```text
Codex 新独立 agent A（/root/create_lifecycle_a），UTC 2026-12-26 09:12:46 至 2026-12-26 09:13:23。首词 Water18，尾词 River81。实测 request.txt 共 90885 字节，SHA-256 为 3d43ffabf78892a349d74935c54a03619751cd27ab7217568bdd7f70ef23af45。按顺序核实全部路径与原始正文 SHA-256，19/19 一致。
Codex 独立 agent /root/create_lifecycle_b，开始于 2026-12-26 09:13:29 UTC。实算 request.txt SHA-256 为 3d43ffabf78892a349d74935c54a03619751cd27ab7217568bdd7f70ef23af45。首尾词 Water18 / River81。通读第 1–2326 行，按字节剥离分隔换行，逐块核对路径、顺序及 SHA-256，19/19 一致。覆盖基准、提案、H06/H08 与活动导出契约、SDK 清单和入口、会话、只读、分支、发现、选择、创建与存储源码、测试、示例、验证记录及基线摘要。未另审既有依赖或复跑工程。
结束时间 2026-12-26 09:13:59 UTC
25bac144c3b9831c3e18d0f1d226a96e787ee4e3b9a1307e05d70de207e1ee5b  docs/baseline/harness/branches.md
1731738449018c6a44d5f4bb16dfa3e6639f75f9685d766c5879a27b2a9cafc3  docs/proposals/session-branches.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
6b191646d5ccd7280ff6f1f12890dc9510165cebbdfb1fb83e564f5065434bcb  docs/design/harness/10-creation.md
ce1a8fd12cb7ac04cfe6c7a5408670833d9637f5e1efb2c5ecf28da3ad94cef5  docs/design/production/04-transcript.md
3d43ffabf78892a349d74935c54a03619751cd27ab7217568bdd7f70ef23af45  request.txt
ac83ff68a93fa34360a7582a3fadf515c37ca75c622b22f8385d59451732cd22  agent-a.md
a756305e0aec580f18442070388e85969e039546f05ee6296cfa9233e7006f93  agent-b.md
58093c83456445cf643220972509466397034f3f737f240bcc087d65b2371c15  results.txt
8f46dce4e1d4fb69239bbf6008b9af9a00fdd7f9ffe6d17352529e4a10054188  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
061023a7cc783b755e3e81d928cfd05277562e6ac3b3748893ddc5ce21566e82  base.sha256
```

D1 两名独立评审通过。按双方建议删除测试父会话的日志和标记，排除占位导致的假阳性。补验父已结清但截点落在已批准处、新进程仅凭分支重开、有效摘要但非法的历史、超限前置拒绝及 H07 仅导出本地动作。示例展示来源、原修订和实际复制数。对原型的五项断言和使用者示例另存原件，在正式版原样运行。

## I1

Codex 自评通过。以 0ab05fbf6 归档加本次文件为主工程，无未合入队列。源写者锁与新会话标记分属两个身份，只读父历史不触发恢复。格式 4 在同一日志保存所有祖先及本地历史，重放祖先后丢弃其执行态。原五项和原例先行复跑。首次扩大回归碰到缺失结构的新版本错误分类为 Corrupt，已改为 Version 以遵守既有预期，原断言不变。独立工程 98 项、主工程 111 项及两边示例通过，各另有一次同名子进程内重开，未重复计入。验证截断到批准的历史、错误摘要及有效摘要非法路径、删除所有父文件仍可重开且不能复用祖先名、同名竞争、深度和 16 MiB 限额。主工程另比对空白记录和有祖先的空分支，两个导出格式相同。未验证工作区再准入、队列协作、真实模型与端上选择。

```text
Codex 新独立 agent /root/queue_branch_a。UTC 2026-12-26 09:23:15 开始，未中断。分段通读 request.txt 第 1–3789 行，首词 Water18，尾词 River81。实算原件 154141 字节，SHA-256 为 b26eda3a751956977e3e7d4cd100b07c60fabf9c9717a7f62f98ee1d7d5b62bd。按额外换行拆分后，首部清单 29/29、main.sha256 12/12、base.sha256 中附原件的两项均一致。后者其余 13 项按卷首用作定位，未另取。以下测试与命令结果据卷内日志，独立核了计数、差异及代码路径，未执行 Cargo。
UTC 2026-12-26 09:24:23 结束。
Codex 新独立 agent B，/root/queue_branch_b。UTC 起 2026-12-26 09:25:35。首词 Water18，尾词 River81。通读 request.txt 1–30、31–220、221–835、836–1565、1566–2135、2136–2756、2757–3080、3081–3340、3341–3789 行，全程无中断。实算原始 154141 字节 SHA-256 为 b26eda3a751956977e3e7d4cd100b07c60fabf9c9717a7f62f98ee1d7d5b62bd。剔除每块额外换行后，29/29 与卷首摘要一致，review/main.sha256 12/12 匹配，review/base.sha256 15 项中两份附卷分支测试均匹配，其余 13 项依卷首仅定位。未查卷外文件，未自行运行 Cargo。
UTC 止 2026-12-26 09:26:40。
25bac144c3b9831c3e18d0f1d226a96e787ee4e3b9a1307e05d70de207e1ee5b  docs/baseline/harness/branches.md
1731738449018c6a44d5f4bb16dfa3e6639f75f9685d766c5879a27b2a9cafc3  docs/proposals/session-branches.md
f80ced1676d38381177598125a6c1ef464d74b201149751c2fe003ce26c3a870  docs/design/harness/09-resume.md
6b191646d5ccd7280ff6f1f12890dc9510165cebbdfb1fb83e564f5065434bcb  docs/design/harness/10-creation.md
ce1a8fd12cb7ac04cfe6c7a5408670833d9637f5e1efb2c5ecf28da3ad94cef5  docs/design/production/04-transcript.md
d04edfd0196b53a2294bf6e5281663e34743b7451a5e44596c944737ab3b0eaf  docs/design/harness/12-branches.md
df9ed0918af2dbb0ef22e7f3c3b5e3a22129f631e573541d3119efe42f333dc2  src/harness/mod.rs
5e278eee819b3e6df3dd43d3bf9a99fce0b30060a2f9fadc48a56e5bf49c147a  src/harness/session.rs
db0888498fcc6787894182608f192af28fd48cb12b5390706dce2167b822779a  src/harness/inspection.rs
2dab137163c03957933de2dc3a8cf891bb67296d736e0bcee07b86478e63c49e  src/harness/storage.rs
c7e13068412a92245b0295dfec7a8295c5f333052b05ae7622855de3f208a0a6  src/harness/storage/branch.rs
5139c93ed6259d81d44cd2683ea2fa7e2d8484f0320f19d3901814e2387e45f0  src/harness/storage/discovery.rs
3044a1150d3bc16a7d006743c6b5a26cacd8f1e7c847865ad68f077c77a6c9b2  src/harness/storage/discovery/create.rs
b2e4d021a1a5e34e4e4d30f948ae479feb003368ea3eca05aa44cd3664a488df  src/harness/storage/discovery/resume.rs
b22bf01eb352e969f9fa480d63ac70cbf0751adfcf3f6f76e9851d670ef986a3  tests/session_branch.rs
5d417e86c0018976181316f6181701a9f5f398b3828a492ddd7ec6b518ae7556  tests/session_branch_process.rs
951598ed03ef1fb3b72aa15b9cbcb9771bcfa5cf12013d9bd389a50aab7d9abc  examples/session_branch.rs
2fcf2ea8f3a0a92ba87223701def23fd5b1c9a233621244b57fcce04c2131eff  tests/branch_consumers.rs
b26eda3a751956977e3e7d4cd100b07c60fabf9c9717a7f62f98ee1d7d5b62bd  request.txt
97fbffcd20e621caa1395b89f01af2a678971bc4d14fb128a663351a0d17846f  agent-a.md
84aac49b298f2f6ab08d42afdb02949c64d172e7a27481b922998f62edb325a6  agent-b.md
65e161dec97d396696b7b9ed9dfb86e23b51d5066e9e0bfc4ec9516012b6db83  results.txt
d995d2d389ec85fa8f63b1d1bb00d62723e03db8926a8cde736618e1b497ae91  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
6c9fe18a0d12bcb76121a0c421a749ce03a7d4445a74f5701373aa25c7e88d1f  main.log
2993a58cec0f294b9472fa7ac4c939bd7bce9b17ced857f214b414ad6571645d  main.sha256
c2afb310073c7eabdcf7e417e350acb6fb28ec76b766246760d1f004fc1b91f3  accepted.rs
e9b7a0f4fbfb02620d6b373796363e57ace1271e5f129cdcacb4102f6d86dce6  accepted-example.rs
b100fdabf62a1a38a63099ca2fdcb492d07538c1910e57de0dd917537c821603  original.log
a876aa6f832550ce8e7b1a5ee64ba639f7afd7a25c56acdc5bc5b705df1530b9  shape.log
c0909bc05ce6acbb9af12322da921c34b480fdb66e168aca7402184fbca64ba5  base.sha256
2d80e7900c4f10b0ec7fce589f35625b7453792b3b654d891e30a6217056fc96  branch_faults.rs
af3fb346540cd5a0316d371a663cb2e3bf5527ca38980ad19253de3d052ec0f1  fault.log
cf977cbea3e26d8f908cbd5511b5551e74b1615d0bfce8b66c35eedabecf201b  probe.log
a388f9b5252782bb0f1b22c9b29b258fe9d6540d5d85b7960e1376a1ee2298c2  branch_consumers.rs
ce509399483d076c4f33c1c1a78b393dcf8d79cb06cafda09dd730ffe0ef4b42  session_branch_process.rs
564c6f18d9abe4c97914c155bea80eaf8ba2b6b8ee34b5ef28f45972095930bb  supplement.rs
a3728d7176ba62b41f87b1183286ff49b8a8dfdc5921135a07ac9604b4a807dd  supplement.log
```

I1 两位独立评审通过。补充实验在独立 SDK 发布后注入同步失败。检查已可见的祖先前缀完整、父记录未变、未标记不接管、不允许同名重建。在另合并队列 D2 原型的临时副本中，两种活动导出分别先解包成功值再比较，子进程先核对私有夹具再接管。另令子会话在 Running 重开，H06 仅在本地追加 Interrupt，重读祖先和原操作仍正确。额外三个探针通过，不并入送审计数。Ancestor 的 Serde 用于私有格式，不承诺客户端传输或公开持久化，外部构造的对象没有写入或批准入口。示例错误即停，丢确认按 H08 和下列指南核实，不能另换 ID 重发。
