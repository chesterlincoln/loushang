# ARD-001 · 可渲染对象与界面部件

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-001-renderable-and-ui-part-vocabulary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-001-renderable-and-ui-part-vocabulary.md)（机器辅助翻译）

## 背景

参考终端 UI 同时用 `Component` 表示框架层的渲染节点和产品层的可见控件。这种写法在代码中很简洁，但在 Loushang 架构文档中会产生歧义，因为同一个词可能指以下对象。

- 底层渲染协议
- 具体可见的 UI 部件
- 会话显示记录的渲染器
- Coding 产品专用的 UI 元素

原生终端内核需要用不同的术语区分框架契约、可见 UI 部件和会话记录数据。

## 设计决策

统一采用以下术语。

- `Renderable` 表示框架层的渲染协议。它接收约束，返回渲染结果，无权访问终端写入器。
- `Container` 是负责为子渲染对象排布位置的渲染对象。
- `Focusable` 是能够接收键盘输入并声明光标位置的渲染对象。
- `UI Part` 是由渲染对象构建的可见 UI 部件，例如输入编辑器、状态栏、待处理队列视图、工具执行视图或审批提示。
- `Display Record` 表示渲染前的会话记录数据，可以是稳定记录或草稿。
- `Content Block` 表示显示记录内嵌的消息内容，例如文本或思考内容。
- `Renderer` 负责将显示记录或内容块转换为渲染对象、UI 部件或逻辑行。
- `Surface` 是由界面宿主承载的临时交互式渲染对象。
- `Overlay` 表示界面的展示模式，不单独定义一类产品控件。

Loushang 的规范术语不使用 `Component`。只有引用外部系统或说明与其术语的对应关系时才使用该词。

## 影响与取舍

- 架构文档可以区分渲染契约和用户可见的产品界面，避免让“组件”一词承担多种含义。
- 实现代码仍可按项目惯例命名类和协议，公开架构文档应统一使用 `Renderable` 和 `UI Part`。
- 原生终端内核的规范目录也按此划分。
  - `render-framework/` 存放渲染对象、容器、焦点、界面宿主、浮层栈及终端写入器契约。
  - `ui-parts/` 包含输入编辑器、状态栏、待处理队列、选择、审批、会话记录及工具执行视图
  - `display-records/` 定义会话记录的数据结构
  - `renderers/` 负责渲染 Markdown、思考内容、工具、错误、差异和图像
