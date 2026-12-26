# HOST01 · 受限检查的执行寿命

[现状与缺口](../../baseline/hosting/lifetime.md) · [黑盒设计](../../proposals/hosting-lifetime.md) · [W01 历史记录](01-workspace.md) · [逐包台账](../README.md)

## HOST01-D1

送审基准 Rust `8cbda4bbac483e5a7b7a0100012e04e4340b0ee7` 的 `src/hosting/{mod,isolation,workspace}.rs` 与上游 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。P03.2/P06.1 先核对单工作区 Check，J24 跨层部分待联调。以下材料留存于工作区外 `R2/HOST01-D1/`。request.txt 自包含送审批次，未包含自评与他方意见。清单末六项为复现补充材料。

旧代码独立工程运行新用例。首次受限环境返回 Isolation，见 probe.log。准许 bubblewrap 后复验，旧版接受新写入，见 red.log。首次原型七项通过，独立清单有多余依赖警告。删去多余项、改用内容摘要、补故障与信号测试后，在 prototype 目录离线执行格式、全目标检查、严格 Clippy、测试和 check_wait 示例。九项通过，模拟检查定向停止返回 Cancelled，见 results.txt。没有运行正式实现验收。

Codex（/root/upstream_journeys）先独立自评通过。用户可取回原检查，调用方仍须按既有治理路径审批。单项占位和按实例领取防止结果覆盖和旧句柄误用。等待时限不改变执行时限，控制信号不反向传播。测试需在实现轮以原生进程补强启动顺序、饱和、进程树与清理故障。示例从公开入口覆盖短等、恢复和单停。完整五视角见 self.md。


```text
7e0aa1782e0cb0b91e57b1817874d78365f281d4e73f649c8d120ac855efd00a  request.txt
1d3a1c1437d2f1ccd286a0c0f2fe103c7d40b379b09bbea192fcf01149c79f23  materials.sha256
e1405e3e79a5084eec89984ad73dab5b5d8ddc44469f9293cacda5f1b2ae1c21  self.md
82dda762120dbc5f086fe2175fec2d99041247078702118b772ee569847f5eb1  docs/baseline/hosting/lifetime.md
aed4bc802edcd551e5b39cd337e6b67930756d10f082b4604201dd131f999b6f  docs/proposals/hosting-lifetime.md
deeb8134b39a9308e0f8c765559e6053963104715e35ca04f64b8e777fbd2486  old/Cargo.toml
c1a55701633f20bc7edc4cfeee634c2b23446bf5c5edf0db5dd513112c273acc  old/src/lib.rs
39b1c28771e93dda730da2711fd0ff024facb60c549709c97bdb57946ace4c95  old/src/hosting/mod.rs
95dbe04b6fc05e53a3fd1afa8e918c4c5d12f739a077e3e7cabe0bc7347d6e9d  old/src/hosting/isolation.rs
cc95e894d1afe47397e738c6c944315dec67a91664f06032a2de193a1ab4a221  old/src/hosting/workspace.rs
d89ca8978cc226f33c735ce5bad77799edd8047febea2be6c8a84cf068b0de63  old/tests/dropped.rs
4a8694d8068b68d80a69d61e1ad2aaaafa88a12b763eec06c3d1db2e0466b737  probe.log
f90039e3c94e8ab75fd465cca3b0141d904d1cd6ff801ef97b12c0f98e54ced4  red.log
552191c45589e002b5da49e32ec158201aa295959e9b07eafca86054fc6c9ddb  prototype/Cargo.toml
c1a55701633f20bc7edc4cfeee634c2b23446bf5c5edf0db5dd513112c273acc  prototype/src/lib.rs
c87191c5803088e2a39a1c68413b1e61c9823bb0696cc9346c67e2f4c59fbfc3  prototype/src/hosting.rs
d89ca8978cc226f33c735ce5bad77799edd8047febea2be6c8a84cf068b0de63  prototype/tests/dropped.rs
b6618282a510431e5cc361e854c1688e7769b96fd27a24a1b9900a7c621ab910  prototype/tests/lifetime.rs
7f91fb418113d22af3e4fb13688112df091506e85b08ea91abf11ef467ac2574  prototype/examples/check_wait.rs
52c6074812e3ab5822ac5abfe6f4bc3630c7b9fc7f0bde1c4e3e257f02bf307d  results.txt
52d485b915cd6bab61f58a89f1da338baf588e621cd6e4c4db2ab42d73c67ee5  old/Cargo.lock
e33cf47a5163ee343041259ba0350d33c7da0544211b692f92a44a045612e872  prototype/Cargo.lock
2cf9c56934addedb1298c4678496ad52f45b7bc34e4ed70e7a9633a034ef1017  build-old.log
33fe0d5dcb20a948068a4d3e66b884032f9fadca3a9419b91070fb1618a20fab  first.log
a1fece9d37ecd2d7d6f5ac22c3a0a4ff9b70b9db823cdd0fd1dac13b5e5ad296  old/tests/workspace.rs
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  old/examples/workspace.rs
```

### 独立复核与裁决

Codex 集成自评确认通过。以下两位新建的 Codex agent 各自核验同一 request.txt 的首尾校验词、SHA-256 和全部 17 个正文块，分别完成五视角评审，一致明确通过，无阻断。两人只核对材料，未另行运行。原始回执在同一证据目录。

| 评审身份和 UTC 时间 | 回执与 SHA-256 | 建议处理 |
| --- | --- | --- |
| A，`/root/foundation_host_d1_a`，2026-12-26 04:39:15–04:39:51 | agent-a.md，`efd41f336fc58e379a653478db61cb37133900cf85ed9d7341fe5cc29ee7c518` | 采纳。区分等待离开、停止请求和真实收尾，验发起运行时退出、就绪标识与隔离失败、未知后迟到成功、清理耗时。行为说明补充可变借用和长期宿主处理 |
| B，`/root/foundation_host_d1_b`，2026-12-26 04:39:22–04:40:03 | agent-b.md，`0759f7ff0e6408a5f0a638ea23ba8e1d592649924fbba99ba8d1c28c867216e0` | 采纳相同建议，并加同目录重开、未轮询、连续复查、启动后读错和临时副本清理失败。原型计时断言保留，另以独立观测确认先后 |

以上建议不改变已审契约。P03/P07/P08 保留授权撤销、跨实例控制和端侧状态验证责任。HOST01-D1 设计轮通过，进入白盒实现。

## HOST01-I1

[白盒与使用文档](../../design/hosting/02-lifetime.md) · [执行者](../../../src/hosting/check.rs) · [隔离监督](../../../src/hosting/isolation/process.rs) · [公开用例](../../../tests/lifetime.rs) · [实机观察](../../../tests/hosting_process.rs)。基准 Rust `134aa6a80f6c8e8399c173ef05bf6ab4b661a43b`。主清单由集成方开启 rustix 的 event，依赖锁未改。证据在工作区外 `R2/HOST01-I1/`。主仓与独立工程的 Hosting 源码、对应测试和示例逐字节一致。送审日志在计算摘要前已替换工作路径。

- 早期进程布局探针受限环境不能建立命名空间。获准后第一次取 pidfd 因探针未转换整数而中断。修正后查明隔离 init 的退出通知可能晚于启动器。初版编译 E0507 已通过取得结算值的所有权解决。早期直接沿用 dropped 测试，进程随测试结束立即退出，在异步清理前留下单字节临时副本。已按时间和摘要确认并清除，强化 Busy 及显式等待，另验宿主仍活着时析构工作区能完成回收。程序强制退出时仍须核查残留。
- Linux x86_64、bubblewrap 0.12.0 下两套工程格式、全目标检查和严格 Clippy 通过。独立工程 34 项通过，两个例子运行正常，进程树实测额外复跑三轮。主仓定向 42 项通过，含 Coding 8 项。workspace、check_wait、coding 实跑见 main.log。未在本节点做全产品实操和全工作区测试。
- Codex 实现自评通过，详见 self.md。短等与执行分离，单次身份、防冲突、原调用兼容、分开确认退出与资源、有界输出及故障保留均有对应检查。长期宿主须在退出前显式结清，永久清理故障需上层容量和恢复治理。进程断电、跨实例控制和端侧接管仍按基线落实。


```text
aa3d84bd5ddfbfd5629bc4bf1de02ef998f2d28d5ac35577a457ec0716b5c694  request.txt
fe15fd9f7beb0ba2f2d45fd59daa128bbafa37af41a75f13736c923389ad1a76  materials.sha256
c9d6544057ddcbd2f1b568afad6c117a019f372a09c6550c2dffad461be1fdea  self.md
52d485b915cd6bab61f58a89f1da338baf588e621cd6e4c4db2ab42d73c67ee5  project/Cargo.lock
82dda762120dbc5f086fe2175fec2d99041247078702118b772ee569847f5eb1  docs/baseline/hosting/lifetime.md
aed4bc802edcd551e5b39cd337e6b67930756d10f082b4604201dd131f999b6f  docs/proposals/hosting-lifetime.md
b3b76ebd0cad93ac9e2de2cb414d9094f2643e2d2d798a021ebd439b42fb3bc5  docs/design/hosting/README.md
3a14cbeba6cf26fd62fedc1861165c9f65e95905b0d37f14c3169cc918a371d8  docs/design/hosting/02-lifetime.md
7957cddf43b583a2ace7b68befaac048149c5f2d568a07540ed39d2f8d14e123  cargo.diff
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
645733af4c730a9b63a4dacc6aa841ccff7f48ae5e9b9b2f6d9b9e88a503ccfb  project/Cargo.toml
c1a55701633f20bc7edc4cfeee634c2b23446bf5c5edf0db5dd513112c273acc  project/src/lib.rs
929342587caaa1e4618fe61924c2884e548ba05b87b529be74811290da7d175c  src/hosting/check.rs
a5b85a3718d760e289a8839ce65e6b9e02c08bbd926a7f9fcd9e0ad3a7e78f8a  src/hosting/isolation/process.rs
2d4a015db2801c5c8fbfaf6e73e891f42f57aba621627ea460065dc1255c064a  src/hosting/isolation.rs
0eddc0e30472a37b541db0fc6aa580c95f2291e57cdf6238f30bc4523a70725c  src/hosting/mod.rs
60a1379de8e0f04b4a4701b57333bdf7860c82f09ae1cd0963438c5c723ced72  src/hosting/workspace.rs
c8084a1f142df3696484de2b4d5cba16cd5fe42667c8ba90c9049c0f9613096c  tests/dropped.rs
b6618282a510431e5cc361e854c1688e7769b96fd27a24a1b9900a7c621ab910  tests/lifetime.rs
ed85bdaa7f6d71d91fa6a01c5a455a0de116812b5aeabd4e3264f172d5755871  tests/hosting_process.rs
a1fece9d37ecd2d7d6f5ac22c3a0a4ff9b70b9db823cdd0fd1dac13b5e5ad296  tests/workspace.rs
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  examples/workspace.rs
9b8102f085f22e6deb9abbc8faa67740e8aff54521921ef14d2cea1b31cdfa4f  examples/check_wait.rs
59608e33b1fdc27ed283207e4f364df100257a0c9db8b9d3d6b428f0c6380d7c  dropped.diff
84f782bde247af92ec123aefc3c40ce87efcf891e38d32b64721bd83074735f6  check_wait.diff
4883c81a00d5d3ac024dfec7b509aaf14bc36c3f7adf33803409220a1bba0db4  coding-call.rs
9fd20fed257a74b66bf432551a0a596120dc4792acf063f9d06754c0be084ffe  isolated.log
1b74e59649ee88617919378e5ec43b446c02408012adb71570092d62e6deb989  main.log
```

### I1 独立复核与裁决

**HOST01-I1 未通过。** Codex 与集成方原先的自评漏掉两条执行错误及一项必验缺口，以下两份独立回执均完整覆盖五视角、同版 24 段和清单，未另行执行。原版证据和原先自评保留。回执位于 `R2/HOST01-I1/`。

| 独立 Codex agent 与 UTC 时间 | 回执及 SHA-256 | 原结论 |
| --- | --- | --- |
| A，`/root/host_i1_a`，2026-12-26 04:47:43–04:48:41 | agent-a.md，`7af4379a33d16f642729226dcd04e9d025d23594267b6b72b29b3686b9418200` | 未通过。清理总期限未覆盖删除临时副本，真实取消与总期限竞争未验 |
| B，`/root/agent_d1_host_i1_b`，2026-12-26 04:48:06–04:48:47 | agent-b.md，`8e4349122c207bebab0708c4e4fe61d412c40cd5bbd6c590d3ec3289d908cac0` | 未通过。脚本就绪不能证明命令已执行，真实取消与总期限竞争未验 |

逐项核对 I1 快照，三个阻断均采纳。进程循环退出后 cleanup 未携带原期限，迟到的成功可能覆盖未知。旧脚本先报就绪再 exec，缺失命令与命令主动退出 127 均会走 Failed。原竞争用例只覆盖纯函数优先级及各自单独到达。另采纳两方关于示例退避重查、启动阶段控制、删除时核对根目录、领取通道联测的建议。维持 D1 已审公开行为，修订后重新全量送实现评审。

## HOST01-I2

R2/HOST01-I2 保存全量复审正文、清单、脱敏运行日志、独立工程与新的五视角自评，I1 原材料未覆盖。基准仍为 `134aa6a80f6c8e8399c173ef05bf6ab4b661a43b`，主仓同时有其他模块工作，独立工程与送审模块文件逐项一致。D1 公开契约及六项 lifetime 用例未变。相对原型加强的 dropped 回归与 check_wait 差异均附在正文。

| 核对内容 | 处理和证据 |
| --- | --- |
| 统一期限 | [Cleanup](../../../src/hosting/isolation/cleanup.rs) 从首次决议起保持同一绝对期限。附加计时线程在删除被阻塞时唤醒等待者，删除完成后独立核对期限、复查根目录。注入前序 1.95 秒与删除 0.1 秒。另以[受控同步点](../../../src/hosting/trials.rs) 阻塞首次实际删除，验证在等与迟领两条路径，Busy 保持到释放，均只得 Unknown |
| 真实取消竞争 | 观察实际隔离程序后暂停登记，期限及停止同时成立时返回 Cancelled。另一项在登记 Timeout 并发出 TERM 后才停止，目标忽略 TERM，最终仍为 Timeout。核对进程、目录及重复领取 Conflict。第二个 pidfd 获取失败和放行前取消分别实测，无活跃子进程 |
| 程序身份 | 先核实程序可执行性，读取受控进程实际目标映像与 pidfd。独立[实操](../../../tests/hosting_process.rs)中缺失程序返回 Isolation，同解释器快速退出 127 返回 Unknown，观测到真实程序运行后退出 127 返回 Checked(Failed)。未增加 Python 启动依赖 |
| 使用与范围 | 示例增加有界退避核实。文档说明 126/127 观察限制。跨会话、实际目标执行和长期宿主恢复仍待消费者验证 |

独立工程 40 项及两个示例通过，另重复两轮各 16 项故障与进程观测。主仓 48 项定向检查、三个示例通过。两套工程的格式、全目标检查、严格 Clippy 通过。未在此并行节点另跑主仓全量回归。Codex 实现自评通过，待两位新建独立 agent 复核。

```text
993a252d461371e0ed26debd62a8da874753f2bd3b557919a526d865302c9404  request.txt
a45c909381c9f0e51617c8d25e6321eccfbbca58552b10cf42b4e752599167a8  materials.sha256
62c59ed8542fd8817aea6457a78c8624c3ba1775e356c3747ef6f1411b90624f  self.md
52d485b915cd6bab61f58a89f1da338baf588e621cd6e4c4db2ab42d73c67ee5  project/Cargo.lock
82dda762120dbc5f086fe2175fec2d99041247078702118b772ee569847f5eb1  docs/baseline/hosting/lifetime.md
aed4bc802edcd551e5b39cd337e6b67930756d10f082b4604201dd131f999b6f  docs/proposals/hosting-lifetime.md
b3b76ebd0cad93ac9e2de2cb414d9094f2643e2d2d798a021ebd439b42fb3bc5  docs/design/hosting/README.md
076022eb0ed89b4b33627e2056966ec59959344b1ecdf7cad696f941f0142771  docs/design/hosting/02-lifetime.md
7957cddf43b583a2ace7b68befaac048149c5f2d568a07540ed39d2f8d14e123  cargo.diff
7870821dbbf1497b2db13d7269f2e061b93e3685b68c90b85f399a9963444f4a  Cargo.toml
645733af4c730a9b63a4dacc6aa841ccff7f48ae5e9b9b2f6d9b9e88a503ccfb  project/Cargo.toml
c1a55701633f20bc7edc4cfeee634c2b23446bf5c5edf0db5dd513112c273acc  project/src/lib.rs
e41373549fc2a978b9aaa967fe6f4fd799c8f9d671684330f924d8f543f1a52f  src/hosting/check.rs
0122a7149457151299a65a40655d8372dc0d141d763b31453a284298a19a5a75  src/hosting/isolation/cleanup.rs
35ec930cf373940a65f46d3e316a22480d17564d80e963a7745d50202260c1ce  src/hosting/isolation/process.rs
a69fef378da7a64e4e8b979e0b8c64007025efdbd33e65d9d2eb74215b5cc4db  src/hosting/isolation.rs
056541f237b15a190deb50042539ce60b9881d4e389c56878795fece81dc22d6  src/hosting/mod.rs
190771d8c8af6b926e961a1ff3c3d18c8afd028a75a5b68a96bcd0876abf8658  src/hosting/trials.rs
60a1379de8e0f04b4a4701b57333bdf7860c82f09ae1cd0963438c5c723ced72  src/hosting/workspace.rs
c8084a1f142df3696484de2b4d5cba16cd5fe42667c8ba90c9049c0f9613096c  tests/dropped.rs
b6618282a510431e5cc361e854c1688e7769b96fd27a24a1b9900a7c621ab910  tests/lifetime.rs
9079cb73caf10d76de5bbbcda7990c389b25677f9f1fb21068301acb3acedc8f  tests/hosting_process.rs
a1fece9d37ecd2d7d6f5ac22c3a0a4ff9b70b9db823cdd0fd1dac13b5e5ad296  tests/workspace.rs
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  examples/workspace.rs
109d7ee12a1368bb2e7970880cb22196ca047e3f04c567b94280d364f4bc1dce  examples/check_wait.rs
16e4cf780d5d587d333ad57c3b8b8a1081ba478c44fa663690af2cbc997cbe2a  dropped.diff
6377a3b249466944b5f09690e629c8cb85aeaba922b027f638feb8a4bfdc6b67  check_wait.diff
4883c81a00d5d3ac024dfec7b509aaf14bc36c3f7adf33803409220a1bba0db4  coding-call.rs
252a3633c8b8470e79e5a47e92152e8a02dba46dc678801b872cb16d3707831f  isolated.log
7d32a0e0a5d500e88b0daec1136eeceb7c69e0fe732f891b95c5a259066d1e5d  main.log
```

```text
身份 /root/mh_i_a，UTC 2026-12-26 04:55:53 至 2026-12-26 04:56:47。
Codex 独立 agent `/root/mh_i_b`，开始于 2026-12-26 04:55:58 UTC。
评审结束于 2026-12-26 04:56:59 UTC。
993a252d461371e0ed26debd62a8da874753f2bd3b557919a526d865302c9404  request.txt
839c8ab0b92ae8775f39e972b461de67c31adbffc03a0dc210693d03167dd96e  agent-a.md
05fa3d79b34f78fa350041d35793501a94ecdeb99f07c239a221121c36d98b10  agent-b.md
62c59ed8542fd8817aea6457a78c8624c3ba1775e356c3747ef6f1411b90624f  self.md
8a0bfb24bebb8a37ca4a99889e66aee20a84b328ef1ea84d482069418a40b423  integration-review.md
f279d1126341c53b5f43c960bef0996bffc222482dab24c4d7674a777b4d0f27  patch.diff
1a8a4430425f4f290feffef9442cde33862f7988c702c84887133a052bbe0f5e  extra-check.log
```

HOST01-I2 通过。Codex 整合自评及两名独立评审均认可修订。A、B 分别复核 26 块完整材料，许可前置、执行证据、归属、停止与退出竞态、临时目录超期、晚领取不翻转、示例与依赖均无阻断。两份报告依据实测日志作判断。

采纳两方关于首次固定句柄失败和 126 的补验建议。在 I2 独立工程副本应用归档 patch.diff，初次固定前采集启动器、init 和等待助手的 PID 并注入失败。未放行目标，结果为 Isolation，释放后三个进程均无活动。另跑目标缺失、未核实执行的 126 和已观察执行映像的 126，依次为 Isolation、Unknown 和 Checked(Failed)。两项通过。126 的真实程序是测试夹具，生产启动器无需 Python。附加试验未更改送审源码。

采纳上层建议。跨实例冲突、未决意图、Unknown 后取回和重查、退出前仍需持有未清理资源由 P03、P06、P07 消费者验证。当前短命示例不能代替常驻执行方，关进程时内存句柄丢失。真实竞态测试已按原生检查点同步，短等基线另保留既有固定时长，用于复现旧故障，不单凭短等时间断言进程已执行。
