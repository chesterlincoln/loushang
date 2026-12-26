# H08 · 新建会话不能接管历史

[操作与失败](../../proposals/session-creation.md) · [复核](../../reviews/harness/creation.md)

核对 zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture/harness。session-command-pack-boundary.md 分开 new、resume、fork 和 branch，由生命周期层负责新建与恢复，产品提供工作区及装配策略。conversation-persistence-refactor.md 提出新键下头部和初始记录原子可见。后者是设计依据，不宣称上游已全线兑现。未取 Python 源码、测试或示例。

对应 [J04 和 J19](../system/practice.md)。Rust 43a05bd1c 的 Session::open 在标识存在时会装入旧版，若恰有未结束轮次还会写 Interrupt。先查目录再 open 也无法防止同名并发创建。H06 已有按原选择接管的入口，但无法表达绝不接管的意图。分支还需要来源和可选祖先的原子写入，复制旧日志可能带出原授权与未结清责任，本次不开放。

本节点提供受信宿主确认新建后的空会话。取消草稿不调用此入口。提交时机、同名工程的工作区区分、请求号持久去重、多端切换、首条消息与应用层身份映射待 P07/P08 联验。HIN01 拟采用独立队列文件，须拒绝沿用遗留队列的标识。
