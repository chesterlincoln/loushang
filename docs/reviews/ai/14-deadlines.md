# AI14 · 单次尝试与空闲期限

## 设计 D1

基准 01ee10750，lane/gui@0ab5bc1c26d9。独立副本只改运行时，新增契约用例和演示。API 位置及原始失败见[基准](../../baseline/ai/deadlines.md)，[设计](../../proposals/ai-deadlines.md)定义消费端与扩展义务。negative.rs 与 failed.log 为首次 8 项，compiled_invalid.rs 与 intermediate.log 强化取消判断后 8 项全失败，before.log 为首轮原型运行，最终版本另加空块与放弃发布。原始同步阻塞仅为故障注入，不能在适配器里用作正常实现。

Codex 送审前自评通过期限设计。用户既能保留及时的预览又能拒绝未核实的交付。时钟按尝试隔离，空闲暂停与整体取消、超时分开。生产者在关键点核实时限，记录端口不新增权限。吞错和丢弃发布不能生成成功。使用 watch 保持动态期限，满队列释放由既有生命周期用例联测。独立 AI 库及 invocation、lifecycle、deadlines 合计 75 项和两个独立示例通过。正式实现须处理同步边界、重新检查发起点与等待分支，减少重复判断。P01.2b 仍有记录、重试和追踪完整性重审，P01.2d 另验真实传输。

```text
deepseek | 2026-12-26 02:48:56 UTC | 2026-12-26 02:49:55 UTC | returned
kimi | 2026-12-26 02:48:56 UTC | 2026-12-26 02:53:05 UTC | returned
b9826e3950a07f8715200377d70ea4bc1a29dcaa57d1254be16f8f74915c3e07  docs/baseline/ai/deadlines.md
75cc8999736b140c5a97a7d0a4cece8ac9a00798ec5f896321ceb8fd7511677e  docs/proposals/ai-deadlines.md
0f26be1a2462b5bcd3ebe1d285e05b7449d1fe405c25389b0672731c7f157454  request.txt
9b0c6ecb7d4d10ff7179b6c93bb706b6cc2c8ddb7c4533e5c9866ac022a87a0c  deepseek.md
1af6b270dd529bfd5d8411ffd4461daf832460bccfa8e57b6465719e01b0e7f1  kimi.md
6058136126dae3f2327b40914ad727e0a527c7aa81919d4fe2e4b5eea02bb57b  results.txt
29d76c016b7e0c728869d04cc02fa658893a4cc5b0c9f496e58f4c90c3147ff4  patch.diff
2c8b746592a29db8bacd549c5d921f33f79dad2afccd2e213740f21e8f9aa3bf  prototype.rs
576d9afd1242cbd665bac377f9a74ab57e8135bf9f1cf346a685f2da90c1ee04  example.rs
22460c639dae896798efacad6de42f526d420ed48c227ab488f1e1f1955fb6db  more.rs
9086b2765f399f20e522f8b54c1fe88dfd6e47213f8462209d719ca1f7a7c106  isolated.sha256
b6513de71249814774e0cdf4443ccfdd6c77d225313b7de293e6591bdff0133a  negative.rs
a5430232347f05c9f35e3342d9799ba36aebad644c38d72e0886932642208172  failed.log
be8ec078a70e858299f58f0e5fc92170d253f9393148b846cf022f3053ed479c  compiled_invalid.rs
4c8e244ddff7f2e4c3c07d18eb7da47a8ea15ef94d52cc2a93b0479ec35109fb  intermediate.log
ea7a133ec3befa41cc2588901c93820fcf48a3076163138f17caa6704bd0767d  before.log
```

Kimi 确认范围内通过，要求正式复用全部用例。DeepSeek 不通过，指出三种条件同时成立的顺序与空块重试证据不足。D1 未通过。采纳统一规则与补测建议，拒绝把双期限置于已观察取消之上的建议。理由是用户已经拥有确认前放弃的权利，且取消和超时都不允许重试。Assembly 在每个有效块进入时计数，包括空块，失败时另有错误状态，因此无需第二个重复计数器。

## 设计 D2

Codex 复核修订规则和新增反例通过。基准更新至 079808884，同步目录及推理控制，运行时原型与 D1 逐字节相同。补测同时取消和超时、生产结束后取消、空块后 Unavailable。示例补充取消后需核实远端。独立库 39 项及 21、6、13 项测试、两个示例实际运行，共 79 项通过。状态优先级与公开行为一致，真实 HTTP 的不确定性仍单独核对。

```text
deepseek | 2026-12-26 02:53:40 UTC | 2026-12-26 02:55:08 UTC | returned
kimi | 2026-12-26 02:53:40 UTC | 2026-12-26 02:56:35 UTC | returned
b9826e3950a07f8715200377d70ea4bc1a29dcaa57d1254be16f8f74915c3e07  docs/baseline/ai/deadlines.md
b5d68b7a1a0ad2a63b9b557072133dda8b4a41eac4003916778e0f2fd1b7a540  docs/proposals/ai-deadlines.md
436c6948351ad4e5480a2f5f2930732fb035ab3676e64ac36504c2051defdd22  request.txt
c70fb2f0ea90084a1c131322c76042007a2da05be3c59bb308c9aaa16e795a1e  deepseek.md
e22c98bce869231fb27fbd7c0aea3b93055835acfe8695eb840a624199dc2876  kimi.md
6888bcfb028bcdc611c6c825acac0f7114c6f94eac27d8221cf46ec6e7215a6f  results.txt
d686d1bb1a0fdaa7a61376e1b8efbb1b24d0a18c55f4a817496495b1c68ded57  patch.diff
44e5352fc2fd057c89ec250b537478bd70efb03a00ac813578ec33f4bd762973  prototype.rs
a14270d94fad3f113396e5e95c6f812fbfed28a720bf1602783ddee9a106ec4e  example.rs
22460c639dae896798efacad6de42f526d420ed48c227ab488f1e1f1955fb6db  more.rs
bac4f23d518a3eafa071ef8a5ce558f46ad3d58a8ed29ae4e34ae17841721520  isolated.sha256
```

DeepSeek、Kimi 均复述校验词，五视角明确通过，无实质阻断。保留用户取消优先、总期限优先于空闲以及任何块切断重试的规则，正式实现与 AI15 合并复验。AI15 在相同基准上独立修改传输错误分类，不改变本节点的时间规则。

## 实现 I1

基准 8c2ae21f4，已含 AI15 断线处理。Codex 送审前自评通过。合并共用时钟检查并在发送前和再次准备后复核。调用者在确认之前拥有取消权，计时按生产而非延迟确认。动态截止时间只传播最新值，暂停期间保留总期限，不等待无界消息。部分预览与工具提交隔离。扩展必须按序发布。对未让出执行权的同步代码，只能在回到 SDK 时阻止迟到结果。

复用原型的 13 个契约用例与两个示例，另补第二次准备迟到的测试。14 项分别在默认和单线程下通过。工作区 check、sh scripts/check-ai.sh 和独立工程复验通过，含严格 Clippy，AI 各 191 项及 16 个示例入口。包含 AI15 的 3 个回环、2 个扩展测试和 6 个生命周期用例。真实服务和上层任务不在本节点。

```text
/root/ai14_impl_a | archived 2026-12-26T03:01:39Z | agent returned
/root/ai14_impl_b | archived 2026-12-26T03:01:39Z | agent returned
cd0435c367e9ffdf44bd0d854373794f7dfa81a934f27d68894f692ca4571a0c  src/ai/invoke/runtime.rs
a86dd906fa68de02098b20e97b358d091564dae7ca621170a2aacfbc4e775c30  tests/deadlines.rs
a14270d94fad3f113396e5e95c6f812fbfed28a720bf1602783ddee9a106ec4e  examples/deadlines.rs
b9826e3950a07f8715200377d70ea4bc1a29dcaa57d1254be16f8f74915c3e07  docs/baseline/ai/deadlines.md
b5d68b7a1a0ad2a63b9b557072133dda8b4a41eac4003916778e0f2fd1b7a540  docs/proposals/ai-deadlines.md
511131a8a2280a26086eabcdbfb24ea9080997befdd47e2644c3aa57621dbd8c  docs/design/ai/14-deadlines.md
4b60dfa3742d32bc1467b624ecab301ab74572cceda0360a94437727f063a0f4  docs/design/ai/README.md
79fbf49cac3d00270279424e5a54354c46997135288dab843c6ae6224d5ba37a  scripts/check-ai.sh
0aa07e487681dd757b4d345de7a21328ef7a820f50b5d43e928cca1689b48b5c  request.txt
4141412b1241164ba2a209735ab2be5c59a830980115d394d777a9b484dd2620  agent-a.md
25160a18cdc404e143e942970967cec2341c1fa72d5378cef08df89f3c322d97  agent-b.md
3a8b623831e9f1ddd8b0987b040aad8895adf395a6cdca7f5fdd32dda7e8e097  results.txt
75d929ea5cc95f96e0d1b18dc02ea283262bd2b752c99c657c307a25adac1906  patch.diff
e88f5d894ae9740e24c3c31d35b1a1521fe4dc3dec9a68d7b9e57ae4b1ebe97c  module.log
37073ffbe46cf793e1193d432229be8086aa9702a95d97ddad0d70e6fbac5f0e  ai-only.sh
074e4cd8518e33532171209a72fbc5877759c8b20783c4ab5f6db9bc9a956e76  ai-only.log
2ac7aab067d80f33847506cd2cfd78c26dca8fe197f6f1e0a2ac181646353cc0  before.log
912559174a81b4ce8a87062c2995b63178520d67b3fc1dcfd02c3a8f88b4302e  extra-check.log
```

按用户最新指令，两位新建独立评审分别核实同版 SHA-256、完整材料和校验词，五视角均明确通过，未报告阻断。证据来自实际运行日志，独立评审不重复执行。采纳额外覆盖空块排队保留余额和生产结束后延迟确认，纳入 AI16 的运行时合并回归。三方本节点两轮通过。设计 D2 由当时的两位外部模型通过，实现 I1 由两位独立 agent 通过。
