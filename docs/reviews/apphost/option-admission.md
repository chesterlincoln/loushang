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

## AP01-I1 · 2026-12-27 普通受信装配

[设计与使用](../../design/apphost/05-option-admission.md) · [公开示例](../../../examples/app_pairing.rs) · [契约测试](../../../tests/app_pairing.rs)

基于 `5c4a2627c` 的真实 HA02。先复现不兼容配置仍返回受理、显示 Running、随后 Fault，同号重发提示重复但持久头为零。现在可在接管前预检，最终装配在核实模型、旧会话状态后强制复验。错误保留明确分类，不授予新写者，不创建后台工作。已发生的打开和恢复不回滚。只允许对已明确从未提交的新输入更正后提交。旧号记录不可见时先向原来源核实。

作者侧由 ap01_impl139 实施、主代理自评。自评后按现制分别新建不继承上下文的 ap01_i1_a141、b141、c141、d141（后三个同前缀）。A 复核职责与拒绝先后，B 核对 API、资源与泛型实例，C 核对原号、示例与实际使用，D 核对故障、计数与测量。四人均独立核对全卷，合计五份明确通过，限 I04–10 的 Linux 私有单进程嵌入场景。没有新增分歧或阻断。时序、角色依据和未覆盖范围见各自回执。未调用外部评审。

- 送审原件为 R2/AP01-I1/request.txt，manifest.txt 从 I01–77 反查字节、SHA-256 和行。I01–18 定位 AB1–3、AD1–4、API1–3、AO1–4 和实现，I19–39 核对 AT1–2、真实 Coding、窄终端、测试与示例，I40–77 记录隔离消费、变异、质量与封卷复验。
- 主工程 7 项新契约、9 项原 AppHost 与 HA02 直接拒绝 1 项、两份示例和定向 Clippy 通过。隔离消费复跑 D1 四项、交付七项与对应示例。原失误探针混入缺少 main，改库模式单独核实误引上层报 E0432。8×40 无色终端只验证示例文字。
- 首次变异脚本误用字符位置，改用字节后第 16 项翻转触发业务断言。Dryer 阈值 0.8 无候选。首次汇总误将 LLVM 合计视作唯一行，分开核实 DA 后 service.rs 为 187/263，mod.rs 为 54/57。变更两函数 CRAP 为 2、9，Desk 的 open 仍有 since 错误区域未命中。
- AP01-R1 由 AppHost 与 Harness 在 AP07-I3 复验受管装配和原执行方。R2 由应用服务核实托管来源与权限，R3 由客户端实测草稿和恢复。Q1 的六个未改动函数与其余 54 个变异位置留给 AppHost 整包质量复查。本轮不作全面回归。

```text
5879b33598d640fd775abf1b552b525c8301ac92f60b00b5cd4ea4419946c31a  request.txt
f96e2085fda9d702a2f0d2dce814cf9d52d2a952b4cd43989b59bb5b5a8abce8  manifest.txt
f404cfd76a180ee78def26f1a162c8bfec3d32ef35859308fff729e56fecd057  self.md
678cadbf5445bdf24a5c73e06824146f3fd45644c88b073d35e0282f3b0fb2c2  implementation-a.md
ad88630e0eb7253ab33b7766b8a7ed8c99388a73df47955517117cf441268a00  implementation-b.md
4e12a1f1131c3620c629b254dd875c5e3b5cec9a0b7b5ad565fc686dea03df0e  implementation-c.md
b250d8a19a87a2666d13e5d799b9239dcdee6ccf641e31d565bc91cc30090067  implementation-d.md
```
