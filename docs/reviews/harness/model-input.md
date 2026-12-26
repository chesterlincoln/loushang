# HM02 · 私有输入投影

[基线](../../baseline/harness/model-input.md) · [接口提案](../../proposals/model-input.md)

## HM02-D1 · 设计未通过
```text
评审者为 Codex 独立新 agent `/root/projection_d_a`，未继承对话，未使用外部模型。起始时间 2026-12-26 10:57:00 UTC。首词 Water18，尾词 River81。实算 request.txt 共 114880 字节、2879 行，SHA-256 为 `8202e37b9dbb87278a42c7cf3f02f14a44f57d4cd4112b4f86af30bad3cb96bc`。
结束时间 2026-12-26 10:57:53 UTC。
- 实际身份为 Codex 独立子代理 `/root/projection_d_b`，未继承主对话，未调用其他模型。开始于 2026-12-26 10:57:06 UTC。
结束于 2026-12-26 10:58:02 UTC。
c3bade99104c2f4372094e459d7d067b52a046cddbaa95100b0f5255d2eda796  docs/baseline/harness/model-input.md
8c7e78081d7daf23d6da17e11f5d96f2cb0c66358ff949de01c421438b928f79  docs/proposals/model-input.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
6448dfa38d66c1f928b73466e0bedd02915b9310bc9c9076be9045a55f14ac32  src/ai/catalog.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
8202e37b9dbb87278a42c7cf3f02f14a44f57d4cd4112b4f86af30bad3cb96bc  request.txt
95199acd14a0ffc97053cced4203b05d3378b0171c493136237d95046c10f130  agent-a.md
caef9ed0c9a36262e8cc5e8ab12acce793e9882cf5ae4054ac4c4a13afa0e7e5  agent-b.md
fbc059efa6e81a3ba82ebda7e2ff332519dc1387e54853c2183dc2754a1b0df7  results.txt
28f7976878c06b16227717f71127f67931c4164f33a74c1ebed43e382598d9ff  self.md
fe2bef1c81a0348cfb3b45607382a66a67e382006319face8a09da9d1bbb7a58  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
45f889588b2cd8a82da4114333d762fdedd57b6babc545e9b6408a4dfd2b68ed  projection.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
39d1a22246f2120f0932f399499dc9da86582329b65ddb2c1f3d8086657e5c00  pipeline.txt
9e9914734f55e52fc6c4bebd8a349cac178730732ea5d4343d27a23f75ec97e7  storage.txt
505e5321f92d4307ff8944184f1938aa7db230dae655f0a974ee73d4f82ed373  lock.txt
a48106eb40884d6f707b908f4c27cbe841195161d4b0f05e9cefc21425c6c5cc  access.diff
```

Codex 10:55:44–10:56:48 UTC 自评原判设计通过，确认私有投影与事实来源分离、回调顺序、敏感数据保护与事后限长的原型局限。初次格式检查发现排列问题，整理后 8 项和示例通过。两名新评审均读完 Water18 到 River81 的 22 块。各自清单脚本首次选区有误，修正后全量复核。二人均判材料不足。示例实际从 route.json 读取 lab/editor，附卷只有 lab/writer 的 lab.json。我漏核对输入清单，采纳阻断，撤回自评通过。

两人均认同保留每次尝试、分离逻辑与准备值，要求明确 ID 形状。A 要求限定字节一致性，B 提醒声明 URL 与网络目的地的区别。采纳至 D2，附原配置，身份反例也显式从两份合成目录取样。采纳两人对各类列表、共享节点、真实回调拒发及附件边界的测试建议，纳入正式实现。必须验证有界编码，投影自身不完成来源授权、增量落盘与恢复。

## HM02-D2 · 设计复审

```text
- 评审人是 Codex 独立 agent `/root/projection_d2_a`，未继承对话。仅查阅本卷，未调用外部模型，未参考其他评审，未中断。
- 2026-12-26 11:00:51 UTC 开始。首词 Water18，尾词 River81。整卷 116014 字节，实算 SHA-256 为 `e44d4a1c182e776beb8425d9a6a1257ba01be50ab9d0b72e4b28b7f54997d67e`。
2026-12-26 11:01:43 UTC 结束。
Codex 独立新 agent（/root/projection_d2_b），UTC 2026-12-26 11:00:56 至 2026-12-26 11:01:51。首词 Water18，尾词 River81。仅查看指定 request.txt，无外部模型调用。实算全卷 SHA-256 为 `e44d4a1c182e776beb8425d9a6a1257ba01be50ab9d0b72e4b28b7f54997d67e`，116014 字节，2905 行。逐段通读 1–42、43–220、221–616、617–1062、1063–1569、1570–1898、1899–2318、2319–2632、2633–2905 行，覆盖基线、提案、AI27、HM01、AI 模型与实际回调、两份目录、SDK 依赖和入口、原型、两组测试、示例、运行证据、上游四段、锁文件摘要及接入差异。评审无中断，无未读段。
c3bade99104c2f4372094e459d7d067b52a046cddbaa95100b0f5255d2eda796  docs/baseline/harness/model-input.md
c1ec4dd823a18e39bd5f66c9e2fe53ad691d3aada77ac9956c57cb25994e578b  docs/proposals/model-input.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
6448dfa38d66c1f928b73466e0bedd02915b9310bc9c9076be9045a55f14ac32  src/ai/catalog.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
3d4e34b087196023ab5f9c762af66b9396847b7bc0aa6e38e2ba455bb5a316f5  data/route.json
e44d4a1c182e776beb8425d9a6a1257ba01be50ab9d0b72e4b28b7f54997d67e  request.txt
826e171361f8b34845d7ca8f6941b81b68281e0b798045614aeee00f7ffcd043  agent-a.md
714127633ee74cec61b90b47fadde847f7b3b4dcd24bf1aa32d3226fa275a117  agent-b.md
b24df4573d9cf0401704828a813acec25a10159b77e8bac0346eca18b25afb28  results.txt
4ae5ddd9a34bca60d08d3e66c26bba901962808b369b964346ecaccd6502245c  self.md
cd8b185bc9d86c312c4f1e7bad7c1f6a2a691b9853b5c253c48f7db299bf4d67  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
45f889588b2cd8a82da4114333d762fdedd57b6babc545e9b6408a4dfd2b68ed  projection.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
39d1a22246f2120f0932f399499dc9da86582329b65ddb2c1f3d8086657e5c00  pipeline.txt
9e9914734f55e52fc6c4bebd8a349cac178730732ea5d4343d27a23f75ec97e7  storage.txt
249ccfb16d066bd00927923ba98b31e3fd0bd0e9200c3af3a0b79915ba137ed1  lock.txt
a48106eb40884d6f707b908f4c27cbe841195161d4b0f05e9cefc21425c6c5cc  access.diff
```

三方通过。Codex 11:00:16 UTC 起复核两份配置、地址与字节范围、受信边界、各项原型结果和拒发示例。两名新评审各自读完 Water18 至 River81 的 23 块并核验摘要，未中断。八项和示例在独立工程重跑，检查、格式和严格 Clippy 通过。A、B 均认可私有逐尝试核验及调用边界，均提示合成 Some(null) 与无 schema 的逻辑表示相同。纳入正式 SDK 预检验证，若 SDK 可接受 null 须回到设计。采纳 A 的身份优先反例和两方关于有界编码、测试、使用指引与实际测量的建议。同步捕获不保证及时抢占。后续未确认事实不得算已发送。

## HM02-I1 · 实现与复验

[核对方法](../../design/harness/18-model-input.md) · [示例](../../../examples/model_input.rs)

主仓 d636270a1 加下列改动，独立 SDK 摘自 a203ac19a 的 AI、Agent、Foundation 和 Harness，此后在这四处和 data 没有相关变动。两边使用同一套正式投影、消费者和合成输入。下列文件位于 R2/HM02-I1，原型在 D1、D2 各自的 request.txt 内，按各卷清单和 isolated.sha256 核对。补证单列，未替换已送审正文。

```text
- 实际身份为 Codex 独立 agent `/root/projection_i_a`，未继承对话，未使用外部模型。UTC 开始于 2026-12-26 11:06:31。
结束时间为 2026-12-26 11:07:26 UTC。
实际身份为 Codex 独立子 agent `/root/projection_i_b`，未继承对话，未使用外部模型，未读取其他文件。首次评审起于 2026-12-26 11:07:53 UTC。校验词为 Water18 和 River81。实算 `request.txt` 共 153147 字节、3973 行，SHA-256 为 `c6aa953dd8d4a350c1fe318bef7a0003c8f63eb8941f5d5d26d2172a4a53c16b`。按路径分隔，排除独立尾词，每块仅去除正文后附加的一个换行，逐项比对顺序、路径和正文 SHA-256，32/32 一致。分段通读第 1–45、46–625、626–1550、1551–2313、2314–3264、3265–3973 行，全卷覆盖，无中断。以下行号均指本卷。构建、运行及主仓与 SDK 一致性依据卷内记录，未另开仓库执行。
评审结束于 2026-12-26 11:08:41 UTC。
c3bade99104c2f4372094e459d7d067b52a046cddbaa95100b0f5255d2eda796  docs/baseline/harness/model-input.md
c1ec4dd823a18e39bd5f66c9e2fe53ad691d3aada77ac9956c57cb25994e578b  docs/proposals/model-input.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
6448dfa38d66c1f928b73466e0bedd02915b9310bc9c9076be9045a55f14ac32  src/ai/catalog.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
3d4e34b087196023ab5f9c762af66b9396847b7bc0aa6e38e2ba455bb5a316f5  data/route.json
24d85bfef086068b19d2f7e3ccddd69d2e65558d3d515df1b4e5a982c51d5eea  docs/design/harness/18-model-input.md
0810fb562abae4db9c1a79ec83da532c2c763c60975ffdf9ade58eb1ff892a0a  src/ai/invoke/validate.rs
08124d647b119f8f41153f51a8b8e73af0f7405fd77a5dcb9a34f546609fb939  Cargo.toml
18108cff43ca9392b7170c3a5d813360c87be3be2c68b4dfaf2cd57b07818b58  src/harness/mod.rs
30664cea6f546fe034d8fc70166a1e86c77d2fa0cc5e76ca5596a114f8049d13  src/harness/model_input.rs
68d7450048a417aa8a3278d31d9ad1142ed3510c745a4945cdfe68b1e3778116  src/harness/model_input/encode.rs
3f5d985949a79428387a0ba9080cebecda7e8bf4596f4fbc73035490b7f1812e  tests/model_input.rs
d19b457636329cb102adcf8288d276bd9f735f5b4ff6fe517496e795a6eb866f  tests/model_input_limits.rs
d9711a6dac0f2355575b077c4281ed15d18185d1666854e9a70a94e48be8f398  tests/model_input_edges.rs
8287b3165c69a82932b09303cec2f6b218be821100f9e03abff7b78736d1bc5a  examples/model_input.rs
c6aa953dd8d4a350c1fe318bef7a0003c8f63eb8941f5d5d26d2172a4a53c16b  request.txt
869fca523c52ca56ad78da2774c19d5f39cb52c2a152e49dd0681b3fb0e1b767  agent-a.md
b489b05d399c8de7567cbd8ba23d5d322b3c785b2469fda37d1fcaf1b8f00f11  agent-b.md
1728f97f4c960d26bcf9d64719dc6e4a9cf889f0aa4b293e40350f1702a6273d  results.txt
2eee1c4b97783b2b0b1508ad03c2b1e54eb75fde7db4bfa5a994261320d99d84  self.md
ff48316a6f78477e032eb4e77a62ad09a8ef7f2c887b06dbf1d53bbaa39d6c20  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
45f889588b2cd8a82da4114333d762fdedd57b6babc545e9b6408a4dfd2b68ed  projection.txt
ce6b4bd34ca7a0aee660735f64333fc460038b679b35c15004f175b835f5f869  closure.txt
39d1a22246f2120f0932f399499dc9da86582329b65ddb2c1f3d8086657e5c00  pipeline.txt
9e9914734f55e52fc6c4bebd8a349cac178730732ea5d4343d27a23f75ec97e7  storage.txt
249ccfb16d066bd00927923ba98b31e3fd0bd0e9200c3af3a0b79915ba137ed1  lock.txt
a48106eb40884d6f707b908f4c27cbe841195161d4b0f05e9cefc21425c6c5cc  access.diff
1e91f0dc0bb89f0b2f7997cf190c3cabd24a77f818bbb0697a66546a7bb0a0ad  equal.txt
f1563cd532ec1efa49efcd2f56eeecdcd63b776d37f7b87d23c1c5ed436d5fb1  main.txt
31f078dcbd5ee3f4b9437475367e21ace0ce35b758cf22423f2f46e361945311  resource.txt
028a524ece92cc3aed7f07594103b1766c78d82b210dd93316aaa516f0d219e8  precise.diff
9d18cc0367fd5d6e8c33b0519818e003664910667891fc553e6c1a5c35c47642  precise.txt
cfca118a7a9f2ae15bd4ddd8bba3d9a20a39db2ee2988f58f96dd94dfbf2747e  numbers.rs
bddbffc9cb9c4f5ce1450e971abfa4013cf994031dbd89c9009395c739e0ef47  numbers.txt
```

**实现轮通过。** Codex 于 2026-12-26 11:05:54 UTC 起核对受信范围、白名单与授权分界、原始值预检、按需编码和失败关闭。两名新评审从 Water18 到 River81 通读 3973 行和 32 块，摘要一致，无中断。三方均明确通过本节点。没有调用外部模型。

- A 确认按次核验而不推断送达，实际预检后显式 null 不可达，受限写入与分块 Base64 可行。B 确认修整、隔离、准备、记录、取消与发送顺序，逻辑选项齐全。两人均认可离线示例使用真实准备并独立拒发，提醒生产宿主另行保障来源与持久化，不能沿用单次 OnceLock。
- 沿用原有八项测试和示例。另由 /root/hm02_edges 独立编写六项并先以原型复验，正式轮再补显式 null 与有效对象对照、附件填充边界和身份优先。独立工程 17 项，主仓加采样和 AI 发送前边界共 38 项。格式、相应编译、严格 Clippy 和两个工程的同一示例均通过。首次或重试的准备超限时该次发送为零，后续重试为零。回调内取消亦无发送。合法对象能进入测试传输。
- A 建议补逻辑编码刚超一字节，另在独立工程以 precise.diff 复验，恰好 32 MiB 通过，追加 ASCII 一字节被拒。B 建议独立断言数值和转义并检查新增选项。numbers.rs 对参数和响应 schema 分别检查布尔、转义、负零和最大无符号整数的原始片段，使用无剩余字段的解构检查 Request 和 Generation，已通过。此为本版补证，后续 AI 变更仍需重新核对字段。
- 发行构建 resource 探针每样本单进程。双路近满约 217 毫秒，VmHWM 增 65608 KiB。96 MiB 附件触发 Limit，峰值较预备好原件时增 32508 KiB。23 MiB 图片成功。262144 原始节点约 11 毫秒，1048576 条短内容约 142 毫秒，控制字符转义膨胀被拒。历史峰值差与单次耗时仅用于发现大额临时分配和调度风险，不是进程内存上限或性能承诺。

用户工作中的增量保管、会话授权、发送前持久确认、终局和重启查询仍待开发。当前为本地离线准备与合成输入，不计真实模型或四端验收。
