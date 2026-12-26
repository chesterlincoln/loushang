# Agent 的职责基准

以 [zhnt/loushang lane/gui 0ab5bc1c26d9](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 为准。以下三份资料与参考摘编版本 a52b07cee197 对应的上游文件无差异。仅依据设计文档，不推测当前实现的运行结果。

| 依据 | 可信范围 | 本次取舍 |
| --- | --- | --- |
| agent/ARD-001-agent-harness-and-product-adapters.md | 已接受的职责边界。Agent 拥有消息、工具、事件、中止和模型流集成。依赖 AI | 在一个 Run 中持有正在执行的轮次，由 Harness 持有可恢复的会话。不得出现 Coding、路径权限、UI 或插件装配 |
| [循环归属决策](../../references/loushang-python/docs/internals/architecture/decisions/ARD-001-agent-loop-ownership-and-extension-shape.md) | 固定循环，以行为端口注入上下文转换、模型准备、工具前后处理和追加输入 | 采样前让宿主提供上下文和调用选项。仅完整且已提交的工具提案可交给执行端。宿主返回已记录的工具结果或明确中止。审批不复制循环 |
| agent/loushang-agent-types.md | 参照实现的类型清单，包含继续、中止、提前停止、工具进度等设想，不能推断为上游逐项已实现 | 复用 AI 的规范消息，领域证据独立保存。先覆盖有界串行调用和恢复。并行写入需要解决同资源冲突和授权竞争，V1 的同一会话按顺序执行 |

已知问题是旧资料中循环、持久化及 Coding 装配经常一并讨论。若 UI 在收到工具增量时直接调用执行器，或 Harness 再创建一个重试循环，将破坏提交顺序。测试需要证明半截工具调用、记录失败、取消、未知结果和超出预算后都不会继续执行或再采样。工具拒绝可作为明确失败结果返回模型，未知结果必须停止。用户追加消息只在安全的采样边界接收。跨进程恢复、工作记录、策略和工具隔离另由 Harness 与产品验证。
