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
