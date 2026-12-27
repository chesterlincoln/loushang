# AP05 · 读取单项工作的交付依据

[上游依据](../../baseline/apphost/result-status.md) · [黑盒设计](../../proposals/result-status.md) · [使用条件](../../design/apphost/04-result-status.md) · [实现](../../../src/result_status.rs) · [契约](../../../tests/result_status.rs) · [示例](../../../examples/result_status.rs)

## 结论和索引

D1 与 I1 各五份限定通过。D1 的 design_a86、design_b86 和 I1 的 impl_a106、impl_b106 分别为新建独立评审。各自仅审本阶段原件。按 R2 下的卷名进入 request.txt，卷首按文件列摘要和全行区间。D1 对照 B1–2、D1–5。I1 共 121 件，1–28 为需求与上下文，29–35 对应 files.txt 的七件交付及 I1–3 决策，36–65 为消费端与依赖，66–121 为实施过程与验证。外部回执按 mcp/full-01 查找。Kimi 将 I1 称为本地查询原型，明确核对了全部七件实施文件。只接受其本地查询结论。未验证四端或实际产品签收。

## 交付行为和复核

工作末尾不变时，材料换版仍会使旧确认失效。原型反例见 prior.log。I1 的 read 同时核对完整工作身份、末尾、原检查和当前产物。缺少当前且通过的检查就不问产品签收。会话读取与工作回放单独提供，原 AppHost 独立消费无需引入工作账本。调用方不能用观察样本改变授权或驱动重试。

设计轮的错源、末尾与签收次数建议已落实。I1 在 fac374bb8 上先复现缺少公开入口。默认主库及独立 solo、split 各通过 12 项和示例，覆盖零尝试、未知工作、停派、七种产品错误、历史上限及释放后读取。误引上层编译失败。格式及定向 Clippy 通过。results.txt、verify.log、mapping.tsv 可核对输入、输出与负例。

- L1 采纳共同截点及展示约束。只接受受信本地单写者。产品、宿主接入 APP-04 时必须核对原证真实性、同一截点、超时、撤权、脱敏及迟到丢弃。跨进程、重建、多产物要重审身份和版本集合。不能从当前类型推断读取器不会重入、阻塞或改变状态。
- L2 采纳夹具封装意见。两轮提取身份与查询逻辑后，33 个函数 CRAP 均低于 10，核心 46 行命中，十个定向变体均被检出。Dryer 仍报两个不同 trait 的单行转发相似，保留各自返回类型和计数。示例夹具八行及测试一行未命中，无分支覆盖结论。测试负责人扩大输入前补拒绝和失常读取器。示例仅演示换版提示，无正式 UI 验收。

以下为 R2 原件 SHA-256。

```text
97f97507afb82554559d25eef09acdf0559c12284060451949dbbbe60b0c784a  AP05-D1/request.txt
deaef782eff3522f2c4cd245f189b5a74285a5671c6d954781bf475d04320adf  AP05-D1/self.md
f6a728520041444236d508c8fc3a115882ba1b98cc4257f6a7dada67b163e9e6  AP05-D1/design-a.md
54c8da65271520c594ca2afc0d0b95bf7057439f46e24baf98fbc7fcfba292c3  AP05-D1/design-b.md
887484ff651e9ae0415ad799a0f0d897b66c81d0523519bc1ff5ed64e5368f90  AP05-D1/mcp/full-01-deepseek.md
47311d49cbff4716725439fe2f5db69553947f21ad0106aff99d4f6aa37fbd6d  AP05-D1/mcp/full-01-kimi.md
fbf5570d2d8954b934d7ca6f15ff36a54bafd5cda9944f41c470e8dec26bcc55  AP05-I1/request.txt
d476f1b4c5cd2057240808bb2942eb0d0a03b9c4cd0bf07944150c215a29c7c6  AP05-I1/self.md
615cb5bdf3db8bbc67455f57c671f755528ef2d3ce11b8f1d2122196ca637663  AP05-I1/implementation-a.md
b351c1382742deb4568ff41943beb80664fffab340f38ec0906139ac2ef88209  AP05-I1/implementation-b.md
96c5146f686c788d72a4a14a9d9917c26e329ee889b0d7c8511625394412bbdc  AP05-I1/mcp/full-01-deepseek.md
40723b2527f5c47d442a4503cadb97e59b4bc88523844ef207c0fd305f8cc428  AP05-I1/mcp/full-01-kimi.md
```
