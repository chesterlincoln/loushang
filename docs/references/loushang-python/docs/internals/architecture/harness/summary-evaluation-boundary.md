# 摘要评估

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/summary-evaluation-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/summary-evaluation-boundary.md)（机器辅助翻译）

## 设计目的

`loushang.harness.context` 提供由配置驱动的结构化摘要评估器。它校验摘要所声明的结构，并采集资源证据，不预设摘要属于 Coding、Research、PPT、Design 或其他任何 Product。

## Harness 的职责

Harness 负责：

- `SummaryResourceOperationTag`，将 Product 选定 XML-style 块标签映射为中性操作名称；
- 标准 `read-files -> read` 和 `modified-files -> modified` 映射；
- `SummaryResourceOperation` 和 `SummaryResourceOperations` 证据值；
- 提取、所需字数检查、结构校验、套件汇总和 JSON 固定加载；
- 用于固定的配置解析。

标准映射是一组默认选项，不属于 Coding 专用字段。Product 可以一个都不选，也可声明 `cited`、`created` 或 `reviewed` 等自有操作并指定自己的标签。

`SummaryProfile.resource_operation_tags` 是装配点。它的标签在检查 Markdown 区段结构时也被忽略，因此资源列表不能意外成为摘要标题。

## 产品职责

产品保留：

- 提示词文本、摘要模式、所需章节、占位符策略和选定的 `SummaryProfile` 值；
- 生产摘要序列化和任何交付物 `details` 模式；
- 产品固定装置和用于评估这些装置的配置；
- 产品特有语义检查不能作为通用资源操作。

Coding 的固定装置使用现有的 Harness 评估器与 Coding 压缩和分支配置。

## 契约与失败语义

- 固定箱提供 `profile_id`或者放在箱子上或者作为默认固定箱。评估器独立解决每个案件。
- 不明或缺席的配置是明确的 `ValueError`；任何案子都无声无息地回到 Product 默认上。
- 未知的资源操作名称是有效的数据。提取只由选定的配置所申报的标签驱动。
- 评价是观察性的。它不修改摘要、会话记录、Product 存储或运行时状态。

Harness 上下文仍为与 Product 无关，不使用导入 Coding 或另一个 Product 来评价一个摘要。
