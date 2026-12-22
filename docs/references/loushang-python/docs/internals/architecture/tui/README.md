# TUI 终端界面架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/README.md)（机器辅助翻译）

## 来源入口

目标架构沿用以下源码入口。

- `src/loushang/tui/`
- `src/loushang/harnesstui/`
- `src/loushang/coding/ui/`
- `src/loushang/coding/presentation/tui/`

`loushang.tui` 提供通用终端 UI 框架。[`loushang.harnesstui`](../harnesstui/README.md) 装配层把与产品无关的 Harness 对话契约适配为可复用的 TUI 交互。`loushang.coding.presentation.tui` 提供 Coding 专用的原始事件、工具、历史、纯文本和屏幕投影适配器。具体的 UI 状态、产品界面、终端绑定及运行时装配仍由 `loushang.coding.ui` 管理。

`loushang.tui` 提供通用状态栏组件，负责布局、样式、缓存失效和渲染。Harness 的共享状态配置归 `loushang.harnesstui` 管理。各产品填充配置并保留自己的状态展示策略。

通用设置行、主题、格式化和输入辅助函数位于 `loushang.tui.settings`。面向 Harness 的可复用设置页面、模型选择和界面框架位于外一层的 `loushang.harnesstui`。各产品的外层界面仍负责提供设置值和应用用户选择。

`loushang.tui.clipboard_image` 负责从宿主剪贴板读取图片，包括平台回退、通用图片字节和 MIME 类型规范化。`loushang.harnesstui.conversation.attachments` 负责将图片持久化到调用方提供的目录、跟踪编辑器中的图片标记，以及恢复提示词中各项的顺序。产品层仍负责工作区目录策略、UI 文案，并将图片转换为模型专用的附件值，例如 `ImagePart`。

剪贴板图片读取组件只探测一次宿主环境，按统一协议生成有优先顺序的后端列表。macOS 优先使用系统 `NSPasteboard` 适配器，仅在兼容性回退时使用 `pngpaste`。

## 可移交的终端输入

`terminal_backends.NativeTerminalInputReader` 负责独占且可取消的读取，并在不消耗输入的情况下检查输入边界。原生适配器在事件循环与线程完成交接时保留尚未处理完的解码与按键状态。Linux 和 macOS 共用 POSIX UTF-8 读取器。Windows 轮询控制台可读取的输入单元，保留 UTF-16、扩展键和 VT 突发输入状态。HarnessTUI 决定何时移交输入并启用提交。参见 [ARD-009](../decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)。

## Coding UI 残余边界

`loushang.coding.ui` 被故意限定为产品 UI 装配和终端绑定。其保留的负责方是 mode/CLI 入口，具体屏幕 app 和接口，plain/screen 运行器绑定，设置-page 构建器，input/clipboard 策略，run/event 上下文，完成，启动和热键呈现。原始意图，动作控制，model/settings 事实，tool/event / 历史投影，审批绑定，恢复发现和 Session - facing 投影适配器则位于他们的 Coding 功能 Python 软件包中。

Coding 屏幕应用程序拥有长期存在命的会话记录呈现，cwd 缓存令牌，glyph/theme 映射，路径压缩，工具输出预览，320 行活动窗口策略，并渲染基线重置原因。

通用终端诊断信息聚合寿命为 `loushang.tui.terminal_diagnostics`。它结合了终端环境，能力，并且活着运行时事实，不知道哪个产品呈现结果。产品决定何时何地曝光格式化文本。

通用回放套装编排位于 `loushang.tui.playback_suite` 中。它拥有中性情景规格和结果，情景选择，时间以及交付物分发。Product 场景目录，命令行跑者，产品特有回放宿主则留在他们的 Product 适配器 Python 软件包中。

## 屏幕 Transcript 区域

显式入口 `loushang.tui.ui_parts.transcript` 拥有全屏布局所使用的通用增量会话记录区域。它拥有稳定而短暂的记录缓存，提交和起草渲染片段，流式输出 Markdown 片段再利用，尾部剪切，缓存提升以及有限度的驱逐。这些值是终端渲染机制值大于 `DisplayRecord` 值；模块对 Harness 会话，Coding 会话，工具或产品一无所知。

产品绑定一个长期存在命的 `TranscriptPresentation` 实现，项目呈现准备记录，选择记录宽度，装饰制成行，并供应一个缓存令牌。Coding 因此保留了其 glyphs，主题，路径压缩，工具输出预览以及 cwd 策略。呈现对象不每帧重现，区域保留冻结的缓存键，段标识，记录 - list 标识和流式输出调用形状。

`loushang.tui.ui_parts.layout.CappedRenderable` 拥有会话记录和底部帧共享屏幕布局时使用的相应通用高度盖。
