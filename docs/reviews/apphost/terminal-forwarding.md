# AP09 · 受管入口的原调用终态

[差分基准](../../baseline/apphost/terminal-forwarding.md) · [F1–F3](../../proposals/terminal-forwarding.md) · [SDK 传输观察](../ai/transport.md) · [受管装配](guarded-turn.md)

2026 年 12 月 27 日 UTC。基准 0d299831e。hr24_app_probe 在普通和受管两种入口交叉使用旧记录器和双方法记录器，复现任务成功、关停后会话可重开，受管入口却丢失两次传输观察。作者负责转交契约、隔离原型、对照和示例。ap09_tests 负责采样测试。设计与实施分别冻结。材料在 R2/reviews.zip，卷首清单含每件摘要和完整行区间，按下表与原件逐一对应。

| 设计卷 | 范围 | 作者 | 独立 A、B、C、D |
| --- | --- | --- | --- |
| AP09-D1 | 01–92，F1–F3 | 通过 | ap09_d1_a、b、c、d 均未通过 |
| AP09-D2 | 01–112，含初版原件，93 说明替换，94–96 为新提案和完整示例入口、关停文件 | 通过 | ap09_d2_a、b、c、d 均通过 |

各轮均先自评再新派四名未参与开发的独立评审，各自检查全部材料和全部角色。A 主查整体与局部架构和协议，B 主查 Rust 与运维，C 主查使用者和插件，D 主查测试及可靠性。回执分别为 self.md、design-a.md 至 design-d.md。没有外部模型意见。

- D1 的 A-01、B-01、C-1、D-01 均成立。作者初评低估了把“已配置的记录器”与本次关闭状态放在一起的歧义。本例没有安装接收者，也需要分清取消确认与借用归零。拆开实际装配、假设条件、停止、在途数、取消及归还、核查责任。D2 重新核对六行顺序及成功退出。失败路径只查源码。
- F1、F2 在两轮均保持原准入，向原对象转交一次。初版四种对照及九项服务测试已运行，D2 只改两个示例文件，复用未变结果。原型第一次测试缺静态资源，补回基准文件后执行。格式及度量工具的首次失败、修正和复验都在卷内。
- D2 的 A1–3、B1–3、C1–3、D-1–3 交实施复核。同步两处正式文档和公开装配契约。旧对照日志混入探针输出，不能用整份不等证明提示已改，应单独核旧输出并实测失败的提示和退出码。设计只测复杂度和重复、枚举变异，实施核覆盖及漏转、重复、改写。没有改变产品界面。持久保管、真实权限、供应商收件和 Gate 集成仍须单独验证。

## 原件索引

```text
9447569a3ed027bb0ca6498b2677d0974b809ba3be0fe97e8c5d39068f54fe78  AP09-D1/request.txt
d01d3cde391d7ab9b86cf3eca31a89f90063e7d203d371f1eceed1b4de5c6ba4  AP09-D1/manifest.txt
60f367157a78290bb12ff641d6be08958b49e6145cfa3d589101ad95d602ef26  AP09-D1/self.md
e2cb90dd298e959233d4fcf4cb310ece484102d0904889153152d42cf37a3265  AP09-D1/design-a.md
0f56e942b50a1b6c4444e1d79b6f07b8098fc10cb09ca95dc1204301b39c3c2a  AP09-D1/design-b.md
3f4c7a79617909cfbeac19a7fcf00cc08a15a15f6c0000af2c4c95f76c3ab073  AP09-D1/design-c.md
f93f005b5e65319dfcfd298c085e4b06e91fd66c364c5574a6ded25b9620ac5f  AP09-D1/design-d.md
40b7e67499da876b91faa93ab59bedff102a1cab68b3c9de1361d7e94958904f  AP09-D2/request.txt
23a92efe474f806e14318da5c30a150916a9f6a014eb5029bfe58a8e00b9bfa6  AP09-D2/manifest.txt
e293f943b4b686f5c2db9154ec1f2a9f2133c9b52be406fe346061c468d13883  AP09-D2/self.md
da5bc9c1bb6d4a3407e2369bea74ab235dace457478ce9222919a71f547c9d1d  AP09-D2/design-a.md
2f7aee06ceb981f256406ffe1e01db4f2cc6f824d5deb75e6497a1267f92cd3e  AP09-D2/design-b.md
15c74c05e436cf9acb8a8a5fc3ceb4e043edcc2aa189b9aa7cf7ec72388b882d  AP09-D2/design-c.md
8d7abe7c24a99a68d28ab6e0674344fa6929b5296e2e47e8ff650b6072a90a56  AP09-D2/design-d.md
```

## 实施 I1

2026 年 12 月 27 日 UTC。取树 59cd15ab5 加 HR24-I1 三个库源文件，送审时已逐文件核对至 8abcd69e9 加本轮变更。F1–F3 的四个行为文件与 D2 一致。补齐 [受管入口](../../design/apphost/06-guarded.md)、[装配示例](../../design/ai/34-attempt-guard.md)及 open_guarded 公开说明。记录器仅可在已核准的范围内做非阻塞本机收尾。

R2/AP09-I1 卷内 01–08 为边界、基准和决策，09–14 为实际变更，15–23 为直接上下文，24–60 为输入、定向实测和质量记录，61–75 为外部消费者与旧输出对照，76–84 为变异和冻结核查。每件完整路径、摘要和全部行区间见 manifest.txt。

- 9 项受管采样和 15 项借用与关停测试通过，实跑示例 6 行输出与 D2 一致。独立工程的两种入口和两代接收方四组全部通过。原例、初版候选的纯输出都不是当前结果。单独屏蔽离线适配器的就绪信号，实际等待启动超时，退出 1，标准错误报告原因、本地收尾未确认及另核发送。只验证教学示例，未实操产品四端。
- 首次度量沿用六个二进制数量判断而失败。按实际两个测试目标和一个示例的构建号核对。shutdown.rs 经测试相对路径再引入，首次报告漏计错误分支。按原件、二进制和行号合并同一源文件的两份执行记录。四个行为文件 44 个函数，最大 CRAP 7.4。Dryer 阈值 0.80 无候选。仅注释变化的 service.rs 整文件另阅，不扩大度量结论。
- 手工复现退回旧方法、漏通知、重复交付、清空切片、通知时重新查权。首次重复交付尝试因移动后复用未编译，不计检出。重建等值结果后触发次数断言。五项均与三条 Mutator 关停变异分别由测试运行时检出。没有宣称穷举。

### 评审处置

1. A1、B2、C1、D2。显式旧方法及直接记录入口未被本次 SDK 动态调用，按源码核对。原对象默认分派到旧方法已实测。增加显式调用者时由 AppHost 维护者补对应回归。
2. A2、B2、C2、D2。主例失败输出由注入副本验证，不计入原二进制覆盖。两条异常的错误类型已验证，提示文案只检查源码。分流错误出口或改文案时由示例维护者逐项实跑。
3. A3、B1、C3、D1。初次 Clippy 的中间目录指向 HR24。冻结材料原样保留。随后在相同输入上把两项目录都设为 ap09-deps/lint，核对树摘要后执行同一目标的 Clippy，拒绝警告，通过后再核对摘要。补验日志 isolated-lint.log 的 SHA-256 为 98163cfd24bf53242da2987ac58831207f5717e594cd1deded1bd9a2deacba45。此项为作者补验。行为实测已有独立目录。
4. B3。卷内只按摘要引用未变依赖与原候选全集，归档保留实际输入和 mut.log。换工具、依赖或宿主时须复核。扩展至外部插件、异步写入或受管装配原采样报告时，另查权限、过载和释放。

作者先自评。独立 ap09_i1_a、ap09_i1_b、ap09_i1_c、ap09_i1_d 均未参与开发，分别主查架构、工程、消费和故障，逐人审查全范围与全部角色。I1 五份结论明确通过。正式材料、回执与脚本在 R2/reviews.zip，路径与摘要如下。

```text
4f6df596b69fc8ee32f56789f13cb9ea7f5bf81480ecec5765edbac99c970df1  AP09-I1/request.txt
a6f243771bfca38aa792f4b68bdf6183120d50f7d08ba1275de907c9105f97f6  AP09-I1/manifest.txt
1793cbd72e630aefb71322e5c1cb83aa7a8f68f1ed8247bbd9efad498ec04cbc  AP09-I1/self.md
c44be2072129a281f1a4f4f28ef214adb2da9ba5d809c8d3c1277cc8681c4044  AP09-I1/implementation-a.md
9f638a4960ed68226c260116892fb8005ab172278b09adec6a1e46e04e84ad39  AP09-I1/implementation-b.md
f5534caaa2a1460b97afb9483dd7eeb3b745ae1dfd5f3c4210b16a6e33d9b19a  AP09-I1/implementation-c.md
c27ba7d99d8a8e392bae4c6493095001d308715118f845ded3e490f80171a7b8  AP09-I1/implementation-d.md
```
