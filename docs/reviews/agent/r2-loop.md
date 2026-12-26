# AG01-R2 · 重审唯一循环

[能力与差距](../../baseline/agent/r2-loop.md) · [设计](../../proposals/agent-cancel.md) · [历史对象](01-loop.md)

在只含 ai 与 agent 的独立工程中复验 8cbda4bba。旧 10 项和示例通过。新增三项在旧版分别出现提前取消仍发送、在途取消超时、预览撤回却返回 Complete，见 red.log。局部原型修正后 13 项通过。随后加上角色隔离、工具提交和结果未知的反例。生成的临时 lib.rs 模块顺序首次格式检查失败，按 rustfmt 修正后重跑。未据此改动产品导出。

## AG01-D1

基准 8cbda4bba。Codex 自评通过。调用前可拒绝，模型等待期间联动取消且等待收尾，提交后只由运行信号控制工具，存储错误和未知结果优先。保持会话级原子去重由宿主负责。隔离工程严格 Clippy、16 项测试和两个示例通过。

```text
任务 /root/ag01_d1_a
开始 2026-12-26 04:31:06 UTC
完成 2026-12-26 04:31:26 UTC
任务 /root/ag01_d1_b
UTC 开始 2026-12-26T04:31:11Z，完成 2026-12-26T04:31:31Z
fd31d534bd7ad34d21a877137b27b35d789192643058b6c1142a2210b7df77d2  docs/baseline/agent/r2-loop.md
70e2f8cda939c77d7b1e4d819ba3cc8d8ea1ce7954e6a38d099003df3e02b172  docs/proposals/agent-cancel.md
72a0426562eb9ecff27722194a67d8c4935bea597b33d311f2901702dbc320e5  request.txt
d2e0fa3f675c1034f3e652bbda225bee8c23796ee3f49a408fa400ec2b361a08  agent-a.md
e43370cf39dff71cda7b84d2f6889acbf5c56d041c703154a82b4c2152b0d2f3  agent-b.md
41867e8fcd1a586378aece6bae58b6711c6520fb1d442d808627934511e57e54  results.txt
9e17feb8b763db43cf9e9d1fb0cbe980d6687ff7fb087f0bd3849e0b5c0da209  prototype.rs
44b0838b181be9eb962019868645676b125c5c90c2de74bf7ed79e530ada135d  example.rs
12d3e45928a6c6ce02a43d39b03428281c0c7e3519cb5242af212e9973b36c95  more.rs
a0e34abee6f04672ab3ff02ee57aa5443218754d29835ca9d468b0d47d921ca6  patch.diff
41867e8fcd1a586378aece6bae58b6711c6520fb1d442d808627934511e57e54  module.log
436fc11670ca9c8eae185c240f6acafb7e3867bdb39110064cd01094f522d4a3  isolated.sha256
502ea437132ee4fb0d6b12235987a51c8551a8e6a0e754bac02fb4c64c35e03a  fixture.lock
1773dadacc4d5a684e2770be40284844083c3da9a901f32106440dcca6ae6731  fixture.toml
157dc85eec59afdb8202cfb6634c2fbafc2ad96024bf2ce0128768de3ee37e33  before.log
b32575a85029265e9d5166b7a3fdefa65ddd9e19c30c722dbe9077778bd683df  failed.log
ca7bd7f0bd6d243e29214dcfd23520499493733bf70d3bc9efcfaff59d7aa7be  red.log
4bcecd5cba3766bd7414df4fc4476c289b984d275d743a920f639086beb681da  extra-check.log
```

设计 D1 三方通过。A 与 B 均认可两个信号的作用域、整批预算、工具处置和现有 Harness 兼容性。采纳两方建议，在扫描历史后、计次前再检查全程信号，补零轮预取消、复用已取消请求及超预算不提交的断言。同步更正旧的单一信号说明。另复查 AI 确认错误与随后取消的优先级。

## AG01-I1

基准 8cbda4bba。Codex 自评通过。工具与请求作用域不互相泄漏，保留真实模型失败、提交错误和未知工具结果。共用既有接口和 AI 协作取消，没有独立转发任务。两套工程各 23 项，含测试作者独立补充的四项并发与部分结果反例（隔离工程另重复十轮）。运行两个离线示例，治理与会话 21 项通过。尚未验证持久队列和活进程撤权。

```text
Codex 任务 /root/ag01_i1_a · 基准 8cbda4bba
UTC 开始 2026-12-26T04:35:47Z，完成 2026-12-26T04:36:09Z
任务 /root/ag01_i1_b
UTC 开始 2026-12-26T04:36:22Z
UTC 完成 2026-12-26T04:36:43Z
fd31d534bd7ad34d21a877137b27b35d789192643058b6c1142a2210b7df77d2  docs/baseline/agent/r2-loop.md
70e2f8cda939c77d7b1e4d819ba3cc8d8ea1ce7954e6a38d099003df3e02b172  docs/proposals/agent-cancel.md
2e99d124aa696d85fa8fc354e8286ca3249ad1864321038ba88ea615ba659b6e  src/agent/mod.rs
1d08f3622cee816aa3138e69c50ee0b07fed3d5daff7f1ec527fbcf5fd1473cc  src/agent/drive.rs
0d0532a10605fccee97de5e701ed62a0f7ff9718133b63cd0a76e07c9241db00  tests/agent.rs
7abfa2eccecb670a4af79a4b9e36bcca78b44912e160733b7c3f9c2a0050abeb  examples/agent.rs
84981d5693b06402754f3d85dfec3ed4bb01c26218a056a918e12e03cb17a969  tests/agent_cancel.rs
44b0838b181be9eb962019868645676b125c5c90c2de74bf7ed79e530ada135d  examples/agent_cancel.rs
8a68c7362d29ae70a1f64028e11a903da67e25b0d1d308df716cfef10b8310cd  tests/agent_boundaries.rs
40396e9238fc8184ad1b333b2ae11fd332dc1a9ac929982b0109d07099a5c9ce  docs/design/agent/01-loop.md
d50b32e559a3bada5cef0c79bf2a5bdd91a2c3ba68d18825af6d2ccfd5746eab  docs/design/agent/02-cancellation.md
93be381eb0db02a232867119d97e71a9624c78f7de52f1ba00c093b3a4d19730  docs/design/agent/README.md
f53738341f0bfa6f43d8b1172723f737c4be05f58f2949143c1f0b5bebb807f2  request.txt
7019b5d6e01678f4318af3457dbbcc7bf36505f228780fd767593895f15987b5  agent-a.md
dfc2f5f3f9c2bb99192694bbfa7abac74981ff1ad4ad309e56bba3456ff6a94b  agent-b.md
e57d2040684b2784394b3941d323c655d6ca0ebf5bf464632031715e3abe9ea9  results.txt
e130845e2b2e31b5464ebdd6bbb0e5f1900afb8952cc8d0bdce68434cb5f08ee  module.log
27ae98d583defed162f1f2fa97029cc5e4ec4ce6e75359bb635584f0cb760ec5  ai-only.log
70247fcec7a04226afd0066ebae5a1c9f7f9a6a01bf30b568eff62a04fca1285  red.log
84981d5693b06402754f3d85dfec3ed4bb01c26218a056a918e12e03cb17a969  negative.rs
96d2162eec0b45ce6187f54db7a762ff1e96e9bead1992a3be1d39d987cdf371  integration.log
8a68c7362d29ae70a1f64028e11a903da67e25b0d1d308df716cfef10b8310cd  more.rs
812aaac205fde433dd796383851385997532ae2434829ee8830b7571921da2b9  extra-check.log
aeb77bb7fb78ea54cf95e7992ef0389ce20f2fb759eea50dbd9d23e6052cb106  more.log
a0be9b53dc8bda2ef149ca6cc1aedc0a0465fc2ea811c67e170f8496f3e887a9  isolated.sha256
```

实现 I1 三方通过。A 和 B 核对了两种取消来源、整批提交、失败优先级、两份示例和独立测试。采纳两方的跨轮工具余量及 A 的重试计次建议，在 AG02 用有队列的多轮宿主复验。P03 另测持久历史裁剪后的去重及宿主撤回入口，当前 Driver 仅支持整轮取消。按 A、B 建议更正示例说明与查询名称，仅改文字。额外四项黑盒回归已纳入 tests/agent_boundaries.rs。日志摘要在去除临时路径后计算。实现验证使用 cargo fmt、针对性严格 Clippy、cargo test 的 agent、agent_cancel、agent_boundaries、governance、session 目标以及两个 cargo run 示例。评审方未自行重跑。
