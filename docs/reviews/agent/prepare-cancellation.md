# AG07 · 停止准备中的运行

[依据](../../baseline/agent/prepare-cancellation.md) · [P1–4](../../proposals/agent-prepare-cancellation.md)

**D1 设计五方限定通过。** 27 件原件覆盖独立 SDK 的 P1–4，未变更正式运行时。

1–15 核对现有 Host、Agent 与 AI 权责。16–23 检查准备、取消与交付次序。24–27 对应实测、上游与两个反例。31 项定向检查通过，实际执行了新示例的等待取消、正常交付和既有取消示例。删除等待、取消覆盖已获存储失败两种临时改错都被新用例识别。首版夹具因 Adapter 名称冲突不能编译，消除歧义后才计正式数据。

不依赖计时判断宿主是否进入准备，只对明确交错成立。独立评审建议采纳。正式实施时用 args_os 拒绝无效参数，登记两个目标和两种运行方式。若驱动增加竞速，需在独立资源到达前另行清空唤醒位，并独立记录收到事件。无期限的生产等待和清理仍由宿主治理，不能从一次资源释放推出任意时序都能结束。

下列路径相对评审证据归档。摘要按字节检验。

```text
82a5c67e9d52a76007f83ce1dddb03bbf332548943589671395968b719bcc54e AG07-D1/request.txt
fc51da5584d5e48008f765bfe0b4265c2679bf1f37f10435399efb1c80f619fe AG07-D1/self.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
1335063f52b31c6cf9d96aa177bb34707df308126510b3192593044b7df80fc6  AG07-D1/design-a.md
0c1b104d1230d363f6cc6d8b8472d850b4a09436990b6cf0b84a0885d2db4996  AG07-D1/design-b.md
```

## 2026 年 12 月 27 日外部设计补审

两方 full-01、02 均超时，未采纳为评审。相同前缀与正文经新启动的各自 MCP 重送，full-03 收齐两份明确限定通过。采纳两方登记 agent_preparation 的要求。实施核对准备阶段的监视顺序、两次运行的取消信号隔离和资源释放。AG07-L1 由宿主维护者在生产接入前复查期限、清理与真实撤权。协作等待不能保证同步阻塞或进程退出的时限。

原卷清单列明各件完整行区间。下列回执对应同目录各次 prefix 与 start 所记输入，已复算组合摘要。

```text
6ee5a32173acdb1746f7fa8c7e0f0b761ade284ad5db815085a6b62ebe4be78d  AG07-D1/mcp/full-01-deepseek.md
00001250e793c389d1db1f179cb90a8d33ed967c25b34b264769d76fd5d98835  AG07-D1/mcp/full-01-kimi.md
26b7f5743605ffaeb900c4479ecb5cccdd8dcc8fefb5148593b8801eae4f44ef  AG07-D1/mcp/full-02-deepseek.md
cd9ac0f49df63e786627ff28e596f24d27b37541785630eddde2a01857cde750  AG07-D1/mcp/full-02-kimi.md
0a1ebf9c11557984808839926c8cc993410d8af92c96127aa7106fccdb3c560e  AG07-D1/mcp/full-03-deepseek.md
d844add651803e8ba5edad0b99ad3b9f4695e7e1958edcf3c931c5cab9a72f10  AG07-D1/mcp/full-03-kimi.md
0551e52205e2361ea0aec15369c54914d72ef27c4f829fe183dd268d527894f1  AG07-D1/mcp/index.md
```

## AG07-I1 正式 SDK 消费

[使用与复验](../../design/agent/09-prepare-cancellation.md) · [公开示例](../../../examples/agent_preparation.rs) · [测试](../../../tests/agent_preparation.rs)

以 217d86d0f 为底本，作者自评后由独立 prepare_a118、prepare_b118、DeepSeek、Kimi 分别审查 105 件全行。原卷和 index.tsv 定位原件、摘要与行区间，40–45 为交付。P1–P4 和 I1–I5 均取得五份限定通过。未变更驱动、授权或持久化。

- 采纳设计评审建议。用运行信号和独立资源分别驱动准备，记录唤醒、收到和释放。对照另一运行仍能工作、监视阶段、迟到结果、错误优先、传输次数与已提交后的责任。原型误接收无效参数，示例改用 args_os。未知、重复及无效 UTF-8 参数均退出 2。
- 常规、独立 SDK 各 2 项单测、101 项集成测试和 10 次示例调用。导出下游两种流配置各通过四项和两条示例，误引 Harness 报 E0432。24、80 列终端核输出及状态。22 个选定变异和 4 项注错均检出。另 8 个候选未运行，Dryer 0.8 未报重复，CC 最大 8。
- AG07-L1 仍适用。示例仅在新运行、正预算且能进入准备的情况下演示握手。启动前可能失败时宿主必须单独关闭等待方，并在接入前复查通道异常、无效文档和提交失败。AG07-I1-L2 两种有效模式可互换后仍返回零，故示例或门禁变化时由 Agent 维护者重比对 70–76 和 99–101 的正文，不能单看退出码。L3 测试及示例 DA 分别为 150/152、61/66，八个异步方法仅采复杂度，由质量维护者在插桩变更时重查。未验产品 UI、真实授权或跨进程回收。

```text
66188ae4f01bc5b053fddcc92c2ee32c953bda2df56084ace288b0ff772efabf  AG07-I1/request.txt
d2e882a5f1927501539d2e21e5a8faaa88cd36a9e5fd3735314fb271318a054a  AG07-I1/self.md
1eb723643198b6fe0375dc3ad8f498c75a25b9432f319196afc68bcc3cc3307b  AG07-I1/implementation-a.md
4aead50226110f89ddf8c01343e79e08f97b7de35f7a685e2833a8191cdde759  AG07-I1/implementation-b.md
b798f45783374c4bfd7a675cdcda62f8f1bfc02264b62e60fe13f4a36c6388dd  AG07-I1/mcp/full-01-deepseek.md
dc36fda67f12b856bff06ca7fe4ace8927f123a95e0ae58004655fd3f8434a01  AG07-I1/mcp/full-01-kimi.md
```
