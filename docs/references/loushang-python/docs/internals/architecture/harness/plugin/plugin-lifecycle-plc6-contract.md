# PLC6 · `coding.base` 的运行约束

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc6-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc6-contract.md)（机器辅助翻译）

## 首个原则

1. Coding Kernel 靴子没有可选的 Plugin，并且对一个缺席的工具，命令，Skill，提示词节，进程或 Provider 做出没有声明的表示。
2. 一个装配 Set 是惰性的 Product 策略请求。它不能安装，启用，选择，承认，发布，刷新，退役或删除一个 Plugin。
3. `PluginManagementService` 仍然是持久化唯一理想的状态命令决定权。现有的 Plugin 选择路径消耗一个已解决的理想状态；装配 Set 无法覆盖明确的禁用或删除。
4. 每笔贡献项仅按其现有的准确负责方：资源目录表示 Prompt/Skill，工具负责方表示工具定义，Session 命令负责方表示命令定义发布并退役。
5. 软件包，声明，负责方准入，Product 编译，代次，Model 输入和管理来源信息仍然是一个可重建的链条。
6. 兼容性适配器可以从负责方投影中转发读取，但不得选择，合并，注册，发布，刷新或处置同一对象。

## 装配套装

Product 识别出三个名字：

| 设定 | 平滑请求键 |
| --- | --- |
| `coding-minimal` | 内核加强制性 Harness 能力；无可选 Plugin |
| `coding-standard` | 最小加要求的 `coding.base` 和可选的 `coding.lsp.default` 挂载的 `on_demand` |
| `coding-architecture` | 标准加可选的 `coding.arch.default` 挂载 `on_demand` |

扩张发生一次，并产生带有精确扩展链的规范，指纹 Product 请求。它不是作为状态管理层而持续存在的，也不是 Runtime 配置管理层。后期的 Product 组装步骤在现有的选择决定权构造一个 `PluginSelection` 之前，将请求与准确的持久化管理快照和可用的经核实的软件包修订版本相交。

默认 Product 请求为 `coding-standard`。`coding-minimal` 从不默不作声地回落到直接内置的注册。选择一个集不能自定义一个已禁用 Plugin。第一方面默认安装，必要时通过 `PluginManagementService` 提交的是幂等的 Product 初始化命令，而不是特殊的选择分支。

## 提示词边界

强制内尔保留 Product 标识，领域目标，项目指令处理，risk/approval/Sandbox/workspace 上限，Session 和轮次正确性，transcript/compaction/artifact 语义，恢复，诊断信息，呈现策略并完成 Model 输入提交。

声明标准工具可以 read/write 文件，编辑代码或执行命令，加上工具特有偏好文本，属于被允许的 `coding.base` 提示词资源。工具的使用细节仍然来源于选定的工具定义。Kernel 必须在 `coding-minimal`、明确 `--no-tools`、禁用 `coding.base`、负责方准入失败和回滚下保持真实性。

PLC6A 最初作为影子目标曝光此分裂，同时保留兼容性提示词字节换字节。PLC6B 以原子方式将目录自主生产默认改为 Kernel，并通过目录代次提供标准碎片；两个片段没有发布间隔。PLC6E 删除了以前的 Coding 回滚选择器，因此兼容性提示词不能成为第二生产写入方。
