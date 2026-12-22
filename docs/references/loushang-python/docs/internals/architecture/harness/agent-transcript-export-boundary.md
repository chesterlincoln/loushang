# Agent 会话记录的导出

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-export-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-export-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.transcript.export` 拥有当前原生 Agent 会话记录配置的可移植导出：

- 选定分支的 JSONL 导出独立，父级链接线性化；
- 自封的 HTML 文档装配，会话 JSONL header/record 编码，会话记录树，标准会话记录 -kind 渲染，ANSI 和 Markdown 渲染以及默认工具 call/result 呈现；
- `TranscriptExportRequest`，活 Product 会话与导出商之间的严格快照契约；
- `TranscriptHtmlExportProfile`，它绑定由 Product 负责的主题，自定义应用消息渲染器和工具定义渲染器。

这是可选的 Agent/AI 配置。`harness.conversation` 保持中性，不使用导入 Agent 或 AI 类型。导出运行时可能消耗稳定的 Agent 消息值和现有的 Harness 工具呈现契约，但并不调用模型，发现提供方，解析认证或打开一个 Product 存储。

## 绑定契约

一个 Product 首先从其活跃的会话记录状态中生成一个不可变 `TranscriptExportRequest`。请求包含当前头，所有记录，所选的分支，叶，上下文消息，可序列统计，系统提示词，工具元数据以及一个输出安全的工作目录。Harness 然后拥有文件写入和文档编码。

Product 只提供一个 `TranscriptHtmlExportProfile`，只要它有真正的语义：

- 视觉主题值；
- 自定义应用程序消息渲染器；
- 产品工具定义解析器；
- 目的地为选择和产品 command/API 投影。

这为另一个 Product 保持了导出可运行性，没有 `AgentSession`，`SessionManager`，Coding 扩展或 Coding 工具实现。Product 可以省略所有钩子，并收到标准 HTML 文档和回退工具渲染。

## 会话适配器

`loushang.harness.session.export` 是实时会话适配器。它选择默认文件名，收集一个 `SessionFacade` 快照，并传递绑定的主题扩展消息渲染器和工具解析器作为配置钩子。`loushang.harness.transcript.export` 仍为 `harness.session` 的独立，并拥有 JSONL 编码，HTML 资产，记录实物处置表，ANSI/Markdown 转换，会话记录-tree 渲染以及默认工具结果标记。Coding 继承标准会话方法，仅保留其 command/API 呈现。

先前的 `coding.session.export_html` 软件包和 `coding.session.export_jsonl` 实现已被移除。这是内部的职责归属切换，不是遗留的兼容层导出国。

## 不涉及的范围

此边界不定义 Product 交付物模式，一个通用报告产品，Web 托管，通道传输，PDF/PPT 导出，Product 特有主题或扩展渲染器契约。`loushang.channel` 仍负责传输宿主；文件导出属于可选的会话记录配置。
