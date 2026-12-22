# Agent 会话记录的导出

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/agent-transcript-export-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/agent-transcript-export-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.transcript.export` 负责将当前原生 Agent 会话记录按以下规则导出为可移植格式。

- 将选定分支单独导出为 JSONL，按线性顺序重排父记录链接。
- 生成自包含的 HTML 文档，编码 Conversation JSONL 的头部与记录，构建会话记录树，渲染标准记录类型、ANSI 和 Markdown，并提供工具调用与结果的默认展示方式。
- `TranscriptExportRequest` 规定运行中的 Product 会话与导出器之间的严格快照契约。
- `TranscriptHtmlExportProfile` 绑定 Product 提供的主题、自定义应用消息渲染器及工具定义渲染器。

这是一个可选的 Agent/AI 配置。`harness.conversation` 保持中立，不导入 Agent 或 AI 类型。导出运行时可使用稳定的 Agent 消息值及现有 Harness 工具展示契约，但不调用模型、不发现提供商、不解析认证信息，也不打开 Product 存储。

## 绑定契约

Product 先根据当前会话记录状态生成不可变的 `TranscriptExportRequest`。请求包含当前头部、全部记录、选定分支、叶节点、上下文消息、可序列化的统计信息、系统提示词、工具元数据和可安全输出的工作目录。文件写入及文档编码随后由 Harness 负责。

只有确实需要表达产品特有语义时，Product 才提供 `TranscriptHtmlExportProfile`，具体包括以下内容。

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
