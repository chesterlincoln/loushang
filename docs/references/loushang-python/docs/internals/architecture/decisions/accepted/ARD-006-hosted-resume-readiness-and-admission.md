# ARD-006 · 在同一产品绑定内管理托管会话恢复与准入

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md)（机器辅助翻译）

## 决策问题与约束

托管或 LMUX 客户端在目前执行环境准备就绪之前如何显示一个持续存在的 Coding Session，而两个客户端重新连接，服务重启继续使用一个规范 Session 决定权？

恢复契约要求嵌入式和托管在其标识作用域(RES-FR-04)内共享兼容性和继续执行语义，并要求只读开口生产不决定权副作用(RES-NFR-01)。在准备、失败、切换和重试期间，待处理的输入必须保留目标 Session 和载荷。

Current `apphost/runtime.py` 拥有规范进程本地实时绑定；`appservice/execution_registry.py` 拥有被接受的执行，并有限定范围的服务实例提交台账。`appservice/runtime.py` 从 `start_turn` 返回 `AckV1`；Coding 的 Product 轮次端口目前在原操作之后返回 `None`。`coding/hosted_catalog.py` 要求规范托管标识，并不默示采用普通的嵌入式文件。这些是来源当前事实，不是现有的背景激活队列。

## 决策及其适用范围

AppHost 为给定的 Product 连续性标识创建或附加一个规范实时的绑定。新的坚持 Session 的绑定可能最初暴露 Product 标识，只读历史的快照，就绪状态状态，订阅和关闭，而它的执行运行时仍然没有激活。两个并发客户端等待相同的范围工厂任务。准备和后来的激活是同一种绑定的内部状态；它们不会取代它的键，代次，附着标识或者最后关闭的负责方。

AppService 消耗一个带有历史验证的狭义 Product 投影，激活就绪状态，pending/committed 输入事实，有类型的理性代码以及稳定的 ID 查找。它保留了控制器，附着和执行准入职责归属，并且没有导入 Coding 计划，Harness 规划者或者插件关系图内部。AppServer 只拥有分帧和传输。现有实时会话附加或重联；它们不重复磁盘恢复。客户端拆卸本身不关闭服务端 Product Session。

执行注册表型机车保留了 `ACCEPTED` 型和终端状态职责归属型机车。准备是 Product 子状态，而不是证明一个消息被执行或者模型调用开始。仅 Ack 型的旧客户端保持其原有的操作完成和错误定时；没有更早的 Ack 被重新解释为持久化提交确认。如果无法代表客户端的确认或重试契约，准入返回一个不支持的有类型的原因。

因此，Session 快照号载有有类型的号划界案模式。`legacy` 是默认，并保留了原有的 App v1 传输形状；普通会话保留其现有的 `start_turn` 路径和客户端即时清除草稿，即使连接也谈判执行。延迟或只读恢复绑定只能通过一个明确的执行配置来释放可选的 `submissionMode: execution` 字段。有能力的客户端然后通过稳定的执行台账直接提交，并在验收之后才能清除准确的草稿。在新恢复上更古老的严格解码器失败时拒绝操作仅快照，而不是将长时间运行的遗留的 Ack 当作稳定准入处理。平台在被接纳的历史之外第一写入方边界保留了他们现有的旧版-ID 托管恢复和旧版快照模式。

新客户端生成一个稳定的逻辑输入 ID 并保留被冻结的文本直到 Product 报告持久化结果。将 ID 及其模型尝试的 Product 决定权存储先重联为查询，当前改为授权。查找返回 `committed`，`not_committed_verified`，`unknown` 或 `conflict`；服务实例变更，缺少内存中台账或者未完成的扫描不能意味着缺席。只有经核实的缺失，且目标祖先不变，才能重现同输入中的准入。控制器被旧的控制器收购隔离标记变更；新的控制器明确为查询或结算已接受的工作。

客户端视图目标与执行目标不同。预览 B 不重定向 A 运行轮次。待决案文属于 B 类，显然仍未获得同意；在 B 的提交之前返回 A，可在生命周期负责方之下取消待定的输入。B 的提交之后，仅返回变更呈现。快照和事件投影通过 A_B_A 保留目标 Session 和代次隔离标记，分离，重联和失败。失败的 `/resume` 候选项保留了先前活动的 Session 及其文本职责归属。

托管同 - ID 可写继续执行需要规范托管标识。Product - 已知的普通嵌入式文件，没有这个标识可以显示为可读的迁移候选项，但这个决策并不含蓄地采用它们。Product - 未知或相冲突文件从未被猜测为 Coding。
