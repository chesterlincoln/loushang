# HM05 · 逐次采样提交与移交

[基线](../../baseline/harness/preparation-gate.md) · [提案](../../proposals/preparation-gate.md)

## HM05-D1 临时方式通过，指定模型补审未通过

隔离 SDK 与 HM04 正式保管实现组合。/root/send_example 编写用户示例和 4 项主任务契约测试，/root/send_cancel 独立编写 7 项中断与负面测试。两者只依据公开面。Codex 复跑检查、全部 11 项及示例。两名全新独评均完成同一卷 24 块复核。A 首次核验脚本的块偏移有误，修正按原文分隔重新核验无差异。未调用外部模型。

三方均认可以一个独占状态保留阻塞任务所有权至决定交回，交给 AI 的记录器不能代管外部写权。正式层去除两处临时解包，明确必须持有原许可、装配和会话直至主任务与提交收尾。采纳两份评审提出的不同准备值重试、零身份、意图中断、会话持有与开销补验。授权与原路径的真实持久化、终局、Profile 和 Mount 联动仍须在生产节点验收。

```text
- 实际身份为 Codex 新独立 agent `/root/gate_d_a`，未继承主评对话，未调用其他模型。UTC 开始于 2026-12-26T12:04:05Z。
UTC 结束于 2026-12-26T12:04:55Z。
- 实际评审者为 Codex 新建独立 agent `/root/gate_d_b`，未继承主会话，未调用外部模型。开始时间为 2026-12-26 12:04:29 UTC。
结束时间为 2026-12-26 12:05:23 UTC。
94b661cf34af7adcaa511089ab5be16c014130b8cb460ec9e8a2347753df618a  docs/baseline/harness/preparation-gate.md
d45364eaf5c619be8d93bb004b431d38066918b44026fa7b92eef819b1060a60  docs/proposals/preparation-gate.md
f076a9a1055c41d5a3e661b6139b8b4183c85950c6f959379b481d8f14263821  docs/design/harness/17-sampling.md
24d85bfef086068b19d2f7e3ccddd69d2e65558d3d515df1b4e5a982c51d5eea  docs/design/harness/18-model-input.md
c99816727988f132c30d193f48af39e5bec0e2f104a41f76f90715da3b5d01b4  docs/design/harness/19-input-archive.md
e202023b4722135ca6fa0d1f215bb6d7b295214ef01c3467062aa1ca1e4f8331  docs/design/harness/20-input-journal.md
f1d6765070de387f6a5c4e8ad1f65a980b2e8cca02489484b5340649dbc176f8  docs/design/ai/27-input.md
47df120e6d5dca21fb85d1a576e57e3a40ed0eab950e84ae90e5adead272f884  src/harness/runtime.rs
5d33cc9305422731f9cd8cf3e7aaf7fc186ef39891c8069c73f67aa2f2d9c5df  src/harness/model_input/journal.rs
fa99337c9a792ee8735be57631ed7013684740034b4c2edab97d4a307df95bb9  src/harness/model_input/archive.rs
894783aeff7489e5ed86208766865ed61d199cc792f3977c5f22d1680629ad21  src/ai/invoke/mod.rs
48316ea1843e521897a5e3150db7ea0f7f7c09de56857421b5f28b4317006e4f  src/ai/invoke/runtime.rs
9dd0e34d58cd5b3797fc330d1ded68116f747182840b7886fb99ff91086820da  data/lab.json
44252faad29c99dd2249edd757583b61c9a386d88bad57506c716508f9f520f8  request.txt
c0219b33e8d63f8aabd3e3d1e9ec1772cbf466a3838758d0102c1202e5e177a2  agent-a.md
59ecbcc2826c525f1be8b571645f90c2225a8d56b46e77f5dde8074f87b2fa51  agent-b.md
f5b948b8726813983a757eb9477b7995bfd00bab00101b049c91da697128fd15  results.txt
f8992837c5585eff91d2d2317e6674265c3f1513429f76ce38035b42177b0710  self.md
6e744ac65875bb248be38617b004786d72594f6816602ac077dbabcc7d28f6aa  isolated.sha256
e347092de3153e7f57a159d95218f0390d053b5b4c227141d51984bee5582b98  fixture.py
98075f93a5fbf9ae28d8176c573ed361afb0c7cbac3464ee334ebab258dee86a  closure.txt
5a6808a520bc6874a3c8e79e107df631ece5c67e88b87d156975c4d0ff357cd2  upstream.txt
96ad548dc83fd6e3b5bd596dea615775846f53133ca46bdcd95908448ebd462f  lock.txt
```

## HM05-I1 与指定模型补审

恢复 MCP 后，以下回执均来自同版原卷。设计 D1 的 24 块中，Kimi 通过，要求补取消、授权串行化和大输入延迟验证。DeepSeek 不通过。HG1 未证明确认返回到发送决策期间的许可稳定性。Codex 接受阻断，在真实 AI 调用回调中暂停，宿主提前释放锁时撤权写者已能取得写权，传输仍发生一次。不能只让 confirm 持锁。

I1 的 33 块由 Codex、/root/gate_i_a、/root/gate_i_b 先独评，主仓 53 项与 3 例，独立 15 项与 1 例。新增意图中断、零来源、实际重试正文与四次重开测试。重放探针首次因适配器未声明支持助手消息失败，改用显式支持且逐条核对三条消息的夹具。两位指定模型随后对 I1 原件均给出限定通过，发现上游取消段落末句摘录不全。D1 已退回，I1 不作为放行依据。D2 补齐末句与 AI 预检 1–3 次限制。

性能与治理风险保留。24 MiB 捕获和收尾有明显同步开销，隔离样本首轮询约 210 ms，失联后收尾约 328 ms。生产宿主须做准入、持久来源与终局核实。Kimi 指出 Harness 重新装配 CallOptions 没有转交 pairing，当前只允许完整配对，默认 Strict 保护了这一要求。另核对调用方非默认选项应明确拒绝还是支持，禁止静默改变已声明的能力。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
44252faad29c99dd2249edd757583b61c9a386d88bad57506c716508f9f520f8 HM05-D1/request.txt
f8992837c5585eff91d2d2317e6674265c3f1513429f76ce38035b42177b0710 HM05-D1/self.md
c0219b33e8d63f8aabd3e3d1e9ec1772cbf466a3838758d0102c1202e5e177a2 HM05-D1/agent-a.md
59ecbcc2826c525f1be8b571645f90c2225a8d56b46e77f5dde8074f87b2fa51 HM05-D1/agent-b.md
2ded0dfd953f1f2553e0544a380ccb9ba90e39f46a86f9eaf17f306624c1b3ca HM05-D1/mcp/request-01-deepseek.md
   2026-12-26 12:16:45 UTC -> 2026-12-26 12:18:51 UTC returned db751a116fee93e96810e81447ce0d85baf42d3692c9ed293e8b72954e21ef98
bbe321d3c2ec65dc4000686a484cc67c6197ae7ef71cde4fed26a6ff6453f096 HM05-D1/mcp/request-01-kimi.md
   2026-12-26 12:16:45 UTC -> 2026-12-26 12:20:30 UTC returned db751a116fee93e96810e81447ce0d85baf42d3692c9ed293e8b72954e21ef98
db22ecf4d32a16dce9320706c510141d9c4d66e2d3854ef4132a305c7ded1762 HM05-I1/request.txt
5b429b847dee64db28fff975f04e3b2b0d4b3f0979d6d397411d241d4e16281b HM05-I1/self.md
d36cf3d7cef52d21592ec0e7e80e269708308cc38f13137ec7aea7eb53adea48 HM05-I1/agent-a.md
de90d17351149ac39c9b21732ba16e0ebe67aa018b0d9cbea246084718145f2c HM05-I1/agent-b.md
d7eaf1b1f6d79f56bd8648ebb50c33cc606c70109faaf6905e1d1cfeeadc9908 HM05-I1/mcp/request-01-deepseek.md
   2026-12-26 12:17:05 UTC -> 2026-12-26 12:19:45 UTC returned 0da25fec0f147497a3ba599303eda39e481a95cb08d9b7001f63535bef6e20f5
d922402fd93853a983b3a3e52cda9ad4bd80179cff2cf208cc2191cfa2f70d3f HM05-I1/mcp/request-01-kimi.md
   2026-12-26 12:17:05 UTC -> 2026-12-26 12:21:21 UTC returned 0da25fec0f147497a3ba599303eda39e481a95cb08d9b7001f63535bef6e20f5
```

## HM05-D2 和 D3 未通过

D2 的 26 件原卷由两位指定模型分别核对。Kimi 限定设计通过，DeepSeek 认为材料不足，指出 HG1 仍靠宿主示例持锁，缺少无租约负例和底层持久路径材料。保留 D2 首次模块路径错误和先撤权后发送的失败证据。D3 改由 Gate 独占租约至移交，加入缺租约编译反例、丢失撤权等待者的行为反例、底层文件与编码器原件，复验 13 项及示例。既有 Journal、投影格式和 AI 预检各自归原节点，主任务受信入口之外的直接调用不获得发送保证。旧绑定在新采样开始时失效，预检拒绝可能没有记录，无法依靠一次 bind 推断前次已发。

D3 的 32 件原卷中 Kimi 对限定设计通过，DeepSeek 对 HG1 错源签发、HG2 缺独立用途与装配核验、HG3 共享执行器重投影三处不通过。双方都提示同步阻塞和长期不回收风险。三点均采纳。D3 原 API 上撤销原许可后，新签的一代可让同一类型的原授权端口获得 1 批写入和 1 次传输，原设计没有让端口辨认租约来源的字段。轨迹见 HM05-D4/red.rs、red.log。没有用另一方的通过抵消缺口。

## HM05-D4 初评通过后重开

仅修改隔离 SDK 和[提案](../../proposals/preparation-gate.md)。本轮送审时冻结正式实现。使用 HM05/grant 的 D3 原件复制为 HM05/bound。先复现错误签发，写下新契约用例，旧 API 缺少新入口而编译失败。新原型初次编译暴露测试依赖 Site 的 Debug，改为比较相等性以避免打印身份。原始过程见 HM05-D4/red-api.log、probe.log、probe2.log。之后把用途观察点收紧至原会话已经提交的工具结果。最终按影响分开验证。

| 决策 | 修改、依据和实测 |
| --- | --- |
| HG1 | 原授权端口持有固定 Source，宿主独占配对 Permission。撤权前后分别用同配置新代替换，均在 bind 前失败，零输入批次、零发送。保留 confirm 后暂停的两个分支、已签出两份租约及取消等待，再做 32 次有起跑屏障的准入竞争。缺租约 E0061，独立 issue E0599，取原锁 E0616、复制 Lease E0599。 |
| HG2 | observe 独立提供用途、当前与装配时 Profile、Mount 三元组和提交注册。按 Site 保留接受的依据。主请求可用已核准的不同指纹，重试复用同一依据，工具结果提交后重新观察。七类错配和两类缺失均核对故障、零输入写入和零发送。Site 拒绝全零，Refusal 非穷尽。 |
| HG3 | Worker 在专用线程建立独立 current_thread 运行时，整个 Run 及开库和回读均隔离。清除门内两处 unwrap。跨运行时票据和嵌套运行时拒绝。真实离线适配器准备 24 MiB JSON 字符串，未扩大用户提示限制。两次首轮询约 692、702 ms，宿主用 5 ms 定时分别观察到 112、113 次心跳。正常一发，取消零发且保留一批和 Interrupted。该调试构建样本只验证并发进展。 |

HM05-D4/gate.log 的 5 项与 check.log 的 15 项均通过。后者故意在确认处引发一次 panic，验证中断后仍能收回写者。示例生成一条标题并回读两次本地准备，未调用远端模型。格式、Clippy 和三份负编译见 check.sh、check.log、gate.log。仅限本节点公开消费范围。脚本中的三个反例分别见 no-lease.rs、issue.rs、forge.rs。

HG1-R1 由生产宿主负责并发预算、监督和挂起隔离。租约遗忘或永久阻塞仍能使回收无限等待。HG2-R1 待原会话授权存储和完整装配接入后，需用真实来源复验用途、Profile 更新、注册、重启与终局。HG3-R1 需在生产压力下核验线程、内存、截止与收尾上限，独立运行时不提供同步代码抢占。三项均保留至对应生产集成复查。此处不证明同进程恶意代码隔离或跨进程撤权。没有新增产品界面。用户实操、真实模型和完整产品验收仍开放。

D4 同版 39 件原卷由作者、DeepSeek、Kimi 及独立 Codex A、B 分别明确通过，范围为单受信宿主的一次运行。I2 在两位指定模型通过后先做过接口反例、第一批替换和 24 项定向测试。新增两名独立评审要求后暂停，待 2026-12-26 UTC 13:08:54 两份补审均已返回才恢复。补审只对原卷做独立静态核对，不倒填为首次实现前评审。

## HM05-I2 实现自评

[正式设计与用户入口](../../design/harness/21-preparation-gate.md) · [测试](../../../tests/preparation_gate.rs) · [标题示例](../../../examples/preparation_gate.rs)

旧 I1 在新版契约测试下缺少原代、租约和运行域入口，见 HM05-I2/red.log 的 E0432、E0407、E0050、E0061、E0599。保留原有独占提交与交接，按职责分出准入核对和运行域。先比较原锁再读取证据，绑定成功后必须由端口保留依据。Site 的全零值改在构造时拒绝，入口以 Bind(Policy) 终止。保留取消期间会话和输入日志排他、重试正文逐次不同、崩溃后收尾及两库重开重放。未改 AI、Agent、Session 的职责或存储格式。

| 反馈与决定 | 正式复验 |
| --- | --- |
| HG1 采纳 A1 对错域读取的建议和 B-HM-2 对挂起的提醒 | 替换许可连 observe 都未进入。示例监督者等 30 秒后请求取消，仍等待撤权与线程退出。另用零时限检验等待行为。挂起隔离仍属 HG1-R1。 |
| HG2 采纳 A1 对再次采样的建议和模型对证据保留的提醒 | 已提交工具结果后更改注册，第二次绑定前停止。主动遗失绑定依据时在追加前拒绝。B-HM-1 的生产来源与跨重启要求归 HG2-R1。 |
| HG3 采纳 A2 对采样环境的限定 | 即使带有有效的运行时 Handle，另一线程也不能捕获。空目标工程的 24 MiB 实际准备值两次首轮询约 828、835 ms，5 ms 心跳各 135、136 次，发送各 1、0 次。取消保留一批和 Interrupted。换机或调度条件变化须复核现场握手和计时，见 HG3-R1。 |

主仓按影响复验，命令见 results.txt。按两模型建议在 HM05-I2/check.sh 归并隔离复验。从候选源码根给脚本传入不存在的绝对目录，校验 110 份消费输入及独立锁，运行格式、两组定向测试 6 + 20 项、示例测试 1 项、实际示例、Clippy，均通过。四次负编译分别命中缺租约、独立签发、访问私锁及复制租约、误引 AppHost。原始输出见 consumer.log。没有重跑全工作区。

仅对门的三个实现文件运行质量检查。固定版本与范围见 quality.txt。Dryer 在 18 个函数中对达到规模门槛的 16 项未报相似度达 0.8 的候选。Crapper 的最高圈复杂度为 7，缺 llvm-profdata 及 llvm-cov，CRAP 未知。Mutator 提供 28 个变异，26 个可编译且被行为断言检出。1、2 初遇超时，另跑直接断言验证失败。15 以正向重试路径检出。14、24 编译失败单列。参见 mutation.log、recheck.log。

作者对 HM05-I2 限定实现自评通过，五视角和范围见 HM05-I2/self.md。覆盖 HR01-I1 和 AI29 当前调用关系，卷外依赖不作新结论。没有产品 UI 变更，仅核对文本示例和错误分支。真实远端、生产授权、终局和完整产品仍待验证。各方独立评审及汇合另记。

## D4 与 I2 重开，D5 和 I3 限定通过

D4 原有 independent-a、b 补评与后续分阶段 design-a、b 为不同回执。后者均拒绝 D4。回调仍受阻时，原测试仅返回 Exit，释放了 Session 及临时根。它只证明 Journal 忙。保持根路径后，在同一目录重新取得写者成功，按预期违反 Busy。I2 同样使用这个夹具。即使实施评审员与两模型在 I2 未找到阻断，也不能确认跨对象所有权。撤回这部分结论。

| 决策与定位 | 修订、复验与结论 |
| --- | --- |
| HG1、HG2，D5 的 1–30、40，I3 的 1–26、28–30 | 用 Visit 保存原会话、根及装配。正常、取消、超时，以及丢弃一次 retire 等待者时均保有写权，在交接完成后释放，重开核对原来非空日志。probe 为故意分离绑定的误用场景。保持公开 API，不把会话回收移入记录器。 |
| HG3，D5 的 27–40，I3 的 23、27、29、31–48 | D5 对中断复验 15 项。I3 主仓与隔离副本各复验 6+20 项、实际示例与严格 Clippy。24 MiB 真实本地输入首轮询主仓观察到 116 和 111 次宿主心跳，隔离副本均为 105 次。正常和取消均有一次本地确认，传输分别一次和零次。大值首轮询的 Pending 及计时受调度影响，不作时延或吞吐承诺。 |
| 示例与测试，I3 第 30、33、49 项 | Kimi 对 1–48 无代码阻断，但未签发，指出实际运行示例没有执行其内置测试。复核原隔离工程清单后仅增跑该目标的内置测试并复核示例与 Clippy。内置超时、取消与租约等待实测一项通过。脚本按错误中止，三步完成。独立 Codex 两人核对 verified.txt 中 1–49 及完整输出。两模型对去路径的第 49 项补证单独通过。补证未包含业务输出与逐步退出码，不能单独证明示例行为，须连同第 33 项使用。 |

D5 和 I3 作者及两名独立 Codex 设计、实施评审员分别核过整卷，均限定通过。DeepSeek 与 Kimi 的 D5 首次超时后第二次覆盖 1–40 通过。I3 DeepSeek 对整卷通过。按 Kimi 原卷明确的唯一签发缺口及补验闭合结论，限定上述实施范围通过，未将补证计为第二次整卷审查。沿用 I2 未改三份核心源码的变异、独立消费与可见性反例。CRAP 待可靠行覆盖。与并行 HA01 的 runtime.rs、governance.rs 及 17-sampling.md 分开核对，这三份上下文按 1ad127e76，汇合须沿真实调用链复验。

两模型指出 Driver::prepare 重建 CallOptions 时 pairing 会回到 Strict。检查 I3 第 8 项确认未继承该字段。记为 HA02，需先核对会话配对和公开选项的职责，验证不得静默删除未决效果。此次不擅自放宽。长期卡住的同步回调、并发预算、持久授权、终局关联与真实服务仍受 HG1-R1 至 HG3-R1 限制。无产品 UI。

补充原件摘要如下。verified.txt 在原卷后追加第 49 项，49.txt 仅含去路径工具链证据。
```text
9ffad74a694a00884bbdf8eb77901f3df82e7c00438bedfdd45016e498ff4f06  HM05-I3/self-extra.md
8347c44bf7686ed998e206f779177a153c5dc6e2c08e672518694d41f934390f  HM05-I3/mcp/verified.txt
f8323f4f12fbb0dc1b2f7ec613dfe805285d080f358e20e90b6bf55ca9b5b367  HM05-I3/mcp/49.txt
```

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
bdee564052ea24a5c6e3e8b57fa85167c97d6308286a347354d0d9a7b3b48f72 HM05-D2/request.txt
4dd1e96b36588e7b5ccf26176b3325f0540e6727efab8cb954f2c85343d0ebf1 HM05-D2/self.md
fadc70db61aec3afdcbc4c9d6264ca87ae3a0f5de181a6815300b44dbf934c1c HM05-D2/mcp/request-01-deepseek.md
   2026-12-26 12:28:30 UTC -> 2026-12-26 12:31:21 UTC returned cf989a83acde441877106146b8cd17beff144b17b785fd9f36b5713a083049b4
3bf50ea100532b407326ba029828b878869f5f8bc58fcbb4701ae88429c37fb8 HM05-D2/mcp/request-01-kimi.md
   2026-12-26 12:28:30 UTC -> 2026-12-26 12:32:23 UTC returned cf989a83acde441877106146b8cd17beff144b17b785fd9f36b5713a083049b4
b2e9ad0fb32a2b1b40ca2679f7a9acbf3faae1530fd652af23816f1fff5f3c10 HM05-D3/request.txt
b11a60df31a09a6e653bf2e8becdd264c518362263a1e78a3982e75e03b53808 HM05-D3/self.md
f642409b0358ffaf409f3c821a7dc1b9a346188101a95dd5948af3ce6719153b HM05-D3/mcp/request-01-deepseek.md
   2026-12-26 12:38:55 UTC -> 2026-12-26 12:41:27 UTC returned 7b564be81aa6ec26ad889cce2eeca4cd594849449c8445e0de4a3ea44c3422e1
16183aef0b6ff4e13be70c1c955dcb58d1691e255b3ee3b0a161c9d8db7c6f90 HM05-D3/mcp/request-01-kimi.md
   2026-12-26 12:38:55 UTC -> 2026-12-26 12:43:12 UTC returned 7b564be81aa6ec26ad889cce2eeca4cd594849449c8445e0de4a3ea44c3422e1
a88098152af3defba6427cbc3ce303da7c2ac337405cdf16c051cafc142cfda1 HM05-D4/request.txt
601a577b85a8cf1887970ea18a8657a75ee041b45f6f1452f17ef4952d827155 HM05-D4/self.md
b008fb5ea01abefdd52110ed1f6aa1f8b11ee315fc22709e1c28fecf05e2a454 HM05-D4/mcp/request-01-deepseek.md
   2026-12-26 12:59:06 UTC -> 2026-12-26 13:00:17 UTC returned 71edcc48092beb28ea693c4a737dbe44dd82a8924dfe46cc2a673349768047cf
a868477730e8c96e2f3dcdecad0a502154f71518a69bf26838d87482a24b2129 HM05-D4/mcp/request-01-kimi.md
   2026-12-26 12:59:06 UTC -> 2026-12-26 13:03:58 UTC returned 71edcc48092beb28ea693c4a737dbe44dd82a8924dfe46cc2a673349768047cf
bd1d17f1323c178f87f3b17e237dfcbc7247ea47cfdea37570cff90ae33563ad HM05-I2/request.txt
3d4343b5ac0cacf173841fcd8d9ee7f5c3a63d2d87d649a542aeee10cca11046 HM05-I2/self.md
f98eb3b7648090ecf138e5ca76770683a03bf08c017ac46c3ef88e7923bff735 HM05-I2/mcp/request-01-deepseek.md
   2026-12-26 13:19:08 UTC -> 2026-12-26 13:23:28 UTC returned 7e3a5dcaa5d3afd761318c4bfeb300b7b9c9103cec759b5902333a8e3ad04130
bf34173170e9af192cc53022dfee29aab744f7e32c7862ab73c3f2bed02da8de HM05-I2/mcp/request-01-kimi.md
   2026-12-26 13:19:08 UTC -> 2026-12-26 13:23:28 UTC returned 7e3a5dcaa5d3afd761318c4bfeb300b7b9c9103cec759b5902333a8e3ad04130
149731aadc21ca296ab6773c0085f3924040ae37989755f1b93bbdc6c3157e87 HM05-D5/request.txt
c09aca02b610d2857318a052af32daf9392a9c669c875d98d1715f4a9bc4695d HM05-D5/self.md
9f69a825b4c5b41b94a0cc04397703d206d0a96cedabee39fce2f9952a04d1c7 HM05-D5/mcp/request-01-deepseek.md
   2026-12-26 13:35:06 UTC -> 2026-12-26 13:35:29 UTC error c3a1d851de34770762222d27b0f78bef2afd5ab74d06c590564af46af2ab28d9
671f951df77109dc2d3a433e04cbeafa2fd713322c09aff220873d91979d7a02 HM05-D5/mcp/request-01-kimi.md
   2026-12-26 13:35:06 UTC -> 2026-12-26 13:35:20 UTC error c3a1d851de34770762222d27b0f78bef2afd5ab74d06c590564af46af2ab28d9
470437faddc317b37bf3457633f19398d5c6a5a121d117746e9933cae1eee28d HM05-D5/mcp/request-02-deepseek.md
   2026-12-26 13:50:49 UTC -> 2026-12-26 13:52:25 UTC returned c3a1d851de34770762222d27b0f78bef2afd5ab74d06c590564af46af2ab28d9
1b265df55c82b08508cd5bbd2ea1329d5f78bcdbbccdfcf80cc3312690e0e216 HM05-D5/mcp/request-02-kimi.md
   2026-12-26 13:50:49 UTC -> 2026-12-26 13:54:09 UTC returned c3a1d851de34770762222d27b0f78bef2afd5ab74d06c590564af46af2ab28d9
115f7a66bad49b62e1393a37869cc7edaae5709a9e645c3096298ca7e90b8ff4 HM05-I3/request.txt
d76fc0694e7ff677f4216b9729a48bbcb0b3b029e2c0eaecb1028869b411430f HM05-I3/self.md
74d36a0f913fa8d6cdfe106eb8780c718bd5fe640fd1475c134472542cce0fb8 HM05-I3/mcp/49-01-deepseek.md
   2026-12-26 14:05:25 UTC -> 2026-12-26 14:06:00 UTC returned f02a8c07431368114f196b798fe107ba2a8481de8a1a4ad51211e76bf15ed8f8
bad8bfd4e6b98bef9d442a2bdc8fa1e6a321b9c7faf4bfe6dcb9d99bc0f8fcb3 HM05-I3/mcp/49-01-kimi.md
   2026-12-26 14:05:25 UTC -> 2026-12-26 14:06:17 UTC returned f02a8c07431368114f196b798fe107ba2a8481de8a1a4ad51211e76bf15ed8f8
a66e2f058e2968680741e9299e76faa4859cc16e0f471c3c73bc3d7c41fa2703 HM05-I3/mcp/request-01-deepseek.md
   2026-12-26 13:56:45 UTC -> 2026-12-26 14:01:07 UTC returned 0a0ed25ca851d9f23bb49b2c5ee18ed82c7d12b1087b001718095ce4b0d22b64
6b82944c55aac64e9f9c5b63e4feb092db6b4f4cbf3d73cd497cdb4937a6059b HM05-I3/mcp/request-01-kimi.md
   2026-12-26 13:56:45 UTC -> 2026-12-26 14:01:07 UTC returned 0a0ed25ca851d9f23bb49b2c5ee18ed82c7d12b1087b001718095ce4b0d22b64
```

独立 Codex 补审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
dc86bb292a75bd50b0042e1c5228b4cb45dc970a4f90e3e793cb2a477bdfcdf5  HM05-D4/independent-a.md
7572d090b500bbe480e7154ddde4c28d8da8ad255b94c82d08c3dd3567d7c8f8  HM05-D4/independent-b.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
e57d8a671810408d14d6a795a03ad461237bac8f3b9191479facc15db072b623  HM05-D4/design-a.md
6501db474a9a39eb4c575cf9cc8561be338a4e61526dbaa8855580eebf8cf884  HM05-D4/design-b.md
```

独立 Codex 实施评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
2c58dc2d478b29803e9105054c62e75a653d8c6659c2d08ac202a5b36770f28c  HM05-I2/implementation-a.md
086d0e69542271c338d3bac87675636f59c2e4dd1d6c3e4bfc7175670fd51732  HM05-I2/implementation-b.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
0f76b39c06f19e03202dc883af4623f11da8000ffa887da7ad5c4cb08346f405  HM05-D5/design-a.md
51ec8fa9cd2589855467d9c43c32726ef6ffbe176a92028f866755b98a046dc8  HM05-D5/design-b.md
```

独立 Codex 实施评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
1146297cb3ea7d1af70e7012d3fddf5d3d4f2c54c4da8af488fcd77f644afd9a  HM05-I3/implementation-a.md
d9a9d4bd039017fe467efb51bab2a214bd9a43db034a20d8bf7bc043b477bd94  HM05-I3/implementation-b.md
```

Kimi 在 2026-12-26 14:09:27–14:10:17 UTC 对自己的原评和补证给出 1–49 的明确合并通过结论。条件为原件未变、同一工程输入已核实、三步连续执行成功。检查原件摘要、110 项输入、连续日志及退出状态均符合。见 HM05-I3/mcp/closure-01-kimi.md（e17a995a5cb292f4ea8865711edf7b9bb80295a5cd1d63f473a3f8ccf5279fc3），请求 c01e38cc3bf0c97066ec0b5bfef80889b30659c809216e29249e31feff5548e4。

## HM05-D6、D7 · 保管与交接的设计补证

[QA02 B2.2](../system/build-isolation.md) 重开独立原型的构建归属。D6 的 95 项输入在空目录构建，实际库和三份程序逐件核对摘要与路径。5+15 项通过，示例核实两次本地准备，三种错误消费拒绝编译。提前释放原会话的反例使用同一库、另一个新测试目标，断言预期 Busy 却能打开。仅认可心跳增长，未实测具体时限。

**D6 未通过。** 作者与 A 限定通过，B 否决。两人均发现第 8 件背景 runtime.rs 与第 42 件第 71 行输入摘要不同，采纳 B 对缺失原文的意见，撤回作者对材料完整性的判断。比对 97982656f 的父提交 68cf79934，确认 SDK 使用旧版遍历调用历史，第 8 件则已调用新 Session 方法。未经对照不得推断两者等价。

**D7 保留 50 份原件并补入 51–53。** 增补实际源码、整份路径差异及适用范围。仅补材料，无源码或运行条件变化，不重复构建。作者和新派的独立 A、B 确认 start_recorded、采样绑定与取消路径一致。差异位于回复后写 Assistant 前，旧版有读取历史失败分支，未证明两种去重、错误和成本相同。仅通过 HG1–3 在该 SDK、单次任务、受信宿主下的设计补证。受[送审限制](../../STATUS.md#r2-恢复位置)，两卷均未发 DeepSeek 和 Kimi，设计仍未通过，现行主仓和 HA01 组合另验。

另存 HM05-I4 独立复现实验，不作为实施轮签署。核对 HM05-I3 原 SDK 的 110 份上下文、2 个入口及锁共 113 项，另建目标，记录 4 个新产物及实际执行。6+20 项通过，包含主动注入的追加后 panic。示例明确区分本地准备和外部送达。24 MiB 正常与取消两次观察分别为 125 和 132 次心跳，仅为本机样本。D7 的心跳缺口不能由不同阶段的结果补签。设计未放行，暂不以此次实验推进实施评审。

```text
9949b3bf49f334a1fe3e888317db3698689f88eea3cfc793651b83b954805a3e  HM05-I4/context.sha256
e0137e89e4d14a52f064e7040c97f57905066070b7984510006c2a351ee3dcb3  HM05-I4/isolated.sha256
45f29a9a6494619afc00d12ff9f49ec411038dc71f41047a17dbef29d4b9f2d3  HM05-I4/replay.py
272d0914579e9e8f6cb65636750aabc686d5128ffd22123b61f52ea7b3ce37e2  HM05-I4/replay.log
```

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
578735bffd6962ce5594e7f78159ef1d7f1e571ee11f1924cbfdee86c69d8c08 HM05-D6/request.txt
6f45fa69309a3801ea9c845bf915bb31b7ec551d9b8622d1caff085b18cb978d HM05-D6/inputs.txt
d09a76b5c6e7d816411e17df47795720fc0ed6645d23e4339f1241de522c669e HM05-D6/self.md
2f19a59aca209538e839daa649b9cf39ca17e1016ee27313e71ad4ff10e50383 HM05-D6/design-a.md
a4f06f67b935ac1c8c5cce175fb3f33cb2cd611246c4055374eae185c55eae03 HM05-D6/design-b.md
f0d0ec8dc535860b0228010a1082e0eba8da2e6bd2f19de921d0b93fd1269d2e HM05-D7/request.txt
4b318fae3555950bb6362407e45f80772f461ff0d7a9dc7f04d2f6d1d4aa9d38 HM05-D7/inputs.txt
604bfd8fe444d83d2d9e7b256e147dec5812b551bf43a9e12299ca6179ed8f98 HM05-D7/self.md
2a70555a7e7353bac85ef368ca0358cad61f75d2f1289a18654f148019198425 HM05-D7/design-a.md
cd1ad870dd4ef0122ec9b709ff60900cc06b52631d35590411f7d880c52d72aa HM05-D7/design-b.md
```

### D7 同版设计补审

2026-12-27 UTC，核对原件、作者及 A、B 摘要与本页和 R2 归档一致。12 月 26 日 UTC，作者先于 16:22 记录意见，独立 design_a39 和 design_b39 分别于 16:23:23 与 16:23:42 开始。12 月 27 日另以新会话委派 hm05_d7_c161、hm05_d7_d161，均无候选开发参与或意见继承，静态逐项复核同一份 8,189 行原卷和全部 53 件。**五份均通过 HG1–3 在第 42 件固定 SDK 内的设计补证。** D6 保持未通过。I4 的独立实验没有替代实施评审。

- C1、D-L3。离线适配器和内存授权只支持受信原型。实际装配前由宿主核实意图、原路径、独立回执、崩溃对账及回收。inspect 不给续写权限。缺终局时保持未知，不自行重发。
- C2、D-L1。计数起点在通知前，不能据此计算某一次扫描的延迟。仅确认宿主可前进。并发放大或提出时限前，运行维护方须验证阻塞隔离、撤权等待、内存和实际回收时间。
- D-L2。错代拒绝已有 bind、追加及发送的断言。第 25 件显示先拒绝后观察，正式切换时由实施测试负责人补 observe 次数，避免顺序回归。
- C3、D-L4。第 51–53 件证明实际输入和背景差异，不能据此主张与主仓等价。汇合时须用当前 Session 与运行时验证重复工具、存储失败顺序、采样至发送、持有权移交和重开。隔离 SDK 中的公开入口尚不能证明最小下游安装。第 44、49 件限原目录和启用断言的受信环境。

```text
f5f13a10c11d36bd405560afc67663eaf2617b0647f4f445a2ae69509fb265a8  HM05-D7/design-c.md
58794a07b4900300a4e7e77500883c6c5e6909f76eee6c07597ebab280743568  HM05-D7/design-d.md
```
