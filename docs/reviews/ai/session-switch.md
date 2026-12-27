# AI40 · 问题已批准后切换模型或账号

[现状](../../baseline/ai/session-switch.md) · [契约](../../proposals/session-switch.md) · [正式用法](../../design/ai/40-session-switch.md) · [示例](../../../examples/session_switch.rs) · [测试](../../../tests/session_switch.rs)

## 判定

可信单进程、串行宿主的离线消费设计和实施均限定通过。上游 lane/gui 0ab5bc1c26d9，实施基准 ffbc36abc。交付示例、测试与隔离入口，不新增 SDK 公共类型。选择权归宿主，AI 继续负责请求和流。旧调用已经开始时，由原调用者处理其结束。后续问题必须对照当前选择重新批准。用户即使切回原地址和原账号，也不能复活旧队列。

| 版本 | 范围及独立结论 | 处置 |
| --- | --- | --- |
| AI40-D1 | 作者初判通过，design_a87、design_b87 否决。没有同版外评回执，未通过 | 外部消费者直接读取 SDK 内部样本，使用者也看不到批准对象。改为自行构造声明，先显示模型、协议、来源、目标与账号别名 |
| AI40-D2 | 1–135 全行及 B1–6、S1–8。作者、design_a89、design_b89、DeepSeek 和 Kimi 分别限定通过 | 旧消费缺样本失败，独立包改用公开接口，两种声明的 26 行输出各自核对。补用户和项目不同回复、收件范围与反向依赖负控 |
| AI40-I1 | 1–133 全行，含 I1.1–6，交付为 26–33。作者、impl_a103、impl_b103、DeepSeek 和 Kimi 分别限定通过 | 补足启动已返回而发送尚未开始、刷新失败、放弃流、迟到回复和同名切换。覆盖原队列失效、旧上下文误带的反例、按获准正文重建及拒绝后不降级 |

每份独立意见按产品、整体及局部架构、Rust、测试、使用者与插件作者核对。D2 与 I1 使用独立新会话，外评分别通过 MCP。原件、覆盖区间及回执按下列 R2 目录定位。I1 的 ranges.txt 与 index.tsv 关联每件摘要、原文件及送审卷行号。提示、送达时间与实际请求摘要另见各版 mcp/index.md。

## 实践和限制

1. 主工程默认 Chat 10 项通过。独立构建和不依赖 SDK 源目录的直接链接各按两套声明运行，每套 10 项通过，示例输出逐行一致。三项编译负控和两项补测见 I1 第 39–56、96–97、131、133 件。D2 旧示例引用新版共享代码时因三个未用的暂停辅助方法未通过严格编译，保留警告后复跑。I1 正式候选通过严格编译和 Clippy。
2. 先固定示例可观察输出，再按任务拆开，入口复杂度由 21 降至 7。Dryer 阈值 0.8 无候选，Crapper 有效 35 项最高 8.1。两处异步 send 缺少函数体行映射，仅记录复杂度 1。Mutator 共 137 处，选择 16 处行为变异，均编译成功并被断言发现。工具与输入定位见 I1 第 45–49、68–95 件。
3. L1 由 AI 和宿主负责人在改动选择、准备、排队、重试或并发机制时重验。观察到的收件次数仅指内存适配器。没有验证 Messages 的线上传输、真实凭证、强制撤权、重启后授权或多写者。P01.3、AI-02、H-04、APP-01 保持开放。
4. L2 由各端负责人核对真实授权展示与跨端恢复。这里只核对离线示例文字。L3 由工具维护者在异步行映射变化后复核两处 send，当前未计入覆盖通过。

```text
73aaff625f4e05db358d2abe6be7a23ce9e8d0a482b1c19f3ef8b61344d7ed14  AI40-D1/request.txt
5a0b3e8855ad448725886a862d25a1c85e19b5ee8a8e04e072a54589425e6c92  AI40-D1/self.md
e573a5876a9236011f76f5a8d425efbde9a474411c2e1adbbd20f8f88b19520c  AI40-D1/design-a.md
03f69ca1f33f599a94ac21cd9a4d3623b2967ec488eb7ab79fba2982f7be250e  AI40-D1/design-b.md
c6e03b3c8bd0a4dd7f70c4acfa2c38b1166b432e02690c42d018dcbb3e1c89cf  AI40-D2/request.txt
17d60d5c38eedc6668804965a2362906555ac0be51f1cc8e7e71681211596f1a  AI40-D2/self.md
d1653573ec12e7c4899a62f7f2b8148933d33f1d53f032308b846e8f880245e1  AI40-D2/design-a.md
4ba54c225958121757d6badddb567a07a65e065ddd76634899153ff54af892c8  AI40-D2/design-b.md
624aaac379a90cb3ba350e13e7bcc5182b5cf286e1a173ff1b2bbb52978d685d  AI40-D2/mcp/full-01-deepseek.md
e3ec5d40fea6081f30592f67f0146fc66fe80e8824fc8a303dc88f21bb8df1ba  AI40-D2/mcp/full-01-kimi.md
cbbbb6c066066098f2e7961680cc4ba739d014bd960111667b1bad303d8f40d3  AI40-I1/request.txt
c5e56a355f469b664393a41538474bc96585ccbc84ae7fa3bb6f955ab18a199f  AI40-I1/self.md
7a00e1b1a45b66a30af770d3f7bbb7d809331ad0ac10a7809ccc0dbc3b458e12  AI40-I1/implementation-a.md
0b5fb3a7e85ec304439e667c5fb7726d152105e8a3b5374603c81b9431567b34  AI40-I1/implementation-b.md
4cec3bc97c6c5116a81cec84943b12696c3e6f7ae04e342f4c22cd147d4fe438  AI40-I1/mcp/full-01-deepseek.md
7de86240ec7cc8297f6408e4e873d8c95e2728970b0be1d437ba896f8a24d058  AI40-I1/mcp/full-01-kimi.md
03e20d3d93fcbe0f41c16ab203554288dc887b19a57d016e9ca069adf4722836  AI40-I1/ranges.txt
1d1912417de0f9dd9d269e1e5f577ef0b4f26e2d6e7382465d959eb2bf7e63ef  AI40-I1/index.tsv
```
