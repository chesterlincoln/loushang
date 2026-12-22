# Loushang 多 Agent 架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/multiagent/README.md)

## 核心不变量

所有组件与注入缝必须遵守的不变式（产品/OEM 可定制策略，不可改写
这些语义）：

1. **不写第二套 Agent 循环**：子 Agent 本体是 `run_agent(AgentRunSpec)`
   的预备运行重入。
2. **默认隔离，显式共享**：子上下文默认全隔离；任务注册穿透至根 Agent；
   审批向上转发至根 Agent 的交互出口。
3. **全异步 + 通知**：无同步创建子 Agent；结果经完成通知到达；wait 等自己
   input 的 activity，不轮询子 Agent 状态。
4. **先状态后收尾**：有界 工作区快照及捕获 属于终态载荷
   物化；无论物化成功、失败或超时，随后都必须提交终态事实。清理/汇总仍
   在终态之后，失败不反转状态。
5. **open / closed 区分**：close 后不可寻址；处于打开状态的空闲或终态 Agent
   可被消息唤醒。
6. **上下文分叉（fork）的确定性**：同一会话记录水位线、档位与过滤规则产生
   相同的语义历史；已渲染字节前缀可用时用于提示词缓存优化，无法
   提供时不阻塞正确的上下文分叉。
7. **机制写死、策略注入**：上限值、过滤规则、通知模板、纪律文本等
   是产品/OEM 注入缝；组件语义不变式不是。

## 与其他子系统的关系

- `loushang.harness`：本目录归属其中；复用其 `run_agent`、
  `HostInputQueue`、Agent 邮箱、`ApprovalRequest`、会话记录（分叉历史来源）、
  宿主生命周期编排。
- `loushang.agent`：提供 Agent 循环与稳定基础构件；MultiAgent 不扩大其
  内核语义。
- `loushang.method` / `loushang.harnesswork`：业务态编排层；Method 角色可
  编译为 Agent 类型（装配层职责），Work 可使用 Agent 树事实做业务
  投影——MultiAgent 不依赖它们。
- `loushang.channel`：承载其明确接纳的 Work/运行时视图订阅与投影；
  MultiAgent 的事实经装配层投影后才可能进入 Channel。远端 Agent RPC、
  作业及受管 Worker 传输 不属于 Channel。
- 产品装配层（coding / design / …）：注入类型注册表、策略参数、
  事件消费者、审批出口；决定工具面暴露范围。
