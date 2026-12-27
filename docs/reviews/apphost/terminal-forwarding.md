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
