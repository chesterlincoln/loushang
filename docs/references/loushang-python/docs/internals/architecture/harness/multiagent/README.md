# Loushang Multi-Agent Architecture

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/multiagent/README.md)

## Core Invariants

所有组件与注入缝必须遵守的不变式（产品/OEM 可定制策略，不可改写
这些语义）：

1. **不写第二套 agent loop**：子 agent 本体是 `run_agent(AgentRunSpec)`
   的 prepared run 重入。
2. **默认隔离，显式共享**：子上下文默认全隔离；任务注册穿透 root；
   审批冒泡到 root 交互出口。
3. **全异步 + 通知**：无同步 spawn；结果经完成通知到达；wait 等自己
   input 的 activity，不轮询子状态。
4. **先状态后收尾**：有界 workspace snapshot/capture 属于终态 payload
   物化；无论物化成功、失败或超时，随后都必须提交终态事实。清理/汇总仍
   在终态之后，失败不反转状态。
5. **open / closed 区分**：close 后不可寻址；open 的 idle/终态 agent
   可被消息唤醒。
6. **fork 的确定性**：同一 transcript watermark、档位与过滤规则产生
   相同的语义历史；已渲染字节前缀可用时用于 prompt cache 优化，无法
   提供时不阻塞正确的 fork。
7. **机制写死、策略注入**：上限值、过滤规则、通知模板、纪律文本等
   是产品/OEM 注入缝；组件语义不变式不是。

## Relationship To Other Subsystems

- `loushang.harness`：本目录归属其中；复用其 `run_agent`、
  `HostInputQueue`、Agent mailbox、`ApprovalRequest`、transcript（fork 历史源）、
  host lifecycle 编排。
- `loushang.agent`：提供 agent loop 与稳定原语；multiagent 不扩大其
  内核语义。
- `loushang.method` / `loushang.harnesswork`：业务态编排层；method 角色可
  编译为 agent 类型（装配层职责），work 可消费 agent 树事实做业务
  投影——multiagent 不依赖它们。
- `loushang.channel`：承载其明确接纳的 Work/runtime-view 订阅与投影；
  multiagent 的事实经装配层投影后才可能进入 Channel。远端 Agent RPC、
  job 和 managed-worker transport 不属于 Channel。
- 产品装配层（coding / design / …）：注入类型注册表、策略参数、
  事件消费者、审批出口；决定工具面暴露范围。
