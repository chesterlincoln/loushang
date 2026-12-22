# 资源文件头部元数据

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/resource-frontmatter-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/resource-frontmatter-boundary.md)（机器辅助翻译）

## 设计决策

Harness 负责：

- `ParsedFrontmatter`
- `FrontmatterParseError`
- `parse_frontmatter`
- `strip_frontmatter`
- 规范化换行符、提取分隔符、解析支持范围内的 YAML 标量、列表和映射、处理块标量，并记录解析位置。

解析器有意限制语法范围。本次迁移保留原有 YAML 子集和错误消息，不引入通用 YAML 依赖，也不扩大可接受的语法范围。

## 规范导入

Coding 只能通过以下 Harness 模块导入这些定义。

```python
from loushang.harness.resources.frontmatter import parse_frontmatter
from loushang.resource.frontmatter import parse_frontmatter
```

`loushang.resource.frontmatter` 仍是原有的顶层资源路径。Coding 不提供用于导入 frontmatter 的统一入口。由 Harness 管理的类保留其在 Harness 中的 `__module__`。专用资源模块中的符号不会加入顶层 `loushang.harness.__all__`。

## 内部使用方

仓库使用方导入中，负责方直接为：

```text
loushang.coding.resource_runtime -> loushang.harness.resources.loader -> loushang.harness.resources.frontmatter
loushang.method        -> loushang.harness.resources.frontmatter
```

`loushang.resource` 仅保留为被接受的兼容性软件包。不可在此添加新的共享资源行为。

## 范围之外

此焦点解析器迁移不移动或重新设计：

- Coding `SourceInfo` 或扩展来源记录
- 资源诊断信息或诊断信息服务
- 提示词，技能，扩展或主题描述符
- 资源搜索根目录，优先级，合并策略或在此变更中启用
- 方法资源语义
- 此变更中的 `AGENTS.md` 发现或提示词组装行为

后来的 [平台资源布局边界](platform-resource-layout-boundary.md) 将平台根目录，标准约定，发现和 precedence/merge 机制分配到 Harness，同时将激活和提示词投影保留在 Product 中。

## 依赖规则

`loushang.harness.resources.frontmatter` 是自成一体的，决不能有导入 Coding，方法，工作，TUI，AI 或提供商软件包。Coding 和方法可能取决于 Harness 负责方；Harness 不得依赖使用方中的任何一种。
