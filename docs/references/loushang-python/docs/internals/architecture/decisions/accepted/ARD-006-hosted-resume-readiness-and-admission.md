# ARD-006 · 在同一产品绑定内管理托管会话恢复与准入

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)（机器辅助翻译）

## 决策问题与约束

在当前执行环境尚未就绪时，Hosted 或 LMUX 客户端如何展示已持久化的 Coding Session？两个客户端同时访问、连接重建或服务重启时，如何保证同一个 Session 始终由唯一的权威组件管理？

恢复契约要求嵌入式和托管在其标识作用域(RES-FR-04)内共享兼容性和继续执行语义，并要求只读开口生产不决定权副作用(RES-NFR-01)。在准备、失败、切换和重试期间，待处理的输入必须保留目标 Session 和载荷。

现有 `apphost/runtime.py` 管理进程内的规范活动绑定。`appservice/execution_registry.py` 管理已受理的执行及服务实例内有容量上限的提交台账。`appservice/runtime.py` 从 `start_turn` 返回 `AckV1`。Coding 的 Product 轮次端口目前在原操作结束后返回 `None`。`coding/hosted_catalog.py` 要求使用规范的 Hosted 标识，不会隐式接管普通 Embedded 文件。这些是当前代码已具备的行为，并不意味着已有后台激活队列。

## 决策及其适用范围

对于给定的 Product 连续性标识，AppHost 只能创建或附着到一个规范活动绑定。新持久化的 Session 可以先公开 Product 标识、只读历史快照、就绪状态、订阅和关闭操作，暂不激活执行运行时。并发接入的两个客户端等待同一个作用域内的同一个工厂任务。准备和后续激活都是该绑定的内部状态，不改变其键、代次、附着标识或负责最终关闭的对象。

AppService 使用一个带有历史验证的狭义 Product 投影，激活就绪状态，pending/committed 输入事实，带类型的理性代码以及稳定的 ID 查找。它保留了控制器，附着和执行准入职责归属，并且不导入 Coding 计划，Harness 规划者或者插件关系图内部。AppServer 只拥有分帧和传输。现有实时会话附加或重联；它们不重复磁盘恢复。客户端拆卸本身不关闭服务端 Product Session。

执行注册表继续管理 `ACCEPTED` 和终态。准备中属于 Product 的子状态，不能证明消息已提交或模型调用已开始。只支持 Ack 的旧客户端沿用原操作完成和报错的时机。不得将较早的 Ack 重新解释为持久化提交确认。若该客户端无法表达确认或重试契约，准入时返回带类型的“不支持”原因。

因此，Session 快照号载有带类型的号划界案模式。`legacy` 是默认，并保留了原有的 App v1 传输形状；普通会话保留其现有的 `start_turn` 路径和客户端即时清除草稿，即使连接也谈判执行。延迟或只读恢复绑定只能通过一个明确的执行配置来释放可选的 `submissionMode: execution` 字段。有能力的客户端然后通过稳定的执行台账直接提交，并在验收之后才能清除准确的草稿。在新恢复上更古老的严格解码器失败时拒绝操作仅快照，而不是将长时间运行的遗留的 Ack 当作稳定准入处理。平台在被接纳的历史之外第一写入方边界保留了他们现有的旧版-ID 托管恢复和旧版快照模式。

新客户端生成稳定的逻辑输入 ID，并在 Product 报告持久化结果之前保留冻结的文本。重新连接后，先按当前读取权限查询 Product 的权威存储，查找该 ID 及对应的模型尝试。查询返回 `committed`、`not_committed_verified`、`unknown` 或 `conflict`。服务实例变化、内存台账缺失或扫描未完成，都不能证明记录不存在。只有确认记录不存在且目标的祖先链未改变，才能重新接纳同一输入。控制权移交后，旧控制器不得再修改状态。新获授权的控制器须显式查询或完成已接受工作的收尾。

客户端视图目标与执行目标不同。预览 B 不重定向 A 运行轮次。待决案文属于 B 类，显然仍未获得同意；在 B 的提交之前返回 A，可在生命周期负责方之下取消待定的输入。B 的提交之后，仅返回变更呈现。快照和事件投影通过 A_B_A 保留目标 Session 和代次隔离标记，分离，重联和失败。失败的 `/resume` 候选项保留了先前活动的 Session 及其文本职责归属。

托管模式下若要沿用同一个 ID 继续写入，必须具备规范 Hosted 标识。只有 Product 身份而无该标识的普通 Embedded 文件，可以列为可读迁移候选项，但不得隐式接管。Product 身份未知或冲突时，绝不能推定文件属于 Coding。
