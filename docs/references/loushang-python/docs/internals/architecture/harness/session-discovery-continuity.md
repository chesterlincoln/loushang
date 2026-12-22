# 会话发现与延续

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-discovery-continuity.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-discovery-continuity.md)（机器辅助翻译）

阶段 5A 将本机存储中的会话呈现给 Product 用户，不另建 Session 存储。仍以 Transcript JSONL 和 Session Blob 中的权威数据为准。发现功能只提供有界的只读投影。Continuity 沿用 Product 和 OEM 现有的提供方接口。恢复与导入事务仍由会话记录生命周期组件独占管理。

## 决定权和来源

默认 Coding Product 声明一个规范来源和两个兼容性来源：

| 来源 | 来源 | 模式 | 含义 |
| --- | --- | --- | --- |
| `sessions.global` | `global` | 规范 | `$LOUSHANG_HOME/data/sessions` 可写决定权 |
| `sessions.cwd_compatibility` | `cwd` | 兼容性 | `<cwd>/.loushang/sessions` 只读发现 |
| `sessions.home_compatibility` | `home` | 兼容性 | `$LOUSHANG_HOME/sessions` 只读发现 |

其他被接纳的来源使用相同的 `SessionDiscoverySource` 契约，并获得稳定的 `source_id`，来源，模式和优先级。可见度从不给决定权写。恢复一个兼容性会话记录使用现有的复制第一导入操作：Blob 对象首先发布，规范会话记录提交第二，来源保持不变，没有目的地被覆盖。

## 读取模型

每个选定的摘要带有 `SessionDiscoveryMetadata`：

- `SessionLocator` 识别出准确的来源，会话 ID，会话记录路径，并观测到修订版本；
- `origin` 和 `mode` 解释为什么 Session 可见；
- `health` 是 `available`，`legacy`，`needs_attention` 或 `conflict` 的一种；
- `aliases` 是所选决定权的字节同声拷贝；
- `conflicts` 是相同的 - ID 候选项，其确切的平等性无法被证明。

CLI JSON 投影保留了这个结构。TSV 仍然是稳定的五柱兼容性投影；来源信息只在 JSON 中可用，因此其列数从不按照选定的行变更。

## 合并和选择规则

候选项由会话 ID 分组。规范模式胜选择负；在一个模式范围内，宣布来源优先和稳定的来源标识决定顺序。复制文件通过不跟随描述符进行对比，严格汇总比较绑定。准确的拷贝成为别名。变化的，不安全的，超大小的，无法读取的或者赛车候选项被猜想不是相等的，因此成为冲突。

当只有兼容性来源不同意且没有规范 Session 存在时，冲突仍可辨别为诊断，但不能被不透明 ID 恢复或删除。CLI 解析和连续性 Provider 都拒绝。规范 Session 一旦存在，则仍为权威：更改后保留的兼容性副本报告为 `needs_attention` 与冲突来源信息，但不能否决规范恢复。明确存在的路径仍然是故意的精确来源导入请求，并不依赖于模棱两可的发现查找。

兼容性根目录和会话记录候选项不通过符号链接或 Windows reparse points 跟踪。指数变更仍限于规范决定权；兼容性索引只读取。

## Product 投影

Harness 指数化的 Session 提供商项目发现健康进入普通的 TUI 采样器。它拥有摘要和预览修订版本，冲突与删除资格以及有界限的资产检查。Coding 提供商增加了历史 Product 标识和 CompositionSet 信息，在有经过核实的选定历史时增加了请求恢复规划信息。预览在观察历史和资产后重新检查已索引的来源。

- 规范健康会话保留现有的紧凑呈现；
- 兼容性会话显示其来源和 `Legacy` 状态；
- 未解决的兼容性冲突仍然明显，具有 `Conflict` 状态；
- 规范会话带有漂流兼容性拷贝显示 `Needs attention`；
- 选定的预览报告为存储来源，compatible/conflicting 副本和持久化资产健康。

资产检查是故意的选择 -- -- 范围界定和严格限定。列表路径从未装入图像字节。预览只接受一个有边框的会话记录，盖子的引用计数，并验证 Session Blob 职责归属和对象元数据，而无需散开图像内容。它在对象存在时会报告 `partial`，因为完整的内容完整性仍然是单独绑定的模型调用还原路径的一部分。超大小或赛车预览报告 `unavailable` 而不是屏蔽选择器。

连续性摘要为每个目标动作发布广告。兼容性目标仅暴露激活；规范目标也可能暴露在删除中。规范删除在解开会话记录链接前公布现有的会话标识墓碑。发现参考墓碑如此保留兼容性副本，无法静默复活明确删除的 Session。

## Plugin 边界

`SessionDiscoverySource` 只表示本机文件系统中的值。它既不是通用插件标识，也不隐含文件系统访问权限。5A 运行时显式批准各根目录，对每个根目录实施相同的有界读取策略，且不跟随符号链接。远程、存储在数据库中或由插件管理的 Session 必须通过 `ConversationProviderBinding` 和 Continuity 提供方接入，返回可移植的摘要和不透明目标，不得伪造本地路径。后续插件可以提供绑定、元数据、健康检查和展示方式。以下职责仍由 Harness 承担。

- 规范决定权选择；
- 标识和修订版本校验；
- 准入预算和无尾随策略；
- 复制第一提交、取消和恢复；
- 删除墓碑和正切开证据。

[阶段 5D 变更基础](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/continuity-mutation-phase5d-contract.md) 让一个 Provider 为自己的准确不透明目标修订版本提议一个带类型的删除计划。[安装了第5E 阶段生命周期](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/continuity-mutation-phase5e-contract.md) 将计划绑在一个持久化 Product 日志上，密封的 Plugin 代次，启动恢复和一个明确 Coding 决定权注入。Product 授权和收尾保持分离，没有 Plugin 收到不受限制的路径删除或会话记录写侧门。

5B 阶段执行便携式，只读所有者基础：限定 query/preview 记录，精确激活字节，Product 桥进入舟会话记录生命周期，提供意识过滤以及 stale-results 失效。它故意不建造或注册安装的 Plugin 提供方。后期路径必须消耗已敲定的 Plugin 选择，负责方准入，持久化激活审批，已核实的组件宿主构造以及一个撤销安全决定权租约，而不是接受原始可调用对象或自沉信任事实。规范边界为 [可移植连续性 Provider 基础层](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/continuity-provider-phase5b-contract.md)。安装的只读 Plugin 路径由 [阶段5C 生命周期基线](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/continuity-provider-phase5c-contract.md) 执行，包括精确负责方准入，经核实的构造，密封进程发布，安全撤销恢复和软件包清理移交。所有变更贡献都留在第5B 和第5C 阶段之外。
