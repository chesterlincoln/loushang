# AG07 · 自定义宿主在采样准备时收到停止

[公开方案](../../proposals/agent-prepare-cancellation.md) · [旧取消契约](../../design/agent/02-cancellation.md) · [收尾](../../design/agent/06-wait.md)

上游 lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture 下，agent/loushang-agent-types.md 第 32–53 行分开 abort 与 waitForIdle，decisions/ARD-001-agent-loop-ownership-and-extension-shape.md 第 81–116 行要求循环维护中止、顺序及调度约束。未读 Python 实现、测试或示例。未发现要求 Rust 丢弃执行中的宿主回调或强制 100 ms 完成的公开契约。

Rust 的 [AG01 复审](../../reviews/agent/r2-loop.md)已有运行和采样两种取消源、提交和执行后的实际结果优先。AG-01 的剩余风险在 prepare 尚未返回时，观察者不能用一次短暂超时推断工作已经停止。公开 Host::prepare 只接收轮次。若它需要等待，宿主必须有唤醒办法。工具、日志和子进程收尾仍由拥有资源的一方负责。
