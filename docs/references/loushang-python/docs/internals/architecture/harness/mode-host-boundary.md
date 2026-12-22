# 运行模式与宿主的职责边界

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/mode-host-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/mode-host-boundary.md)（机器辅助翻译）

## 职责归属

原有的 `coding.mode` 实现和兼容包已经移除。Coding 在装配 CLI 和 UI 时直接绑定共享宿主。实现按职责划分如下。

| 能力 | 规范负责方 | Product 绑定 |
| --- | --- | --- |
| 模式生命周期操作及状态读取契约 | `harness.host.mode` | Product 宿主工厂 |
| JSONL 输入校验、路由、等待任务结束及响应生命周期 | `harness.host.rpc` + `harness.host.jsonl_command_host` | RPC 事件与诊断投影 |
| 纯文本与 JSON 输出循环、会话状态观测及工具行渲染 | `harnesstui.conversation.plain_mode` | Work 执行绑定和事件投影 |
| 操作语法，prompt/queue/lifecycle/model/diagnostic 处理器 | `harness.session` 与 `harness.host.rpc` | Product 端口与协议配置 |
| Channel Work/runtime 视图分帧、关联、取消与交付 | `loushang.channel` | Product 操作端口 |
| Work 操作事实和 Coding 领域映射 | `loushang.harnesswork` / `loushang.coding` | Coding 领域绑定 |

共享的 RPC 宿主接收 `RpcEventProjection` 和 `RpcDiagnosticsProjection` 端口。它不导入 Coding 或决定一个 Product 的事件名称，诊断传输字段或 Work 领域。共享的平原宿主得到等效的事件和 Work 端口。

共有两个独立 JSONL 词汇。`harness.host.rpc` 拥有 Product 命令传输及其行面向宿主。`channel.rpc_jsonl` 拥有单帧编码，用于搭载 Work 操作，Work 事件或运行时事件视图的 `ChannelEnvelope` 值。Channel 不解析或帧 Product RPC 命令。

`loushang.harness.host.rpc.testing` 是此传输的规范测试驱动程序。`play_rpc_wire(...)` 覆盖有限的金色痕迹；`RpcWirePlayback` 支持阶段分发，快照以及并发 prompt/abort/bash 场景的最终任务收尾。`play_rpc_lines(...)` 保存原始的 stdin 片段用于解析器和分帧回归。Product 特有的假会话和预期载荷仍留在 Product 测试中，而不是进入 Harness 软件包中。

## 中止与收尾

一项 RPC `abort` 响应确认接受轮次中止请求；轮次已经闲置了，这不是声明。提示词任务仍然是单收尾负责方，并完全执行一个闲置的等待。RPC 宿主关闭排水管在传输资源释放前跟踪 prompt/bash 任务。

屏幕 TUI 保持其既定的复合意向：中止活动轮次清晰排队输入和中止活动命令。呈现的动作宿主则等待一次完全闲置。`SessionOperationRuntime.abort_turn()` 本身没有清除队列，取消命令或等待，因此其他宿主可以自己编造可见的行为而不继承 TUI 策略。

## 切换之后的 Coding 接口

Coding 仅保留：

- (a) Coding Work 配置和 `domain="coding"` Method/Work 绑定；
- Coding 事件视图和诊断信息 JSON 投影；
- Product CLI/runtime 工厂和投影回调；
- Product UI 应用，接口，渲染器和措辞。

没有 `RpcMode` 或 `PrintMode` Product 适配器。测试可作为 `harness.host.rpc.RpcHost` 和 `harnesstui.conversation.AgentPlainHost` 的本地别名使用这些名称；没有暗示生产兼容性接口。

## 协议规则

共享的契约使用当前的 snake_case session/runtime API。没有 Pi SDK 化名或 Pi 特异性命令投影是这个边界的一部分。Product 可能会暴露一个单独的版本的传输配置，但配置必须留在共享的宿主实现之外。
