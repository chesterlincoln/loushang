# AP01 · 装配前核对会话配对配置

[现状](../../baseline/apphost/option-admission.md) · [受信嵌入者的接口](../../proposals/app-option-admission.md) · [HA02](../harness/pairing-policy.md)

**D1 旧制复核沿用。** AD1–4 的受信单进程装配设计通过。实施由 AppHost 补验拒绝时返回 StrictPairingRequired，同时检查未知来源、无记录、读取失败、动作不符、写者在途和替换服务入口。配置错误不能证明历史上从未受理。R1–3 与 Q1 仍须实测。 原提案中的用户本地整改文档以路径表示，未作为交付依据。

1. 原实现受理冲突配置，留下三条记录。只在下层模拟拒绝时无持久记录，客户端却已占号并报告存储故障。接受双方的时序判断。先提供无副作用的装配检查，最终打开仍要复查实际交付的 Turn，在服务发布前退出。模型或运行状态本来不匹配的错误优先级不变。
2. A 复核了配置更正、记录器、历史和失联场景。B 核对工作者建立、消费次序和取消令牌的边界。四项测试和示例支持新私有来源更正后用原号，旧任务须先核对绑定和完整受理记录。只读未命中不能自动重试。编译拒绝和定向变异分别验证隔离与断言有效性。六组构建分开核对。首版覆盖采集失败，最终版 P39–40 才用于计分。
3. 采纳 R1–R3 和 Q1。局部 check_pairing 与 open 的 CRAP 为 2、9。旧提示未覆盖，另六个旧函数在该覆盖口径下仍超标。进入正式装配前与 HA02、写者和恢复机制联调，验证来源替换、旧号、撤权及故障分类。四端复核草稿保留、更正和原任务查回，不能用终端示例代替真实界面。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
e1c5ef8f9155b37dd5493760cd145c42555531dc18bdb9cba5b07c46af62b958 AP01-D1/request.txt
48819e9fad25f3227a08aaee7d89bf19ec4a56e67249cb35b5deba36b4dee25e AP01-D1/manifest.txt
560c8f0f0fe926ae8e7237ae83a39abc8bef166b18674493f6c444b8c8d2a8aa AP01-D1/self.md
9ddbbe6219f92f339bb0ebd3618e4b44ea5bf90747536cbad8c909bbb552810b AP01-D1/design-a.md
af780056ada565c9bbfa52dfc34695657719518092c3056037196d75da2029c3 AP01-D1/design-b.md
```

## 原卷复核

2026-12-27 07:22 UTC，/root 复核 AP01-D1 的 P01–57，原作者及两名独立评审依次为 app_admission、design_a45、design_b45。变更前 DeepSeek、Kimi 各自的 full-01 均超时，full-02 同卷重试均明确限定通过。原始通道为各自 MCP。逐件重新计算卷内行数与摘要、拼接前缀与正文，核对失败和成功回执中的输入摘要，并从 R2/reviews.zip 回读。五份仅支持同一冻结原型和所列设计范围，无未处理设计阻断。当前实施代码与原型不同，须对照已合入的写者路径独立复验和评审。本次没有发出外部评审请求。

```text
edd62e53bc8c3b3176108ecbc17e3b327131a3823007989da68b0aaa1ece307a  AP01-D1/mcp/full-01.prefix
edd62e53bc8c3b3176108ecbc17e3b327131a3823007989da68b0aaa1ece307a  AP01-D1/mcp/full-02.prefix
57a4deb5990524b74c714f349e21c659776a0c201822a4cfe3211fe8e2baf1f2  AP01-D1/mcp/full-01-deepseek.md
998e58a1d1369577a36ac87147f7d0fd6c2f2d193764ccabc278790459b80caa  AP01-D1/mcp/full-01-kimi.md
551ba70e1d0b73c09cd53e0461ce0b3f4a4ecd906a3f87db854fd31b5e5c6894  AP01-D1/mcp/full-02-deepseek.md
9082efaefd05880ac93853d6c31ec192d7791533e76dabe3161796b4194edcd1  AP01-D1/mcp/full-02-kimi.md
f08ab8f8b64c8ce3c2a472ca70fbb05d319eff8c7d58da86517910092be00d56  check-three.py
ef33a279dd07bdd1e81b98cc6cb8a499c45495af367d0392461ef953b0039190  three.log
```
