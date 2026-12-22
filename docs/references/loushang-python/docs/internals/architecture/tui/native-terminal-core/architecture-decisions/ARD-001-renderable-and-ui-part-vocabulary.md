# ARD-001 · 可渲染对象与界面部件

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-001-renderable-and-ui-part-vocabulary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-001-renderable-and-ui-part-vocabulary.md)（机器辅助翻译）

## 背景

我们研究的引用终端 UI 既使用 `Component` 用于框架级的渲染结点，又使用产品级的显式界面组件。这在代码中是简洁的，但在 loushang 架构文档中是模糊的，因为同一个词可以指：

- 低级成份协议
- 具体可见的 UI 构件
- 会话记录显示记录渲染器
- 产品特有 Coding UI 要素

原生终端核心需要保留框架契约，显式 UI 片的术语以及会话记录数据分开的术语。

## 设计决策

使用这些规范术语：

- `Renderable`：框架级渲染为协议。它接受限制，返回使结果，没有终端写入方访问权限。
- `Container`：可显示子项可变件的可变件。
- `Focusable`：可以接收键盘输入并声明一个游标的可渲染器。
- `UI Part`：由输入编辑器，状态栏等可变构件建造的具体可见的 UI 构件，待队列视图，工具执行视图或审批提示词。
- `Display Record`：稳定或起草会话记录数据在渲染之前。
- `Content Block`：在显示记录中嵌入消息内容，例如文本或思维内容。
- `Renderer`：将显示记录或内容块转换成可变件，UI 部件或逻辑行。
- `Surface`：由接口宿主临时交互渲染的托管。
- `Overlay`：接口呈现模式，不是单独的产品界面组件类型。

避免 `Component` 作为规范 loushang 术语。它可能只在引用或映射时出现一个外部的引用系统。

## 影响与取舍

- 架构文档可以区分契约和对产品可见 UI，而不超载"组件"
- 实现仍然可以使用类或协议命名，不过代码库更喜欢使用，但公用架构 Docs 应该使用 `Renderable` 和 `UI Part`。
- 原生终端核心 spec 目录反映了拆分：
  - `render-framework/` 用于可变件、容器、焦、接口宿主、叠叠和终端写入方契约
  - 输入编辑器的 `ui-parts/`，状态栏，待队列，选择，审批，会话记录和工具执行视图
  - 会话记录数据形状的 `display-records/`
  - `renderers/` 用于标记、思考、工具、错误、差异和图像渲染
