# HOST01 · 等待者离开后的受限命令

[用户工作 J24](../system/practice.md) · [工作区基准](README.md) · [公开契约提案](../../proposals/hosting-lifetime.md) · [重审](../../reviews/hosting/lifetime.md)

P03.2 和 P06.1 的前提是用户能确认一次已批准检查的结果。任务 B 切端、任务 C 丢回执时，调用方可能只来得及等待一小段时间。只要执行宿主仍在，原执行者就要排空输出、执行超时或停止、回收资源。下次等待必须找到同一次检查。丢弃等待本身没有发出停止命令，也不能用来证明进程已退出。

## 现行依据与范围

[上游 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 的设计和公开协议，路径相对该目录。与旧 W01 相比新增 ARD-022 核对。未读取 Python 测试、示例或实现。

| 证据和成熟度 | Rust 应保留的约束与差异 |
| --- | --- |
| `hosting/README.md`、`hosting/requirements.md` HOST-FR-001/002，已接受、部分实现 | 固定程序、参数、环境、流及工作目录。启动前占位，单一执行方持有进程、输入副本、输出和回收责任。上游并非全部运行路径都已切换 Hosting |
| `hosting/process-lifetime-host-h1.md`，已实现的 Fake；`hosting/process-platform-h2.md`，已实现的平台适配 | 取消、退出、超时共同观察同一次退出。先请求停止，等待有界，再终止残留、回收、关闭和释放。任一步失败仍做其余安全步骤。主进程退出、管道关闭均不能单独证明树已清理。Rust 要验证既有 Linux PID 命名空间的实际行为，不能以其他平台或 Fake 代替 |
| `decisions/accepted/ARD-022-command-execution-lifetime.md`，已接受并有受限实现；`harness/command-execution-progress.md`，分入口证据 | 等待期限与执行期限分离，单停不等于整轮取消，子进程不读取宿主输入。会话审批、请求去重、输出订阅和模型结果配对在上层。此节点只交付执行方独立存活、停止和核实的先决条件 |

## Rust 基线与可复现问题

Rust `8cbda4bbac483e5a7b7a0100012e04e4340b0ee7`。

- [W01](../../design/hosting/01-workspace.md) 和 [Workspace::execute](../../../src/hosting/workspace.rs) 消费单次 Plan，校验配置与快照，借用调用者的取消信号。只要调用者持续等待，已有并发输出、超时与取消路径。[隔离执行](../../../src/hosting/isolation.rs) 固定 bubblewrap、只读副本、空标准输入、两路各保留 64 KiB，继续排空。保留这些安全前提。
- 子进程、输出和临时目录的持有者都是当前调用 future。future 被丢弃时依赖 kill_on_drop，失去原结果及可等待的回收者。等待代码没有覆盖全部排空过程的独立收尾期限。不能从此推断一定残留进程。
- 独立工程 `old/tests/dropped.rs` 使用公开接口执行两秒 sleep，150 毫秒后仅停止等待，然后尝试写同一工作区。沙箱内首次返回 Isolation，不能证明缺陷。在允许 bubblewrap 的同机环境复验，同一写入被接受，且无渠道确认原执行结束，见 `red.log`。这是可观察的冲突窗口。原 [测试](../../../tests/workspace.rs) 覆盖持续等待取消、超时、无效字节和子进程，原 [示例](../../../examples/workspace.rs) 走完整等待，均未暴露此窗口。
- [Coding::perform](../../../src/production/coding.rs) 按原接口等待，遇到 Unknown 上报 Unresolved。其余错误当作一次失败。保留此区别。Hosting 不能自行签发审批，不能推断失败后可重新执行。

后续分工仍属必交。P03 核对准入、版本、撤权、会话命令身份、日志与冲突。P02/P03 核对长等待让出、补充指令、结果单次交付。P06 接入真实仓库命令和诊断。P07/P08 独立验证托管断连、接管、定向停止、输出订阅和重启核实。HOST01 不改变授权、端侧协议、命令种类和并行度，不承诺进程崩溃后重连原生句柄。
