# AI23 · 出站预览与实际请求

[基线](../../baseline/ai/outbound.md) · [提案](../../proposals/ai-outbound.md) · P01.2d

基准 d71f85f8d。AI23/before.rs 与 red.log 记录缺少细粒度工具标志的独立反例。评审不触及任何真实凭证。

隔离工程第一次回环在原测试工具下出现 OutcomeUnknown，保留 AI23-D1/prototype.rs 和 before.log。发现 ZAI 的 baseUrl 有尾斜杠，原替换会同时吃掉路径分隔符并将端口与路径拼在一起。修正测试工具，从监听地址和经过验证的路径独立构造目的地，只使用合成任务和假令牌。more.log 中 88 次回环及三态预览通过，intermediate.log 增加缓存和具名工具。正式送审以已合入 AI22 的快照为准，另测 34 条结构化线路。


## 设计 D1

基准 1f7b183e6，Codex 自评通过。保留原始系统角色契约、非敏感固定头与绑定认证分离，工具明确禁用时不注入特性，OAuth 另验。合成数据下 44 条绑定各两条工具请求、34 条结构化请求已核对实际字节，预览示例不输出令牌与正文。隔离工程严格 Clippy、242 项及 outbound 示例通过。

```text
任务 /root/ai23_d1_a，基准 1f7b183e6
UTC 开始 2026-12-26T03:53:12Z，完成 2026-12-26T03:53:28Z
Codex /root/ai23_d1_b
UTC 开始 2026-12-26 03:53:15
UTC 完成 2026-12-26 03:53:34
d448bd2b9e61a2fde5284d2195409549efa3c06dd883f93debf0415ad014cdb9  docs/baseline/ai/outbound.md
7f2945cde9c5eb37896ff43d4801fccea9e58d5403c023fe9857cb35730f862a  docs/proposals/ai-outbound.md
883df87ce6d9c66a0d8054433595d2a9fe207d72f54e21e59a2e0f4309d07bfe  request.txt
d6cfc0804d807138843ec0e8c6a6164eb8b36a29908939f46b56ea74712340dd  agent-a.md
09b21481999132072d00c932130a77eab71e83e04d20418fa5a44445c37e3809  agent-b.md
63e869ebb1331eb888cfb659e2c8b0f19deeebfd63f50000959ebd73a33cf1e4  results.txt
09c232874265793d2706d2cf4cd4a9fd2b20c933805e7bb0fb89f7ebc860f02e  patch.diff
eb8271df61c59691b633c7389ef1bf4611d30b27fe15bae6abb747f572dcbb76  isolated.sha256
9ef714b4bdc2e6904b33d40aa07050d013edd8c19d7bf0730ed28bbd6da79255  prototype.rs
b912aaba637b29fdc80eded1e7580a7e0acc4c9275e87afcd5ea8cd2028021da  more.rs
7f2945cde9c5eb37896ff43d4801fccea9e58d5403c023fe9857cb35730f862a  proposal.md
efcdea5a3d0ebb2804e7d9bcc53e20a363dadc5e108ac8d36a9306b33b666d4b  before.log
4816d88873967d3190d58da14ce20659f38cc926e20fa0c2a34f68a495e9724f  intermediate.log
af330048689b7f908ea6b87734899f0b1290ef2dc12dfe0ca6e18a62fdd2aa3c  more.log
707b79e85fbdd5f72fc7548101c458e9c6f3c310826a368363103fa9f2d20713  matrix.txt
```

D1 三方明确通过。A、B 的头值大小写、OAuth 用法建议采纳。B 提出完整前缀与禁用及无工具回环，A 建议明确冻结时间，均纳入实现验收。引入前六文件逐项核对隔离摘要。实际网络层只连接回环监听器。

## 实现 I1

基准 1f7b183e6。Codex 自评通过。保留 D1 适配器，回环保留基址路径并逐字检查混合大小写假令牌及头值，增加八个无可用工具实发，合计 130 次。示例与指南明确独立预览、OAuth 和正式调用的冻结时点。不推断厂商服务能力。格式、严格 Clippy、117 项针对性测试及示例通过。

```text
# AI23-I1 独立评审 A · /root/ai23_i1_a
开始 UTC 2026-12-26 03:54:52，完成 UTC 2026-12-26 03:55:11
任务 /root/ai23_i1_b，基准 1f7b183e6
UTC 开始 2026-12-26T03:54:58Z，完成 2026-12-26T03:55:21Z
76821f11e5f5db3618469663dfd1fb68f6f7c78f45424da9d2d7191fe7d4e4fd  src/ai/http.rs
c582c21cd3ae1dc5442ede4ff67c2941b53cc7f82283238f8b0142f935b96632  src/ai/http/prepare.rs
e9b0bb773ad97c5b05a0ef63a15bb930af53fab4eef672ab2c33c13b0f62bedc  src/ai/http/tests.rs
3aef151e1f04cf3c6309cc40bdfda2da29a41728d85f4b93c0ac1502037fe705  src/ai/http/tests/outbound.rs
2cf0d761d935d9296da497dea2de70c18e396321eb39fd20dc45bffbb98a0bd4  tests/outbound.rs
6b38bb8b9f0ac3bb5c60df8e02d2536542a62940cb18d7f4d12b8ee51e14bd81  examples/outbound.rs
d448bd2b9e61a2fde5284d2195409549efa3c06dd883f93debf0415ad014cdb9  docs/baseline/ai/outbound.md
7f2945cde9c5eb37896ff43d4801fccea9e58d5403c023fe9857cb35730f862a  docs/proposals/ai-outbound.md
3378be4b9740ccdb894e6bde34fad55d40c4349a5b975beb46b7af4cff17c7af  docs/design/ai/23-outbound.md
562fff3968fbe20b17be54d6262c8c43b823bcec892e2647a70756a19d18a0a2  docs/design/ai/README.md
615f783a54df84dcc72f8f47f4b9e57b8b21e6cd0ca28430947b7ce483dbde39  scripts/check-ai.sh
8bab30252a5f1a98a17684b892317aaf75a3e4da2c8d80415685f6f4973e98e9  request.txt
36c42a89bbe7ca1fc10158fbf46a1a8a1d57525489e876beae875502ba9831c8  agent-a.md
a82a5ee75d0bcf51d1190004ae45e2ba263352f7ab09f4049a563d83b5b5b614  agent-b.md
8e657443b762e11ebc5b1f162d3e829e67a16ebfbf3514797bd1fa14b22b5d57  results.txt
f6384346f54abb2667908cc18e94481dac79039aca74f3a3152843382136c7e5  patch.diff
8e657443b762e11ebc5b1f162d3e829e67a16ebfbf3514797bd1fa14b22b5d57  module.log
707b79e85fbdd5f72fc7548101c458e9c6f3c310826a368363103fa9f2d20713  matrix.txt
```

I1 三方五视角明确通过。A 建议独立按 strictSchema 检查模式以识别静默降级，B 建议具名工具流实发时用常量校验 beta 精确值。均采纳，由 AI24 流式传输联调补证。当前仅证明合成数据回环，不把线路覆盖数当作在线实测。宿主模型切换及权限仍属于 P03、P07、P08。
