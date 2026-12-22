# 工作区路径解析与变更

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/workspace-path-mutation-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/workspace-path-mutation-boundary.md)（机器辅助翻译）

## 路径引擎决策

`loushang.harness.workspace.paths` 负责：

- `PathNormalizer` 和 `PathVariantProvider` 契约；
- 用于当前用户 `~` 扩展的 `expand_user_path`；
- 调用方的 `resolve_path_from_cwd` -- -- 供应相对路径解析；
- `resolve_workspace_path` 作为可配置的解析引擎；
- `canonicalize_workspace_path` 为稳定的绝对值路径标识；
- `normalize_unicode_spaces` 作为输入的选入正常化器；
- `user_input_path_variants` 作为 macOS 截图间隔的选入提供商，Unicode NFD，卷曲引号以及组合变体。

引擎本身无法使产品语法或更正策略。调用方选择常态和变体提供方。已正常化的候选项先试；仅在候选项不存在时才检查可选变体。

提尔德扩张和调用方提供 `cwd` 解析是机制。他们不准许文件系统访问或选择允许的工作区根目录。Product 策略必须在受保护的操作执行前验证已解决的路径。

## Product 路径策略

Coding 的产品工具包选择其接受的输入语法和任何默认的规范化或变体提供商。旧的 `coding.tools.path_utils` 适配器被删除；通用调用方导入直接的 Harness 路径引擎。

## 变更队列决策

`loushang.harness.workspace.mutation_queue` 负责：

- `with_file_mutation_queue`；
- `run_with_file_mutation_queue`；
- 的规范路径锁注册表和清理机制键。

队列则使用 `canonicalize_workspace_path` 和 `loushang.harness.workspace.operations.resolve_operation`。它将一个规范绝对路径的工作序列化，同时允许不同的路径独立进步。它没有决定操作需要哪个序列化或者是否允许变更。

## 外观接口删除

`loushang.coding.tools` 不重现导出路径或变更辅助函数。没有 Coding camelCase 别名；调用站点使用具体 Harness API。

## 依赖方向

目标方向是：

```text
coding tool pack and path policy
  -> loushang.harness.workspace.paths
  -> loushang.harness.workspace.mutation_queue
  -> loushang.harness.workspace.operations
```

Harness 路径和变更模块不得导入 Coding，方法，工作，TUI，AI，提供商或产品软件包。没有路径或变更符号加入到顶级 `loushang.harness.__all__` 中。

## 范围之外

此迁移不为：

- 定义工作区根目录、沙箱权限、审批或变更的策略；
- 选择具体产品工具成员关系；
- 使 `@` 前缀为 Harness 默认；
- 使 Unicode 或平台更正辅助函数具有强制性；
- 将 Pi 式别名移入 Harness 或 Coding；
- 变更 Coding 路径解析顺序，队列并发或清理行为。
