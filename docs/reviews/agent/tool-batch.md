# AG06 · 串行批次、旧号和部分失败

[上游职责](../../baseline/agent/tool-batch.md) · [设计](../../proposals/agent-tool-batch.md)

**D2 设计五方限定通过。** D1 已退回，未补作通过。两版均在独立 AI 与 Agent 工程验证，未变更正式运行时或产品界面。

## 第一次设计退回

D1 的最新自评为作者初判。两名独立评审员都指出两个阻断，均采纳。

1. B1 的 Broken 只是发送成功却没有 End。传输在片段后主动报告 OutcomeUnknown 会由 AI 原样传播，不能统称协议错误。按实际错误分类，调用者不能把失联解释成可安全重发。
2. B2 只有宿主预留的隐藏编号。若移除 Agent 的 seen 检查，宿主也可拒绝，旧断言仍可能通过。必须观察提交入口，即使最终都没有写入。

## D2 与可核实的反例

作者、设计 A 和 B 全读 27 项，限定离线原型通过。第 1–11、20、24–27 项验证第一批提案原参数 n=2，换参为 n=30。可见完整历史或本运行刚裁去历史都在提交前拒绝。另一轮中不可见的旧号进入宿主一次，写入和交付为零。独立新会话可确认相同编号。缺 End 和明确 OutcomeUnknown 都只准备和发送一次，零提交。三处定向改错分别删除原历史检查、清空本轮编号、混淆错误原因，逐一观察到相应新增测试失败，随后比对源文件还原无差异。独立工程 7 项测试和目标 Clippy 通过。

第 12–23 项涵盖既有 AI 与 Agent 交接、使用端和示例。已确认第二项失败可以继续，第二项未知时保留第一项，第三项不交付。回填对照的两次采样尝试可能只有一次实际发送。三个示例、SDK 和锁与 D1 摘要一致，沿用 D1 的运行结果。正式阶段应登记消费脚本并用正式版对照运行，另验并行、持久授权、进程恢复和实际工具执行。

下列路径相对评审证据归档。摘要按字节检验。

```text
6d83bfff1bd4723d92e7fccdc0433a3d875b46ab00bad029f21b611e8cb30120 AG06-D1/request.txt
941ae840e934567fa6bb22f41adae4fb62ebfe836911f5f5812fc135d8907b9e AG06-D1/self.md
e1f03c03e4e0cd4ec33fa815cd033105c0a00f35b0ece0658de7bc8218482cd0 AG06-D2/request.txt
d31bcb8b017fda0e19249a6b61eb5688c245997c70029c63e33fc2384faa645e AG06-D2/self.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
c0f6de2ebf28c5e140972d7bf0093ca5bf24f8da6b156d22a137ca8d6c611a96  AG06-D1/design-a.md
876eda4704bbb4260ed9b76ed6b71b3c3c49d75f4b9e4f5a5b46b47e26d82209  AG06-D1/design-b.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
58d9d4c3d2bdaa122ea498ac2932936f92c5dcf39eed575da1b6d251f6796125  AG06-D2/design-a.md
c233c4793e9e62d38ab1f8a1816a16c7f5181b2b83a1b926b2b713e61e3ddc4e  AG06-D2/design-b.md
```

## 2026 年 12 月 27 日外部设计补审

两方 full-01、02 均超时，未采纳为评审。相同前缀与正文经新启动的各自 MCP 重送，full-03 收齐两份明确限定通过。B1–4 均限定于离线串行消费。采纳两方登记 agent_batch、正式与隔离门禁复验的建议。实施时补查协议错误、确定失败后续行、未知即停和批次边界。AG06-L1 由 Agent 维护者在真实存储接入前复查审批、历史预留、恢复和供应商行为，内存结果不能证明持久性。

原卷清单列明各件完整行区间。下列回执对应同目录各次 prefix 与 start 所记输入，已复算组合摘要。

```text
6e38aaa20c4095238084c91fbdbe6c6399c05c41340d2610ece077628496fca7  AG06-D2/mcp/full-01-deepseek.md
106b80cb2e49e7f713e1bd711cf8ff45195ff06facdba39089536fff7635bb76  AG06-D2/mcp/full-01-kimi.md
89831d52ecf3c051af514c6b0df2b8bd190ab58cb9be4fc4e818619c31adecbb  AG06-D2/mcp/full-02-deepseek.md
930e3e100506c316445cd88a4c408ec943ffd7db60eac29e81b201c96661bcf1  AG06-D2/mcp/full-02-kimi.md
4749b4c512306936dfc0cd2cc62c2b135130a8492d78ddc444a3a7f0b8909a93  AG06-D2/mcp/full-03-deepseek.md
d8847ca61707dba1a310d35b07425fef7fa55662a5180b544b63850f159d9675  AG06-D2/mcp/full-03-kimi.md
3f854cf9514a7e2b2f67cea3586805b9c091d5242cde45e68680a5036860bf65  AG06-D2/mcp/index.md
```
