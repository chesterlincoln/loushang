# 工作区操作

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/workspace-operation-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/workspace-operation-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.workspace.operations` 负责：

- `OperationResult` 和 `resolve_operation` 用于处理同步或异步后端结果。
- `ReadOperations`；
- `WriteOperations`；
- `EditOperations`；
- `LsOperations`；
- `FindOperations`；
- `GrepOperations`；
- 组合后的 `ToolOperations` 协议。
- `LocalToolOperations` 和 `LOCAL_TOOL_OPERATIONS`。

这些通用契约通过对应的 Harness 模块对外公开。

本地后端只提供文件系统操作机制，本身不限定访问范围。它针对调用方提供的路径读取、写入、创建或列举目录、遍历文件。后端不选择允许访问的根目录，不解析相对产品目录的路径，不申请审批，也不判断操作是否安全。

## 由 Product 负责的行为

Coding 保留了工具描述，它的默认包，Coding 路径输入策略，审批和风险策略，AI image/content 投影以及用户化的结果文本。`loushang.coding.tools.operations` 被删除；所有使用方导入直接使用 Harness 操作负责方。

## 依赖方向

目标方向是：

```text
coding tool pack and product policy
  -> loushang.harness.workspace.operations
```

Harness 模块不得导入 Coding，方法，工作，TUI，AI，提供商或产品软件包。顶级 `loushang.harness.__all__` 中不加入操作符号。

## 范围之外

此迁移不为：

- 选择默认产品工具；
- 重新引入 Pi 式兼容性适配器；
- 移动工具取消或信号语义；
- 转移文件修改操作的排队或路径规范化职责；
- 定义工作区根目录、沙箱策略、审批策略或默认工具；
- 变更 sync/async 后端行为或文件系统编码为行为。

路径 canonicalization and 变更排队是这个操作负责方动作中的不在范围内的事项，不是永久 Coding 职责归属决策。他们随后的负责方动作由 [Workspace 路径与变更边界](workspace-path-mutation-boundary.md) 定义。
