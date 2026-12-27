# R36-B · 只读取件和对照

[上游与反例](../../baseline/hosting/r36b.md) · [使用条件 B1–5](../../proposals/r36b.md) · [实现](../../../src/hosting/workspace/edit.rs) · [两轮评审](../../reviews/system/launch.md)

普通编辑器不会先取得本程序的保存锁。用户要确认一份数量 12 的建议，同时编辑器已保存数量 15。该项目如果无法保证[排他协作](16-save.md)，宿主应先说明不能覆盖，单独确认读取和制作对照件的许可。不得暗中切换为新建或调用可写工具。

## 独立调用

1. 用 Workspace::open_files 打开全部获准只读的输入。有私有目录时用原 WorkspaceRoots::workspace_files。存在可写邻件或检查命令时拒绝这两个新操作。不要为绕过拒绝删去依赖。
2. 用 copy_source 取出 Source，按其中的原文核准修改，原样保管请求和 Source。以原文 UTF-8 字节位置给出 Replacement。用原实例的 prepare_copy 得到对照全文。该字符串可被改写，不携带来源证明或发布资格。
3. 发生 Conflict 时停下核对现场与授权。取消、超限、撤权和读错均不给候选。结果可能在采样中就过时，交付前仍须核实权限、对象和接收人。仅在另获准展示历史建议时按照示例给出。未确认输出时先核查残件，禁止自动重发。

[运行示例](../../../examples/review_copy.rs)只用合成输入，标准输出为 `12 books`，错误流提示原件已变和未写回。不要把输出重定向到项目。宿主自行记录意图和取件结果，在展示真实内容时转义控制字符。

## 维护和验证

取源和版本复核与 [HOST05](06-edit.md) 共用。授权条件在各入口单独检查，避免给读取者返回 Plan。recheck 先应用锚点、再核对全部输入指纹。Source 字段私有且核对实例，采样总量含原件，故扣除原长再加候选长度。仍受原文件和总量预算限制。没有新增持久格式、依赖、后台任务或文件锁。普通项目准入、审批、跨会话交付及 R37 归属另验。

从 Cargo 根运行 [隔离脚本](../../../scripts/check-review-copy.sh)，要求 Linux x86_64、本地临时目录、procfs、/dev/full、Rust 工具链与离线依赖。下游只依赖 Hosting 子集和 tempfile。[公开测试](../../../tests/review_copy.rs)含同文换对象、跨实例、授权和预算。[内部时序](../../../src/hosting/workspace/edit/tests.rs)及[读取故障](../../../src/hosting/workspace/read_faults.rs)核对读后晚写、部分读取失败与读取期间撤权。脚本同时检查示例输出、写满和误引上层，退出时清理临时工程。
