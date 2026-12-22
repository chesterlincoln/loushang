# 资源的来源与追溯

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/resource-provenance-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/resource-provenance-boundary.md)（机器辅助翻译）

## 设计决策

Harness 分别提供资源来源记录和资源诊断工厂。

- `loushang.harness.resources.source` 定义 `SourceInfo`、`SourceScope` 和 `SourceOrigin`。
- `loushang.harness.resources.diagnostics` 定义 `resource_diagnostic`。

`SourceInfo` 的路径表示采用泛型。Harness 原样保留适配器提供的路径和基目录值，不指定文件系统或序列化形式。Coding 命令接口可以使用 `SourceInfo[str]`，扩展运行时接口可以使用 `SourceInfo[pathlib.Path]`。无论产品接口选用哪种路径表示，底层都使用 Harness 定义的同一组类。

`resource_diagnostic` 接收代码、消息、可选的来源路径、资源标识、不透明的来源类型字符串和通用元数据，将其映射到 `loushang.harness.diagnostics.types.DiagnosticDraft` 的 `details`。Coding 的资源类型、资源检查阶段和来源的分配规则、修复提示及展示策略均不由 Harness 定义。

## 兼容性

工厂和来源记录是从它们的焦 Harness 负责方导入的：

```python
from loushang.harness.resources.source import SourceInfo
from loushang.harness.resources.diagnostics import resource_diagnostic
```

`resource_diagnostic(...)` 返回规范 `DiagnosticDraft`；资源不定义或重新定义导出 a second 诊断类。删除的 Coding 资源外观不保留替代的导入路径。

原 `loushang.coding.source_info` 适配器被删除。描述符投影仍留在 `harness.resources.source` 中；可执行文件，软件包，环境和 Git 标识分别位于 `loushang.foundation.observability.identity`。Coding 仅提供 package/module 别名，并通过 `coding.diagnostics.profile` 提供显示标题。

## 在此焦点迁移之外

来源信息迁移不移动或重新设计：

- `ResourceSourceKind` 或 `ResourceSourceScope`；
- 提示词，技能，主题或扩展描述符；
- 搜索根目录，来源优先级，合并决策或在此变更中冲突策略；
- 产品特有运行时标识标签；
- 资源检查选择、phase/source 任务或排放时间；
- 产品补救消息，UI 投影或会话记录策略。

后期的 [平台资源布局边界](platform-resource-layout-boundary.md) 指定平台根目录，标准 scopes/precedence，描述符，发现合并，软件包机制指定 Harness。Product 专用的内容，激活，信任，投影，补救仍保留在 Harness 之外。

通用的诊断术语、记录、查询、聚合和指纹由 `loushang.harness.diagnostics` 负责。针对具体资源选择哪些检查、何时发出诊断，仍由 Coding 决定。

## 依赖方向

目标方向是：

```text
coding loaders / extensions / commands / sessions
  -> loushang.harness.resources.source
coding loaders / extensions / commands / sessions
  -> loushang.harness.diagnostics.types
loushang.harness.resources.diagnostics
  -> loushang.harness.diagnostics.types
```

资源模块不得导入 Coding，方法，工作，TUI，AI，提供商或产品软件包。诊断信息核心严禁导入资源。来源信息或诊断符号没有加入到顶层的 `loushang.harness.__all__` 中。
