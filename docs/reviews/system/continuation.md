# SYS.2–3 · 公共时序与记录归属复核

[基准与接入责任](../../baseline/system/continuation.md) · [协议](../../proposals/continuation.md) · [系统台账](r2.md)

A1 超时和 A2 通过都不结转。旧修复旅程在 SYS.1 保留并复跑。此处只评可执行的共同约束及后续接入责任，不提前认定 P02–08 已实现。首次使用 fetch_update 在本地 rustc 1.100.1 的严格警告模式下被拒，改用 try_update 后六组通过。后补不完整存储反例，并把执行意图和实际启动在名称上分开。独立编译库、外部测试与消费程序，均启用 -Dwarnings。

## SYS23-D1

基准 b6fd9596c。Codex 自评通过。固定输入去重与控制代次分离，拒绝旧授权、冲突和过期调用。恢复后须精确核对执行记录。独立检查和方法、版本、变更来源绑定。7 项测试及跨会话复核示例通过。模拟可信宿主和来源，实际并发、原生权限、重启和工作存储另验。

```text
任务 /root/sys23_d1_a
开始 UTC 2026-12-26T04:23:32Z
完成 UTC 2026-12-26T04:23:53Z
任务 /root/sys23_d1_b
UTC 开始 2026-12-26T04:23:46Z，完成 2026-12-26T04:24:05Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
ff741a2aac992458203db5f9bc4d3ffa4beba8153c059ebbe81ec4ce46344027  docs/proposals/continuation.md
fbbacc236799dfe271fb13c3b7417a101ee8dd7a6220f65dcbc138a1943b756d  request.txt
154a3e81d15946467cb5c790aadfba3f92c1277bc5a1fdc631376bb247fb2ca6  agent-a.md
0bdde625afbec0d5c5e6d1e070b8e60f4538be112edd29d02a60015c71519752  agent-b.md
47205612c509ec3f99dd81736ef43919b3c85b4caf3072d2be9a98b5dd9b9f95  results.txt
0d43a34148691b8f1b6129c55da704983330223ea19573d70d04c39e544e3cfa  prototype.rs
682e3207f82bf2f0a0d33e09bc41ce8d64114a23e387e4df31404bef6241415a  more.rs
f006ed7f90f0d793d399037b3be141c01e015d000ae621b13de6b322ecd99057  example.rs
47205612c509ec3f99dd81736ef43919b3c85b4caf3072d2be9a98b5dd9b9f95  module.log
68ddfebb466b82d6082729aecd93301d66a0de72f6d5a29f86fbf6103a38472c  failed.log
853f16427fa4c704584d4e86b52fd0e181123d08ef98a4dc2248421e3755123c  before.log
df85fca8cad5948710a2cc8b96cea7b4efede1151f7ef053f6cf7d897dc61452  negative.rs
```

D1 双方均未通过。稳定目标与方法仍可能对应多个工作。用 D1 代码在空的第二份工作记录导入第一份来源，本应拒绝却收到 Ok(true)，见 D2 的 negative.rs、red.log。采纳两方建议，在输入与 Work 引入独立 WorkId，按完整工作身份匹配 Fact，补异工作拒收且维持 Open、同工作跨会话成功以及更换工作后原输入冲突的用例。示例说明核实者是原执行方，区分输入 ID 与提交序号。

## SYS23-D2

基准 b6fd9596c。Codex 自评通过。同目标下不同工作不再共用验收，保留同工作跨会话核验。版本过期、权限撤回、意图和未知处置边界明确。8 项及独立示例通过。原生授权与持久化仍由后续包接入后复验。

```text
Codex agent `/root/sys23_d2_a`，基准 `b6fd9596c`
开始 UTC 2026-12-26T04:24:51Z
完成 UTC 2026-12-26T04:25:15Z
任务 /root/sys23_d2_b
开始 UTC 2026-12-26T04:24:55Z
完成 UTC 2026-12-26T04:25:13Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
6933680cd218f4e20091c9e93591c3b97db5d7f8841d00d43f3f04f5cf42a78c  docs/proposals/continuation.md
958b475e5da2f712256fcf9cddea96598213966da741bdd223755975460e9283  request.txt
9cce567b448033a3aa72f745cd658c8f81346104972a88ce2ae43b9d6de60690  agent-a.md
9f95b6608cba4609ef9d9ac9a1c3d518879fae40e14ba17a935917bb977e9739  agent-b.md
fd6e839a96c1ad1b3c7a23546ea2bb2adec1bf7ccfb7a460afc6d0d45e5007fd  results.txt
e22ec2f6dc527391ddae86417de48c34c5e487c5fe26e5eef91b5a30039e9c7d  prototype.rs
6a49bd338564d9a4b0a033e6a281efac28eff83df374417fdfacb626885ab7f3  more.rs
048fb69848b11a94eac8d5845fcab430cfaed12b4a5a786c706e5ce8553a3f56  example.rs
bf4b481011f9475d65be2558bc2a9c07c1c669477a907a2b4e730563ce24e9cf  module.log
57870774ccdff5d6c57256311b16add7758dac852b740d66ab84252d1cbd5787  negative.rs
0ba72d6b126a960ee934d09511233ec30f36947bafa5a5e706761e9b23718eac  red.log
```

D2 三方通过。采纳 A、B 的逆序输入 ID 及早期参与者不得独立复核的测试建议。按 A 建议为不完整预览加入 history_complete，并验证即便阶段 Ready 也不可取得控制权。按 B 建议记录意图已确认但尚未启动时的换端义务，说明旧版用户放弃不能解除当前协议未知状态。该节点交付系统可执行规范，不能代替真实各包接入。

## SYS23-I1

基准 b6fd9596c。Codex 自评通过。公开的参考库与外部测试独立编译，严格警告、10 项测试及示例通过。按原始工作和来源身份重建，先核实再采样。文档列明预览完整性、旧动作局限、控制权与执行方分工。实际存储、撤权和进程清理仍归 P03 等后续消费者。

```text
任务 /root/sys23_i1_a
UTC 开始 2026-12-26T04:26:18Z
UTC 完成 2026-12-26T04:26:37Z
任务 /root/sys23_i1_b
开始时间 2026-12-26T04:26:23Z（UTC）
完成时间 2026-12-26T04:26:48Z（UTC）
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
6933680cd218f4e20091c9e93591c3b97db5d7f8841d00d43f3f04f5cf42a78c  docs/proposals/continuation.md
98d0c714e844e775d57fc974352cabe4f1eda5fb85f8dec79d090eac5922d2d5  prototypes/continuation/lib.rs
b38ec9852f53feb45ccdb502ac79c04e081c6516c57f6a861ba0ca715c8d0ffc  prototypes/continuation/contract.rs
048fb69848b11a94eac8d5845fcab430cfaed12b4a5a786c706e5ce8553a3f56  prototypes/continuation/example.rs
27f9a7aa36c5fd3e9329038205376e34aa5f0fe4b41936d955225c7b2d7752e5  prototypes/continuation/README.md
69f3d95d895b62f5f7f20cda04b02c0c20d0ad9d762a01091b4bdb4df44cafd0  docs/design/03-continuation.md
4832788bc03af8c8f55eb1ebeb514794caa66d65d7eac0e882d9175f68579a52  prototypes/continuation/check.sh
83219c824999c18326140e2e03cb57ae98dac0942dc0eef7395186c454c5a23a  request.txt
db71d8edff8801b134b885856c384991a06bfae892068c80e65b60bccac639b6  agent-a.md
1e244388f1615a3604aa838f4bc04819bbe5b70a3a7386a0a250acf168cb3abc  agent-b.md
f4958c97df501bfcff9c3685e98ee2b5c930d584ccfa471d610c3a23418c7306  results.txt
0207ef251b5b8e53015d278d7eda73c538dedb945926f872ff66ca2df263ed26  module.log
```

I1 三方通过。A、B 均建议补充同分支新来源逆序到达的反例，已核对拒绝后保留原判断。按 A 建议说明示例的核实与交接顺序由调用方保证。采纳 B 的原契约更正及 P05 重建义务，确保不能以旧前缀认定当前交付。P03 的执行准入与撤权复验维持原计划。

## SYS23-I2

基准 d7008bb41。Codex 自评通过。协议已明确用户放弃不能解除未知状态，可信调用方负责核实到交接的顺序，来源完整性仍需真实存储验证。新增分支内未见的旧序号拒绝且不冲掉现有结果。严格警告、11 项契约和示例通过。

```text
任务 /root/sys23_i2_a
UTC 开始 2026-12-26T04:27:23Z
UTC 完成 2026-12-26T04:27:45Z
任务 /root/sys23_i2_b
开始 UTC 2026-12-26T04:27:28Z
完成 UTC 2026-12-26T04:27:47Z
1e770534f5f8e1271aae004bb2e6a7da037cb61c84a587e4634a28ccd73bec7b  docs/baseline/system/continuation.md
6933680cd218f4e20091c9e93591c3b97db5d7f8841d00d43f3f04f5cf42a78c  docs/proposals/continuation.md
98d0c714e844e775d57fc974352cabe4f1eda5fb85f8dec79d090eac5922d2d5  prototypes/continuation/lib.rs
baf939f964296f6b0c3007478f5ea76d2d66b49093a74004d7cf0d41ff8410cb  prototypes/continuation/contract.rs
048fb69848b11a94eac8d5845fcab430cfaed12b4a5a786c706e5ce8553a3f56  prototypes/continuation/example.rs
0df0af2fb0b3dd6abce99624eccc4362b598a897a177320d6cda1b4ea84bc8cb  prototypes/continuation/README.md
69f3d95d895b62f5f7f20cda04b02c0c20d0ad9d762a01091b4bdb4df44cafd0  docs/design/03-continuation.md
4832788bc03af8c8f55eb1ebeb514794caa66d65d7eac0e882d9175f68579a52  prototypes/continuation/check.sh
a1cec0db30219ca731b6b2e10b6aa9fa0c92b1103c4e2cb39acdbff7b735bafa  docs/design/01-system.md
0d25e75b2513cdb8c1f6a4dd8beb91f0ba7b09cde9ae1bdd21fa74c1a6642340  request.txt
9382163b77b8bf2edd09ac5b99be6839a22f0bad7033dad40161f239b8a7a710  agent-a.md
19d4b6497ea04234c0f346592bf7d08a305cbe959dc767812476f7bb645cf2a6  agent-b.md
6b6dc0da16dfdf215c96016dae314cc48a3e2e5bff84288ddceae19a5116ed60  results.txt
c9f3a9cd873b9ac315da545da1237a8cd5d181aabe7d611be3d929ae24281674  module.log
```

I2 三方通过。A、B 认可输入、身份、角色与验收的分工。按 A 建议复验原写者在两个新会话均无法提交，按 B 建议复验停止期间重开须转 Unknown 并由原执行方核实。对同一实现额外编译运行两项外部测试均通过。执行方身份信任前提见协议及示例中的原执行者说明，实际接入仍由 P03 验证。附 SYS23-I2 复验文件摘要。

```text
5e35ba07b1db762fbd471c8d178ef8b7205434839e140cec9b83b5292a871aae  more.rs
704b1e5228f9f142484ea60f5dfa1c22698b0bfe5f1d9a4fccbd315adae6b6b3  extra-check.log
```
