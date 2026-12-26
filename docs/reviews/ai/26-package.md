# AI26 · SDK 整包联合复核

[基线与旧对象去向](../../baseline/ai/package.md) · [设计](../../proposals/ai-package.md) · [各节点结论](README.md)

基准 e4df584e1。AI26-D1/fixture.py 将前 81 个送审目录中现存的 321 个请求、验证结果和回复文件与对应节点记录的 SHA-256 比对，全部命中，见 loader.txt。此为材料一致性检查，不能把重试、中断和否决合并成一次通过。AI10 增量分片、AI12 重试、AI16 按用户要求改用两位独立 agent 的原始尝试按相应节点保留。已核对三份旧送审清单与现有入口。权责未交接给上层的能力继续开放。

## 原型实跑

第一版独立清单漏带默认值所需 data/route.json，编译在测试和示例处失败。保留 ai-only.sh 与 failed.log。补齐三份数据后另建空目录。最初 sdk 消费测试未声明支持 AssistantText，返回 Unsupported，见 negative.rs 和 extra-check.log。新测试保留此错误分支，明确声明支持的适配器才接受摘录，验证实际收到的只有正文与后续输入。extra-check2.log 为仅复验 SDK、请求头和示例的结果。初验不代替干净构建。AI25 的公开测试帮助函数也已按提供商和端点精确选择。

## 设计 D1

基准 e4df584e1，Codex 自评通过。旧 AI01–03 的目录、调用和适配器已对应现行公开接口。消费者能冻结原调用、拒绝切换并在显式许可时仅转交正文。独立清单按当前主工程依赖声明生成，179 个包的版本及校验值均来自原锁的 268 个包，需随清单格式演进维护。全新目标目录逐一运行 27 个示例，live 不带参数。不把模拟发送当作账号鉴权、上层接管或真实服务验证。隔离工程严格 Clippy、320 项及 sdk 示例通过。

```text
任务 /root/ai26_d1_a
UTC 开始 2026-12-26T04:09:40Z
UTC 完成 2026-12-26T04:10:14Z
任务名 /root/ai26_d1_b
开始时间 2026-12-26 04:09:43 UTC
完成时间 2026-12-26 04:10:14 UTC
f37ed5c8b7205e947380099e2e8dba156f9ca3c1b1d2ba6c1968ddfebf3485d7  docs/baseline/ai/package.md
dff6445c48e6dc1f9286d27259030f99b02d0b7bce98815ab07e290cf92631de  docs/proposals/ai-package.md
f9c55edf5352155f762936cd601bf28ec190975d18ab81a4c06e8d48578ded6d  request.txt
5378d6d7a3c34d04393819040b2a545e7dabe44cf3745d04c1a872914d465e32  agent-a.md
5c7728b89e01c13d811768f929a134f9df9bd21289ec8bea9fb51c4f3e5db317  agent-b.md
84ce37c90d1fcab5306f4c0a87e49f7ac0d7c87c913bce69011afa3b2a4fb434  results.txt
614b29214eaea3910ab8ff44b10d1664f3a9337c0f2c8fda0d3c2d61b01d67a3  patch.diff
868137ff3374c06f917d3a56cf53417fb57157d6724fb73907cae3a8825a9274  isolated.sha256
580216461db72f4bd1b8cb3c087c46abbe99b154ff87d22306878d0ff861d17a  prototype.rs
d2f3c3ccbb31461eb426d6444e123f68feffc6951158d741f89f9fb8dbf0147c  example.rs
dff6445c48e6dc1f9286d27259030f99b02d0b7bce98815ab07e290cf92631de  proposal.md
7796abd1ab2f8e4152877ceeadd4d54425925df6c5a36e35ecedf5f7e78f4286  ai-only.sh
84ce37c90d1fcab5306f4c0a87e49f7ac0d7c87c913bce69011afa3b2a4fb434  ai-only.log
399afbc941ad8c73fbb6e42c1c0656721959a860dadb35dd2cd00dde90198c0e  extra-check.log
9e1bbd15f01ea1789ec73343b0d14fc9047c8000d02250908035cadfe5b73392  extra-check2.log
2736cadef0f9e7465342abd725dc579d8c8129f1bfcca03940b64c471403267e  intermediate.log
460ef7e97e1eda019bc9e1b410b86a84443386b497794d58c5c98898150624ab  failed.log
8c272f6cccbc41c17aaa05a192f5fa1caa175f6c84cd08c166494e2841c5674a  negative.rs
73197ac4c1b612f90db1aadedc5d85886da74421d6a6af0eb972b01cf28beb9f  inputs.log
6c140c5d2b03bf1142042febb551a8afe65e3d9e6bee12ddbba633bd1ea59248  fixture.py
1773dadacc4d5a684e2770be40284844083c3da9a901f32106440dcca6ae6731  fixture.toml
502ea437132ee4fb0d6b12235987a51c8551a8e6a0e754bac02fb4c64c35e03a  fixture.lock
bdd7358cdc2ed310c5f4a3cdc9ce81f050c4b33ad96a19daa68edcbc25524836  loader.txt
```

设计 D1 三方通过。A 和 B 分别核对 125 项单测、195 项集成测试和 27 个示例入口，认可三元组与完整绑定的区别、拒绝项目覆盖及摘录授权边界。采纳双方建议，正式脚本在离线解析后检查临时锁文件所有包的名称、版本、来源和校验值。补验缺少 sdk 目标及校验值变化均返回 1，前者在相对临时路径下也能清空生成目录。记录在实现轮的 ai-only.sh 与 inputs.log。按 A 建议标明示例来源检查仅适用于固定数据，按 B 建议写明 Linux 编译环境与 live 的无参数行为。

## 实现 I1

基准 e4df584e1。Codex 自评通过。主工程和临时库均通过同一组 320 项，每个工程分别运行 27 个示例入口。先核对原始锁再冻结测试，演练缺目标、校验值漂移及清理，拒绝分支均未发送。公开指南解释权限和重试语义。完整工作区 cargo test --frozen --workspace 398 项通过，含其他模块回归，不作产品交付证据。格式、严格 Clippy、320 项针对性测试及示例通过。

```text
任务 /root/ai26_i1_a
UTC 开始 2026-12-26T04:12:54Z
UTC 完成 2026-12-26T04:13:25Z
任务 /root/ai26_i1_b
UTC 开始 2026-12-26T04:12:58Z
UTC 完成 2026-12-26T04:13:28Z
b8ed7f0f2abef72b396b26d561616e6366ae8af9d23e12409deceac2950f5217  scripts/check-ai.sh
37a006057a99da4febf79c5bf7465a5db6a5732d2af27f044b369843cedaeeea  tests/request_headers.rs
580216461db72f4bd1b8cb3c087c46abbe99b154ff87d22306878d0ff861d17a  tests/sdk.rs
d2f3c3ccbb31461eb426d6444e123f68feffc6951158d741f89f9fb8dbf0147c  examples/sdk.rs
f37ed5c8b7205e947380099e2e8dba156f9ca3c1b1d2ba6c1968ddfebf3485d7  docs/baseline/ai/package.md
dff6445c48e6dc1f9286d27259030f99b02d0b7bce98815ab07e290cf92631de  docs/proposals/ai-package.md
1b3cac274fb4b205f67e7456cbca345b98469b79c0bfa651daa4a979013e57f9  docs/design/ai/26-package.md
b94fbdf343f0d1aaf657215e2912aabee0d31b75f894730f429803300bec2dd9  docs/design/ai/README.md
89880f05590fb589d033bb8eaa996934201373cdf70283cb3f9ec0acc87cf97f  docs/design/ai/03-transport.md
7563d2577ade47b5a047d4ef1d9799be53cfcab668137a4cca938c735e090a97  docs/design/ai/02-invocation.md
ac05f19b25cc37d9f646a05b009151e8a5e41b4f8efb55984d611a7f12d7bfde  request.txt
ea9fa33d4baec12f69b41d7bdc0179c4ea633a9a87ca56b079ae95ec24d2c349  agent-a.md
76e8aa5d8cd40ffebb6cbf33753e134750b86e24150f093231c96538f3de8bae  agent-b.md
e43f06c2bbd4eb8389745edf38843d88775ec29f22e39a3981900ba072aba5e4  results.txt
4ebcfec5e7aee8532836eb54eeb0fa7db560ed3df93f059d2f640aa49f7fde11  patch.diff
d9cc878b52be51ea890c26745473421a56994b70245cec4d06064690b9c6c39e  module.log
e8da819fef56f921b58af5e6cc6fca43f07ca4ff75b9764cf25b26a97c1a57a3  ai-only.log
9ae77cf322498fec2618689d574e239f3635a509bbc8098a56d1e2edbfb70c7f  integration.log
344a67dc666808eb055acdd61f7146b62ddaad2199fa3abc3a9e7b45423737f4  inputs.log
2dbbad2a06e02ec5823d99d8f212222680782fcbe577de9037c9b0ef3425f64e  ai-only.sh
```

实现 I1 三方通过，无阻断。A 和 B 认可 SDK 使用路径、权限边界及反例。两方都指出空 Part 虽没有可见内容也阻止重试，已按 runtime 的 count 和 deadlines 测试澄清。采纳 A 建议，先执行离线元数据解析并比对锁，再冻结编译，避免临时锁漂移时先执行构建脚本。送 I2 复核。

I2 最初在离线环境解析所有平台的元数据，因缺少非本机的 bumpalo 包失败，见 failed.log。指定 rustc 报告的宿主平台后，以原缓存和全新目录复跑。主工程路径和所有 Rust 源码不变，复用 I1 主工程与工作区日志，保留相同摘要。复跑缺目标和变更校验值两个反例。

## 实现 I2

基准 e4df584e1。Codex 自评通过。离线解析后先核对 179 个包，再进行冻结构建及 27 个示例复跑，失败和成功路径均清理完成。已确认空块重放反例和文档一致，拒绝旧绑定、交接公开摘录及目标未授权的界限清晰。主工程回归沿用 I1，独立工程本轮实测。格式、严格 Clippy、320 项针对性测试及示例通过。

```text
任务 /root/ai26_i2_a
开始 2026-12-26 04:16:24 UTC
完成 2026-12-26 04:16:50 UTC
任务 /root/ai26_i2_b
开始 2026-12-26 04:16:28 UTC
完成 2026-12-26 04:16:57 UTC
5485e33c31af3ed4a14ab20ef7d7a65117b41b98a64bec6f14ff543e5e795171  scripts/check-ai.sh
37a006057a99da4febf79c5bf7465a5db6a5732d2af27f044b369843cedaeeea  tests/request_headers.rs
580216461db72f4bd1b8cb3c087c46abbe99b154ff87d22306878d0ff861d17a  tests/sdk.rs
d2f3c3ccbb31461eb426d6444e123f68feffc6951158d741f89f9fb8dbf0147c  examples/sdk.rs
f37ed5c8b7205e947380099e2e8dba156f9ca3c1b1d2ba6c1968ddfebf3485d7  docs/baseline/ai/package.md
dff6445c48e6dc1f9286d27259030f99b02d0b7bce98815ab07e290cf92631de  docs/proposals/ai-package.md
1b3cac274fb4b205f67e7456cbca345b98469b79c0bfa651daa4a979013e57f9  docs/design/ai/26-package.md
b94fbdf343f0d1aaf657215e2912aabee0d31b75f894730f429803300bec2dd9  docs/design/ai/README.md
89880f05590fb589d033bb8eaa996934201373cdf70283cb3f9ec0acc87cf97f  docs/design/ai/03-transport.md
70b0c26f2f65b8db6762253e2f18a677d86a0cddf66572a5461dc479bdd377e8  docs/design/ai/02-invocation.md
9794d66e0c207f08973de60bb39905455157467a13d6235cdc8e16bca3dfa15d  request.txt
0eab4a63fef0464acb9aff48cd1e05b8f9396da6fe7955987a4288f5b9932ebc  agent-a.md
c0296e8902414689129009e62d0702b349841b0b672f7a687944c9f91cf5f022  agent-b.md
c328db3646744ee87ede56cb8944fcb664db1d7402e4e42d5292c212c79dea8c  results.txt
3557b34766045acb662d592d4cfeee9047640e18ee1ea8519a70068ebb3f7415  patch.diff
d9cc878b52be51ea890c26745473421a56994b70245cec4d06064690b9c6c39e  module.log
81bba60d62001461851a6244152950a926c5a1bc416f890149ad8f8b85bfc3ef  ai-only.log
9ae77cf322498fec2618689d574e239f3635a509bbc8098a56d1e2edbfb70c7f  integration.log
aec241217403ad3bdc59539ac799910d06201b2f3ed5b15c9a0ebd91d1d278d5  inputs.log
2dbbad2a06e02ec5823d99d8f212222680782fcbe577de9037c9b0ef3425f64e  ai-only.sh
ed89047c33b4adc5c495026284dd981358a8fdd46e484adc326d741263cb22e7  failed.log
```

I2 三方通过，无阻断。A 建议直接核对新旧地址，避免替换失效时仅来源变化也能通过。采纳并复跑 sdk。按双方建议澄清 AI02 默认选择内置 HTTP 且可能产生费用。B 建议由 CI 持续验证独立工程，纳入 P09.1 工程检查，不在本次更换工作流。I3 只新增两条公开断言并澄清文档，无产品代码和脚本变动。保留 I2 的整包日志并单独附本轮增量结果。

## 实现 I3

基准 e4df584e1。Codex 自评通过。现有断言已明确验证两个地址。调用者可以在最初接触默认适配器时就识别真实发送和费用风险。本次格式、严格 Clippy、sdk 测试和示例通过，不将重复执行累加计数。

```text
任务 /root/ai26_i3_a
开始 UTC 2026-12-26T04:17:37Z
完成 UTC 2026-12-26T04:18:09Z
Codex agent `/root/ai26_i3_b`，基准 `e4df584e1`
UTC 开始 2026-12-26T04:17:43Z
UTC 完成 2026-12-26T04:18:15Z
5485e33c31af3ed4a14ab20ef7d7a65117b41b98a64bec6f14ff543e5e795171  scripts/check-ai.sh
37a006057a99da4febf79c5bf7465a5db6a5732d2af27f044b369843cedaeeea  tests/request_headers.rs
c7e36324aef8941d669ac2708c375733f9845ecf1304411c38f8d5f7ca508005  tests/sdk.rs
d2f3c3ccbb31461eb426d6444e123f68feffc6951158d741f89f9fb8dbf0147c  examples/sdk.rs
f37ed5c8b7205e947380099e2e8dba156f9ca3c1b1d2ba6c1968ddfebf3485d7  docs/baseline/ai/package.md
dff6445c48e6dc1f9286d27259030f99b02d0b7bce98815ab07e290cf92631de  docs/proposals/ai-package.md
1b3cac274fb4b205f67e7456cbca345b98469b79c0bfa651daa4a979013e57f9  docs/design/ai/26-package.md
b94fbdf343f0d1aaf657215e2912aabee0d31b75f894730f429803300bec2dd9  docs/design/ai/README.md
89880f05590fb589d033bb8eaa996934201373cdf70283cb3f9ec0acc87cf97f  docs/design/ai/03-transport.md
f06db252ccef96cc18c8505a3930536789e8a63d674f207ca83d8ed03fd7420b  docs/design/ai/02-invocation.md
bc6e748f75dd9cb35b6b3ac791a8120daea7f509089a83ebef76bb1775e90871  request.txt
d555ee7f9beda2bedec0f62afe39c8eaa19c371550ae2d3ad7b2f4bb700c79c2  agent-a.md
b0c6d218475262b49f4aadc93c9e5979fd0b822051f6730e465b4a10e220825e  agent-b.md
84117ffcf2d87cfc97ff39c7da4c096868c0d52188ef760043888aa5aa700d07  results.txt
61b67c00b5a8dfe834838a7ceed64846506bee06aed1b12c3ee55c2f1696ff4b  patch.diff
d9cc878b52be51ea890c26745473421a56994b70245cec4d06064690b9c6c39e  module.log
81bba60d62001461851a6244152950a926c5a1bc416f890149ad8f8b85bfc3ef  ai-only.log
9ae77cf322498fec2618689d574e239f3635a509bbc8098a56d1e2edbfb70c7f  integration.log
aec241217403ad3bdc59539ac799910d06201b2f3ed5b15c9a0ebd91d1d278d5  inputs.log
2dbbad2a06e02ec5823d99d8f212222680782fcbe577de9037c9b0ef3425f64e  ai-only.sh
2507b9d17a73f544f6643aa77e978d98674db35dc3faa37a4d3b72f4995ccda8  extra-check.log
```

I3 三方通过。A 和 B 均核对新旧目的地断言、费用和默认传输、I2 全量与 I3 增量结果。A 建议在示例也锁死样本地址。本次将具体地址约束保留在测试。示例按完整绑定决定是否拒绝，避免把地址差异写成唯一判据。B 的 CI 建议与 I2 合并至 P09.1。通过范围为 AI SDK 的独立消费和包内衔接。P02、P03、P07 和四端需通过公开接口复验，真实线路、真实仓库任务和最终制品均未在此验收。
