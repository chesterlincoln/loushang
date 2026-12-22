# H0 · Hosting 核心接口与约束

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/contract-model-h0.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/contract-model-h0.md)（机器辅助翻译）

## 设计目的

H0 创建了依赖安全扩展接口，后期的 Hosting 资源负责方可以在其上构建。它修饰不可变请求，结果，失败，观测结果和端口词汇，不执行进程的创建，端点的创建，文件系统的变更，环境发现或 Harness 迁移。

实现型为 `src/loushang/hosting/contracts.py` 型和 `src/loushang/hosting/errors.py`。公共接口由 `loushang.hosting` 导出。

## 物化后的启动契约

`ProcessLaunchRequest` 在建造后为不可变。它的校验是词典式的，副作用是免费的：

| 字段 | 契约 |
| --- | --- |
| `argv` | 非空字符串序列；`argv[0]` 是本地绝对的可执行文件路径；无 NUL；绝不是 Shell 字符串 |
| `cwd` | 非空绝对局部路径，无 NUL；校验不扩展家门、解锁或检查文件系统 |
| `effective_environment` | 串对的完整序列；名称是非空的，既不包含 `=`，也不包含 NUL，并且是大小写唯一；数值不包含 NUL |
| `streams` | 显式 stdin/stdout/stderr 模式; 父级流继承不能代表 |

空的环境是有效的，并完全表示没有环境变量。H0 从未合并 `os.environ`，解决 `PATH`，扩展 `~`，咨询 cwd 或应用 Product 默认值。后平台适配器可能会拒绝本地 OS 不能代表的请求；他们可能不会静默地削弱它。

## 租约与端口语义

- `LaunchPreparationPort.prepare` 返回一个由调用方负责的 `LaunchPreparationLease`。Hosting 在验证并关闭租约时会拥有它，但从未将其解释为授权或封装证明。
- `ProcessHostingPort.start` 在后期的进程生命周期宿主发布进程后将返回一个独家 `ProcessLease`。
- `ChildSessionHostingPort.start` 要么返回一个同时包含进程租约和宿主字节端点的 `ChildSessionLease`，要么两者均不返回。
- H0 保持 `ChildSessionRequest` 构造与任何有效的进程请求兼容。H4 子会话宿主在保留能力或获取资源之前拒绝未经支持的流地形；其 v1 端点要求 `stdin=CLOSED` 和 `stdout=DISCARD`，而 stderr 则仍然明确。
- 租约协议曝光生命周期操作但无职责归属转移，解脱，PID，生句柄，后端选择或重联接口。

这些是结构 Python 协议。H0 不使用运行时协议检查作为安全或生命周期证据。

## 失败与观测结果契约

`HostingFailureCategory` 是机制仅限。`preparation_rejected`，`spawn_failed`或 `cleanup_failed` 等类别没有声明，策略否认动作，Sandbox 封装成功，Worker 不健康或 Product 发布失败。

`HostingObservation` 有一个闭合的模式：组件，生命周期状态转换，绑定的不透明 owner/session/backend 标识符以及一个可选的有类型的失败类。它没有任意的映射，消息，环境，命令，路径，句柄，协议载荷或调用方领域字段。观测结果失败需要一个失败类别；非故障观测结果无法携带。

观测结果槽是可选的和不可拥有的。后期资源负责方必须防止下沉失败改变资源职责归属或跳过清理。

## 兼容性规则

当前的 `loushang.harness.workspace.process` API 仍然是权威，用于现有的使用方。H0 引入了不复——导出，变更引入了 Harness 运行时行为。后期的兼容性切片必须明确映射字段，保留当前默认不启用 Worker 关卡，并在任何使用方开关负责方之前证明等效清理。
