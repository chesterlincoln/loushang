# HR13 · 确认补充内容和接管位置

[文字会话现状](../../baseline/harness/steering-context.md) · [合读候选](../../proposals/steering-context.md) · [此前的分离取件](staging.md)

2026-12-26 UTC，作者为主协调 Codex。**三个设计轮均未通过。** 因项目材料外送审批限制，三轮均未送 DeepSeek 和 Kimi。未启动正式实现。v3 是独立实验，现有队列不改格式。旧宿主、只读预览、导出、分支与清退尚不能按此契约完整还原。

## D1　回复编号与取件归属

初版默认只发送一次，期望三次。借用编译错误、未显式支持公开摘录导致五项失败后，使用确实保留摘录的离线适配器，两角色各八项和示例通过。独立 design_a78、design_b78 均否决。采纳 A 的回复号冲突及 B 的取件后缀反例，撤回初版作者通过。仅凭原前缀、两条状态和同叶操作不能识别原本的受理、纳入和全部剩余项。两方指出异步宏体缺逐行覆盖，作为测量缺口保留。

## D2　先确定回复号，再核实整份队列

沿用 D1 原库实际复现 Begin 使用 reply-2 时发两次、只存一条回复。修订后先在独占借用下保留空闲号，两配置各十项与示例通过，补两项 SDK 用例。验证四种初始编号、三个合法但不相符的队列后缀、角色不符、传输未决保护。三处变异由断言发现。两个实现函数初测 CC 10，抽取未决检查与完整模型绑定，五文件 CC 最高 9，显示 CRAP 最高 9.6。五个异步包装仅首尾有行数据，不据此确认体内覆盖或有效 CRAP。

独立 design_a81、design_b81 均否决。采纳两方意见。正常与异常 Finish 和 Interrupt 都会让队列没有活动轮次。队列判据没有确认接管前后的实际会话动作，作者撤回旧结论。采纳 A 的复验目录更正，B 的两个合法会话后缀均作反例。

## D3　接管前后逐条核对两个来源

D2 的五个对照在 editor、reviewer 下都被识别为原中断。加入接管前原根绑定、Running、两条原操作和正文核实，消费同一选择，确认接管后出现且仅出现新的 Interrupt。实际重开后，仅失联待核场景匹配，成功结束、失败结束、额外回复及提前手动中断都被拒绝。错操作号、错回复正文与不同队列后缀均另查。没有额外发送。移除接管前判断会误认预先中断，两个角色的断言均检出。

作者与新评审 design_a83、design_b83 仅对 P1–6 限域通过。D3 新编的是外部测试，每角色十二项。D2 的 SDK、库、示例正文未变，按原适用条件沿用示例与度量。A 的编号使用卷首清单实际行号 3–155，B 使用件号 1–153。保留两方对临时目录清理提示的限制。示例文案只能表达自动清理意图，正式界面须核实结果。B 所提等待条件与视图错配由受信宿主在试验内按同一独占调用序列约束。引入并发、插件或网络前需要带来源和代次的不可混用凭据、持久意图和独立结算。同步重复读取、查找和保存全文轨迹有明显增长成本，仅适用于合成短文本。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
9ef3e163020c5e1aa856e0aa63e35edc23c2aaad5d45df81119bdbc5f685fbd2 HR13-D1/request.txt
f4f7d98c81c17cb893694d6fb1ef00245d0e36cd4bc734cc8f90b8471cdc9142 HR13-D1/mapping.tsv
0ff4ecf73e751ece1a42ebc8d3b37ed7d0672f057f0fc7f1aaa9c6f4f72f2ad4 HR13-D1/self.md
b1f86d6442aada88b09e7b493725ad45228a6b94eaa2273c8f7a64ba26c067e3 HR13-D1/design-a.md
a2162bca7edf5f09b4419b1af3dbc046c72a86f8a7ffc9d4da64fe06c1c289e3 HR13-D1/design-b.md
593c93ee3e91937df4bb0cac06d272ef86aa5498956dd022cee9b6ac68443601 HR13-D2/request.txt
f6fc95d830b119ed803153469ee7e163c8d9de30ad831ab7c22b7d6ba239621c HR13-D2/mapping.tsv
b52e021ab1fd4c2ece4ac03dc231cd4f51a52fdac20c1f4b7781ddd7606b3805 HR13-D2/self.md
83612b48c4ce78f5ccb9d0369ee5739d42cb55da6df91d388d2ed3a4e6be8a55 HR13-D2/design-a.md
50449eb9281bbf90f11622f540b9e8898cd5dcc939258b72f2dce5cedc3ef148 HR13-D2/design-b.md
5543210835270987fc5e2b61489a6835c6953d1bef54e3953b5e42fe8b705413 HR13-D3/request.txt
f6fc95d830b119ed803153469ee7e163c8d9de30ad831ab7c22b7d6ba239621c HR13-D3/mapping.tsv
903a6493d70740115d6b29c4049ea76dfa33f425402a5250da068362d35b3d11 HR13-D3/self.md
1dcc3c477425576cb6f8632c644dabdadb4953aacc77e328627e0e4639b42456 HR13-D3/design-a.md
50414886c8fb890636df99f00002fb2fae7d1ef0f784417b7e9a2aed36276c0d HR13-D3/design-b.md
```
