# R31-B · 把会话选择交给真实治理入口

[会话选择现状](r31.md) · [本地选择设计](../../design/harness/36-tool-selection.md) · [候选契约与验证](../../proposals/r31-binding.md) · [R31–34](../../work/01-runtime.md)

用户在资料归档前关闭工具，之后又复位。模型可以重新提出归档请求，但旧请求不能借这次复位进入执行。若在批准前后失联，恢复者还需要知道原决定、是否已有执行结果和谁负责核实。

## 上游依据

核对 [zhnt/loushang 的 lane/gui 工作树](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f)，提交 `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`，docs、src 未见未提交变更。沿用 [R31-A](r31.md) 已核的架构和术语。下表为设计与公开协议摘意，未取 Python 版 Tests 或 Examples。

| 原始材料 | 对本片的约束 |
| --- | --- |
| [工具治理状态与决策](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/tool-governance.md#L3-L91) | 有序计划还要受模型、工具模式和预算限制。曝光、调用检查与批准各自有效。既有产品的正向清单仍在迁移，目标架构不能视为已普遍实装 |
| [登记端口](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/src/loushang/harness/session/tool_runtime.py#L30-L83) 和 [用户意图编辑](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/src/loushang/harness/capabilities/tool_intent.py#L714-L750) | 名称、定义、来源、执行材料和登记所有者有各自的接口。修改登记与手动开关需要不同权限。完整替换核对预期修订 |
| [作用域、换代与并发](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/tool-governance.md#L677-L860) | 完整替换属于相应范围的完整持有者。每次模型调用使用冻结的绑定，不按名称转投新一代。立即变更须取消并等待交还。强制撤权阻止新启动，对已启动者保留终止和清理责任 |
| [持久化与恢复](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/tool-governance.md#L862-L948) | 持久产品须先提交再发布，恢复精确的默认档和意图，按新装配重新规划。历史计划只能作证。分支按截点复制值，子任务重新确定上界。审计沿用已有模型调用事实 |

## Rust 起点

基准 `bffa6c0fa246eb0bfa51875ea6bd782fa9fe6217`。本片仅取提交树，排除 HR25 及其他在途工作。

- [D8 和 I11](../../reviews/system/launch.md) 通过的是 A 的本地选择。A 的 [Selection](../../../src/harness/tools.rs) 保留一个写者和不可伪造的进程内快照，尚未决定谁能发布或运行。D8 [旧试验](../../../prototypes/r31/driver.rs)只在出现工具消息时核对拒绝内容。外层成功与计数没直接断言模型收到了它。把该分支生成的最终文本替换为其他文本后，原计数仍成立，新断言失败。恢复原回执后通过。
- [G02 反例](../../design/harness/35-tool-consumer.md#失效边界)表明恢复相同定义和产品修订会恢复原调用键。[Product 与 Run](../../../src/harness/governance.rs)负责领域检查、审批、实际执行与结清。调用键已覆盖协议 ID、名称、参数、签名和产品修订，缺的是权威会话实例与选择代次。不能让每个产品自行模拟会话换代。
- [运行桥](../../../src/harness/runtime.rs)已有采样、记录、提交和工具续轮的唯一 Agent 路径。按产品投影工具和提示，记录入口传递产品修订；[AI 校验](../../../src/ai/invoke/validate.rs)检查模型能力、消息配对和模式。[Session](../../../src/harness/session.rs)在重开时中断未结束工作，[ExecutionRecovery](../../../src/harness/session/recovery.rs)让原执行方在写者释放后领取一次报告责任，[结清](../../../src/harness/session/settlement.rs)核对原存储与历史前缀。任何新选择都不能覆盖这些事实。

现有 API 允许受信使用者直接构造 Run 和写 Session。新增受管入口只能约束实际交给它的写者与产品。AppHost 迁移、受信主体验证、插件所有者租约、跨重启意图和在线撤销仍要单独验证。旧接口保留原用途，禁止托管宿主在失败时回退到旧接口。
