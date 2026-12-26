# P02.1 · 运行、连续输入与执行观察

复核 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，路径相对 docs/internals/architecture。沿用[职责基准](README.md)，按用户任务核对以下契约。不依据 Python 测试或示例判断范围。

| 依据与状态 | 用户需要 | Rust d7008bb41 与本轮验收 |
| --- | --- | --- |
| agent/ARD-001-agent-harness-and-product-adapters.md、decisions/ARD-001-agent-loop-ownership-and-extension-shape.md 的已接受分工 | 以任意角色使用相同循环。只向受信宿主交付完整提案，能中止采样、收尾工具 | src/agent/mod.rs 的 Host、Sample、Limits、Control、Failure、Report、Exit 与 drive.rs 的 run 保持唯一循环。run 覆盖了 Sample 自带的 cancellation。AG01-R2 复核旧循环全部操作、两种取消源、整批校验、部分结果、预算、执行次数以及跨角色独立性 |
| 同一循环决策的输入端口、harness/application-input-runtime-boundary.md 的队列及提交分工 | 运行中补充要求，结束当前工作后继续其他请求。提交一次，明确在何时被消费 | prepare 只在第一轮和工具批次后被调用，普通文本直接返回。AG02 验证单次与连续模式、补充和后续的消费顺序、没有采样余量时保留输入、失败后不重复执行。P03 负责可信准入、持久化与跨进程恢复。上游也区分投递与幂等提交，不能将排队当作已提交 |
| agent/loushang-agent-types.md 的事件与中止意图、decisions/accepted/ARD-022 的执行者责任 | 可辨认采样、流式预览、已提交提案、工具调度及实际结果，不能把断开视作进程结束 | display 只收 AI 增量，Host 自己知道 commit、execute，但缺少统一观察顺序。AG03 验证有序观察、失败及取消；P03 和 P07 另验工具进度、执行者身份、权限与终端重连 |

[旧 Agent01](../../reviews/agent/01-loop.md)的 D、I、I2、I3 都在 AG01-R2 重审。旧提案和临时原型已被当前公开类型和[循环设计](../../design/agent/01-loop.md)取代。I 的失败不结转，包含未知第二项、拒绝后重试、跨运行历史去重、截断和取消在内的 tests/agent.rs 十项及 examples/agent.rs 已在只导出 ai 和 agent 的临时工程复跑。编译使用 AI26 的裁剪清单和锁文件，移除上层组件。旧示例打印结果却不验证终态，本次补强。P03 复核 src/harness/runtime.rs 的实际消费者、历史裁剪、恢复配对和不可撤销副作用。
