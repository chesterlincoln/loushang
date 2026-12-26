# SYS.1 · 分层检查的设计与实现

[现状](../../baseline/system/continuation.md) · [原有单次实验](../../acceptance/layers.md) · [新判据](../../proposals/layers.md) · [系统台账](r2.md)

旧 A0–A2 原型的内存演练只作已知行为回归。业务授权、跨轮身份和记录归属在 SYS.2–3 另行评审。本次拆出不含业务产品的 AppHost 和完全不依赖上层模块的 Hosting。用显式误引验证测试会失败。原型从工作树复制上述源文件，不包含产品密钥和外部模型。第一轮构建在 /tmp 返回磁盘配额不足，保留 quota.log。未更换依赖或测试，改用有空间的 TMPDIR。

## SYS1-D1

基准 e4df584e1。Codex 自评通过。七个调用者的实际输出符合矩阵，原型五项回归通过。无 Coding 的阅读室通过公开 Session 打开已中断的输入，验证观察权、旧写者失效和游标。Hosting 仅导出本层。临时给 Harness 引入 Coding 时编译失败，Changed 不能冒充 Verified。判据依赖当前示例输出，对后续格式变化敏感。未经验证的完整能力仍按台账逐包接入。

```text
# SYS1-D1 独立评审 A · Codex /root/sys1_d1_a
UTC 开始 2026-12-26T04:15:41Z
UTC 完成 2026-12-26T04:16:20Z
任务 /root/sys1_d1_b
开始 UTC 2026-12-26T04:15:47Z
完成 UTC 2026-12-26T04:16:11Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
bd1ea1d332e9ff919bbf80a584825c940d8241de1b8f185db756e33875d934d0  docs/proposals/layers.md
5a44d58c3ec653add4997ebcef8b9b0231becb574e20db7c745f4ae5cb4362ba  request.txt
cb65ba250c983bf863f637ceac8b2caa955deb9fb069b5e832d8c24381c76e93  agent-a.md
b7c8a9792159849af0af26fbbd0e034d578c7e096e4c8c3a3cd76b1ab0565201  agent-b.md
9866c3272fa1ccae5fe607f2459dd64081a428471a4996e6d5c3e18875ccdb0e  results.txt
4c60526eed0238395fc33cf8afcbdc5a78df26c7c2b512d6b3725b6c2bd1b605  ai-only.sh
0094231f2f38066f12faf35def02fe34b9e752ef1beb0f36d926423ed0706e48  example.rs
9866c3272fa1ccae5fe607f2459dd64081a428471a4996e6d5c3e18875ccdb0e  module.log
ea4fc1ea7b1aaba4d1295a9bf08e704b537fd39c6d1e6536cacbe55efd72bb3e  quota.log
```

D1 未通过。A 验出仅有提示但执行失败、曾显示 Verified 却以 Changed 结束两种错误被接受，B 亦建议核对唯一末态。用 D2/fixture.py 重建两种输出，原判据均返回 0，见 red.log。采纳 A 的阻断，收紧所有示例的最后输出，并用每份真实输出拼接失败末态逐个验证。采纳 B 的建议，要求 apphost 在 Idle 且便签内容保持 draft 时才成功。采纳双方超时控制和运行环境说明建议。原始成功日志只证明当次观察值。

## SYS1-D2

基准 e4df584e1。Codex 自评通过。七组清洁构建通过。实际拒绝和最终 Work 判据分别拒绝旧版本误收的输出。七份结果末尾追加失败状态均拒绝，应用示例直接断言 Idle 和原文并等待关闭。临时误引仍触发预期编译错误，五项历史测试和两路径通过。当前命令面向 Linux 开发者，输出文本与示例同步维护。

```text
任务 /root/sys1_d2_a，基准 e4df584e1。完整阅读 request.txt 的 1759 行，按所附日志核对运行结果，未另跑工程。
UTC 开始 2026-12-26T04:18:18Z
UTC 完成 2026-12-26T04:18:48Z
/root/sys1_d2_b
UTC 开始 2026-12-26T04:18:23Z
UTC 完成 2026-12-26T04:18:43Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
4ea8326fa86b5f1a2c3de577ffe131c66aed9b01754869b38f7adee455d9bc80  docs/proposals/layers.md
8e950a7f384373968ca630e4b862b2370db86166a542779187e567ec1bf8bdf3  request.txt
b7bab977ed9e1d538c8a519d4d483d9cece9f51f92e4395633fdacf4daa13018  agent-a.md
3fa13e519cfaf2557cac73edf9baff767bffa3f02553d4133b8d8f51dda07922  agent-b.md
a74c54e3e44a25b7984419373d7c56d4f6532c763247e4f4e30ba9be88844624  results.txt
afaa32fd40bd33ccaf9f673af3d6503789d01c28ffbf7728f403732cd0ea44c0  ai-only.sh
0094231f2f38066f12faf35def02fe34b9e752ef1beb0f36d926423ed0706e48  example.rs
028e09ba0230cc5f09f3f89c1409c45d8e4b090e8c93fde8422179257ffa37f2  more.rs
59b0327af63146fad3a4824111b0169fccb304dfcbf5121be9632699fa550864  module.log
f0fd8118988781d5bb3ae61ab5b999e9667b246d09c226881ada0eea3e922d8a  red.log
040178ec292729d47572cad7735d38d4f00e93e78612898b2796499a68794872  extra-check.log
44d10d4d6a5fbb4b83204476713b2ece5fd2d8a02773749726aca125fce726a4  fixture.py
```

D2 未通过。A 查出 Complete 后插入 ToolUse 仍可被后续成功的语言识别掩盖。B 建议补充替换 Complete 的独立断言。采纳并复现，D3 的 red.log 最后一项期望 1、实际 0。新判据核对三行完整顺序，同步核对 Agent、治理和宿主的记录顺序、修复结果及首次失败与复测通过。D3 只修改输出判据，fixture.py 对 D2 原始输出运行 7 个正例和 10 个反例，详见 extra-check.log。采纳双方的使用说明建议。rustc 英文定位暂保留，措辞变更时检查保守失败，后续可按工具链采用结构化诊断。

## SYS1-D3

基准 b6fd9596c。Codex 自评通过。核对编译输入未改变，七条公开调用保留原运行证据。把输出替换为未确认流、在完成后补另一个终态、治理失败或追加失败，均不再被接受。仅检查当前样例约定的业务结果，未将日志视作真实执行者或实际文件核验的替代。

```text
任务 `/root/sys1_d3_a`，Codex 独立评审，基准 b6fd9596c
开始 UTC 2026-12-26T04:19:37Z
完成 UTC 2026-12-26T04:20:02Z
Codex /root/sys1_d3_b，基准 b6fd9596c
开始 UTC 2026-12-26T04:19:42Z
完成 UTC 2026-12-26T04:20:00Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
eedb2e895619c367fa4c8730a8f39658af1b41eccb287e20f3578bb527904e95  docs/proposals/layers.md
32a3935b5dcd107fdc65070289ed31a384cb49c779ae2287556a1c6bdf1dc38d  request.txt
e5ade55a0557160dcc7024180c8b17dea1f46a9a4dab4826733532f8fe3d423c  agent-a.md
70bcdf8e8af420b8f1fd7596f169eaf0c103825fc96df453538336353e23c2ff  agent-b.md
c9f05e3a039525a5d0c007dbbf4168c8fd2347612b092f1f511ab80e2fa285aa  results.txt
ed06a43f6803ec12299d3b14a1b776c61f41ddad50e251c65a4bd0f7cabbf00e  ai-only.sh
0094231f2f38066f12faf35def02fe34b9e752ef1beb0f36d926423ed0706e48  example.rs
028e09ba0230cc5f09f3f89c1409c45d8e4b090e8c93fde8422179257ffa37f2  more.rs
59b0327af63146fad3a4824111b0169fccb304dfcbf5121be9632699fa550864  module.log
b14fc30ddb80a74102a3454ac0d20269b4554d2218bba804bceba8e22c257a12  red.log
4e0867a94cd8da144e7410e58ecdaf43fd78540362e4d45828a17e515bd7e6f3  extra-check.log
5ba516430d84736820759c166b2b5f4f02fd131ec6565045b4537f8fbfaeb7a0  fixture.py
```

设计 D3 三方通过，A、B 均认可七组证据的适用范围与 17 个判据样本。正式实现按双方建议逐行解析 Coding 的三份 JSON，核对方法、事件、版本串联及两条独立检查结果。增加写入夹带 passed 的第 18 个样本。另按 A 建议保留编译诊断，按 B 建议限制每次 Cargo 构建时间。误引依赖改查错误码和注入行，降低对诊断文案的依赖。正式检查重新编译运行七组。

## SYS1-I1

基准 b6fd9596c。Codex 自评通过。以全新目标目录重建七组并逐项运行通过。临时误引只产生预期 E0433。复核三份 JSON 的事件、方法、输入输出衔接和写入夹带结果的反例。共 18 个输出样本符合预期。工作区格式、两个受影响示例严格 Clippy 及实际运行通过。使用文档标明需要的环境、运行方式、历史预置与验证上限。

```text
任务 /root/sys1_i1_a，基准 b6fd9596c。已分段通读 request.txt，按所附源码和运行记录评审，未另行执行。
UTC 开始 2026-12-26T04:22:07Z
UTC 完成 2026-12-26T04:22:27Z
任务 /root/sys1_i1_b
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
eedb2e895619c367fa4c8730a8f39658af1b41eccb287e20f3578bb527904e95  docs/proposals/layers.md
cb0f8086e26153cffc0141c1e81a3b872da13e425c22da191307ecf6647211e8  scripts/check-layers.sh
0094231f2f38066f12faf35def02fe34b9e752ef1beb0f36d926423ed0706e48  examples/reading_room.rs
452db35898f65db22a932ae916257362a61830d32895cad5d99d47ae4aa193b3  docs/design/02-layers.md
028e09ba0230cc5f09f3f89c1409c45d8e4b090e8c93fde8422179257ffa37f2  examples/apphost.rs
e88d3b1c3d56f01811bfeb44ef2da5b456f1fc0b2bf75fd44dadf2cd61fa78d1  request.txt
8ce28a4a7023960dbc86aedca5f3242d107cfecd5548aeeabefe5b8c8a622ee6  agent-a.md
1df55753fd854aeeee36c9f01a060926023a97bb5ebfe51566607c98afa92f9c  agent-b.md
d4d1807fb34b3649fe2d7e82386673d0b5d239ca26cd729c610ca45e10fe4a58  results.txt
4922ca0b7b891a3d0bd686d338ee9cd0bad16101223f7ef809dc5dacf4848945  module.log
34331cbde7db35d963ad9ac6f0668fe0454b063786d5da9e0339224f241e2aed  extra-check.log
dd58df0427531d1d54eb50ec09807db4bc2f095e3ac58dabd6c02104c0e63221  extra-check2.log
59b0327af63146fad3a4824111b0169fccb304dfcbf5121be9632699fa550864  before.log
5e87c12e4166b553144829dcbdcdfadc70fb3f5983cd7a3b215cbb98bd98cd0b  fixture.py
```

实现 I1 三方通过。A 建议检查空指纹和错配，B 建议核验状态字段与正文首行，双方建议为原型编译限时。均采纳。I2 不改变各组源码和 Cargo 路径。复用 I1 七份实际运行结果及两个示例的检查日志，复跑加时限的两次原型编译、五测和演练，重新判定 21 份输出样本并以 I1 的 Coding 真实日志运行加严后的检查段。

## SYS1-I2

基准 b6fd9596c。Codex 自评通过。指纹必须为 64 个小写十六进制字符，且按输入输出配对。状态与实际输出一致。空指纹由误收改为拒绝，21 个判据样本均符合预期。原型编译与七个调用方均有限时。仅证明受控示例的结果和模块边界。

```text
# SYS1-I2 独立评审 A · /root/sys1_i2_a
开始 2026-12-26 04:23:09 UTC
完成 2026-12-26 04:23:30 UTC
任务 /root/sys1_i2_b，基准 b6fd9596c
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
eedb2e895619c367fa4c8730a8f39658af1b41eccb287e20f3578bb527904e95  docs/proposals/layers.md
46acfc6ac2fb8869e74f7c1714aca0cb383b5125e8a835eabac257a6e678b01d  scripts/check-layers.sh
0094231f2f38066f12faf35def02fe34b9e752ef1beb0f36d926423ed0706e48  examples/reading_room.rs
452db35898f65db22a932ae916257362a61830d32895cad5d99d47ae4aa193b3  docs/design/02-layers.md
028e09ba0230cc5f09f3f89c1409c45d8e4b090e8c93fde8422179257ffa37f2  examples/apphost.rs
02b36f1c3dab62caed6978307c568d9e8ec313ae153abdc4414a01d15b8c3741  request.txt
c92a9040634cc711c394b01327aaade82cf589ffaab95382f6d854ae30e5db1b  agent-a.md
adb8d34896ce217bd2464d1408acb00a7b1340b6fea0c748c01ba366e01c0d1a  agent-b.md
6de32ec3d2ebbbb750df0be581602dbbdc8170c5de4db33bf110dba293768a81  results.txt
4922ca0b7b891a3d0bd686d338ee9cd0bad16101223f7ef809dc5dacf4848945  module.log
bbbaf8846229103a968a0443b48ca1feef72d10cfda2234ee855599b947619f4  extra-check.log
dd58df0427531d1d54eb50ec09807db4bc2f095e3ac58dabd6c02104c0e63221  extra-check2.log
59b0327af63146fad3a4824111b0169fccb304dfcbf5121be9632699fa550864  before.log
136dfe6f8aead533cfee322042ccd26b35d0a6186f39fe8a48df074fac35315f  fixture.py
282fad1d74e877104ae335cad15503b4760555728d394110be9888d994740087  more.log
992962b5a453c4a92ba116c348ec570673f170ae0961547c47f005acc4698a38  red.log
27f73389964c935c82fa94d79ab1515c61f0c87914ce744c0fbbac116afb7d25  ai-only.sh
d2628402e30415a558821bbe4c545fc3c3c383d40e2e47b0e542eb7e8e2dbc50  ai-check.sh
```

I2 三方通过。A 提醒预期错误诊断可能出现在超时之前，正式脚本只接受错误码、注入行和 Cargo 编译错误退出码 101 同时满足。B 建议验证当前写者控制操作成功，示例已增加当前写者调用 cancel 成功的断言。采纳双方建议，I3 从新临时目录重跑整个脚本，记录实际退出码。

## SYS1-I3

基准 b6fd9596c。Codex 自评通过。最终脚本从空目录完整重跑，退出码 0，21 份额外样本复验通过。阅读室演示已增验当前写者可调用控制接口，作用域仍限空闲状态。两个公开示例均已通过严格 Clippy 和独立运行。误引依赖的反向断言不再接受超时退出。

```text
任务 /root/sys1_i3_a
开始 UTC 2026-12-26T04:25:22Z
完成 UTC 2026-12-26T04:25:40Z
Codex /root/sys1_i3_b · 基准 b6fd9596c
UTC 开始 2026-12-26T04:25:31Z，完成 2026-12-26T04:25:51Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
eedb2e895619c367fa4c8730a8f39658af1b41eccb287e20f3578bb527904e95  docs/proposals/layers.md
82e21378c7a4e3e4e6a43c8663bc75fd3f728f29915f51ceb3978213bd4650e3  scripts/check-layers.sh
3e59f6c3fc7d0c20b1c384f087442b13599a2ef0c5375cab691dfd6be9f6d3c8  examples/reading_room.rs
452db35898f65db22a932ae916257362a61830d32895cad5d99d47ae4aa193b3  docs/design/02-layers.md
028e09ba0230cc5f09f3f89c1409c45d8e4b090e8c93fde8422179257ffa37f2  examples/apphost.rs
555a4362ef3dec961cc4b2e38cf40f5551a0a1e971cddbe509fe900836d3bf9c  request.txt
e0245a4120d2a934e7f7f86a43d306783356466b1eb2d9a6685496f5ec6eced3  agent-a.md
4cef13f500436b6439163397874e83b78e7d716f9d19bc3e018a8842cfa82f5d  agent-b.md
3963570e2dce4d04011a4ff27763af34e66870d59dc5598f0f6fb685c6e9e3c1  results.txt
4ac085d41c9e84d2a57a40c04e6b6753b6a4bde00fb00bae33feb0761cbbd8e1  module.log
bbbaf8846229103a968a0443b48ca1feef72d10cfda2234ee855599b947619f4  extra-check.log
439fb8fd6a65e686c4aee681d006a19af42ecb09569d26ddccf0aab8c0548765  extra-check2.log
59b0327af63146fad3a4824111b0169fccb304dfcbf5121be9632699fa550864  before.log
136dfe6f8aead533cfee322042ccd26b35d0a6186f39fe8a48df074fac35315f  fixture.py
```

I3 三方通过。整次退出 0，原型五项、七组运行、21 项额外判据均核对通过。A 建议把指纹错配样本也常驻并提示具体失败条件，B 建议只允许唯一编译诊断。保留本次独立的错配样本与错误诊断。脚本已输出当前组名与原始结果，正例在同一源码上先编译成功且负例明确出现预期错误。诊断数和消息与工具链相关，暂不为此限制编译器。P09.1 再核对 CI 失败可读性和长期维护。现有证据不关闭任何包的实际业务验收。
