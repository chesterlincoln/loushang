# 工作区与命令执行基准

上游 [lane/gui 0ab5bc1c26d9 的架构资料](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture)。以下四份文件在参考版 a52b07cee197 与本次基准间无变化。

- harness/workspace-tool-pack-boundary.md 将读、写、编辑、命令、差异和结果截断的复用逻辑放在通用工作区工具包。Rust 由 Coding 选用领域操作、决定验收方法，复用受限文件访问与进程机制。
- harness/sandbox-runtime-boundary.md 记录了从授权、执行到注入沙箱后端的分工。运行环境只由宿主选择。产品、插件和模型不能选择本机任意路径或要求无隔离模式。
- hosting/requirements.md 的 HOST-FR-001 至 003 要求显式参数、目录、环境、唯一生命期所有者和端点继承控制。V1 聚焦本地短任务，不提供交互式 shell 和子会话通道。命令在独立快照运行，达到限制必须终止和回收。
- hosting/process-lifetime-host-h1.md 说明内存宿主的验证不等于真实进程所有权。Rust 独立验证用户可见的取消、超时、权限和输出截断。Linux 上以独立 PID 和网络命名空间为硬条件，系统不支持时拒绝运行。

缺口是原文无法证明本机内核、发行版和当前用户允许沙箱。须在实际宿主验证，不能用无隔离的成功代替。当前不承诺 Windows、macOS 或容器内可用。
