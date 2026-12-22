# KD-018 · 会话记录的阅读与复制

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-018-transcript-reader-and-copy-semantics.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-018-transcript-reader-and-copy-semantics.md)（机器辅助翻译）

## 设计目的

本文定义原生 TUI 中浏览会话历史和复制助手回复的交互契约。

以下三类操作不应共享状态。

- 通过 `/copy [N]` 复制结构化的助手回复。
- 在临时打开的只读界面内浏览会话记录。
- 编辑器中的可编辑文本选区，以及未来支持的屏幕缓冲区选区。

## 设计目标

- 确保 `/copy` 的结果可预测，且不受当前屏幕渲染影响。
- 提供专用的只读会话记录阅读器，支持分页浏览。
- 在常规提示词输入模式下保留编辑器的现有快捷键。
- 阅读器状态与编辑器及选区编辑状态相互独立。
- 只有当前会话记录窗口可用时，不得声称可以访问完整历史。
- 为后续加载完整会话记录、原始渲染、导出和屏幕缓冲区选择预留空间，同时保持首版 API 结构不变。

## 范围之外

- 不执行鼠标或屏幕缓冲区文本选择。
- 不要让 `Ctrl+O` 在全球扩展工具输出。
- 不将 `Ctrl+E` 绑定到会话记录显示 - all/collapse。
- 不要让 `/copy` 依赖于选定的会话记录文本或终端滚动历史。
- 在第一个会话记录读取器切片中不要添加代码块选择器。
- 如果较早的记录被剪切或压缩出活动窗口，请不要在第一个读取器中承诺完整的会话历史。

## 面向用户的语义

### 结构化复制

`/copy` 相当于 `/copy 1`。

`/copy N` 复制了 Nth 最新的助手响应，其中 `1` 是最新的助手响应，`2` 是第二高的，等等。

规则：

- `/copy` 和 `/copy N` 复制助手响应文本，没有提供终端行。
- 工具只跳过轮次，空助手消息，而无法使用的响应。
- 无效的 `N` 值返回带有使用指导的命令错误。
- 如果没有响应助理，命令报告没有复制任何东西。
- 命令使用平台剪贴板后端并报告复制成功，失败，字符计数和后端消息。
- 命令来源最终应该是会话级助手响应历史，而不是可见的会话记录窗口。

### Transcript 读取器

`Ctrl+O` 或 `Ctrl+T` 从普通的提示词模式打开一个瞬态会话记录读取器。`Ctrl+O` 仍为兼容性提供支持；`Ctrl+T` 是崩溃的工具预览旁显示的可发现快捷键。

读取器打开时：

- `Ctrl+O` 和 `Ctrl+T` 关闭了读取器。
- `q`，`Esc` 和 `Ctrl+C` 关闭了读取器。
- `Up` 和 `Down` 卷轴由行。
- `PageUp` 和 `PageDown` 按页滚动。
- `Home` 和 `End` 跳转到开始和结束。
- `d` 在活动来源支持时切换 compact/detail 渲染。
- `r` 在活动来源支持时切换 rich/raw 渲染。

阅读器有意不占用 `Ctrl+E`。在正常提示词输入模式下，该键仍用于将光标移到编辑行末。本设计不预留阅读器专用的导出快捷键，待实现导出功能时一并设计。

打开的快捷键为状态敏感，而非序列敏感。任意一条快捷键在无读取器活动时打开读取器，在打开时关闭活动读取器。实现在行动前必须检查当前读取器状态；它不能假定一个快捷键的交替按压是读取器打开或关闭的唯一方式。

读取器型在前实现型中是一种严格的车型。在打开时，所有键盘输入都被读取器接口捕获。未识别的键被静态消费，不得达到输入编辑器，完成菜单，待队列，命令 parser 或产品快捷键。

第一个读取器在会话记录尾部打开，相当于最晚消息打开的寻呼器。关闭后，第一个实现不应持续读取器卷轴抵消。后来的版本可以加上"记住读取器位置"作为明确的选项。

关闭读取器将焦点恢复到先前聚焦的接口，通常是输入编辑器。它不会变更输入编辑器文本，输入编辑器选择，会话会话记录记录或终端滚动历史。

## 数据模型

引入一个小的来源 - facing 快照模型：

```python
@dataclass(frozen=True, slots=True)
class TranscriptSnapshot:
    records: tuple[DisplayRecord, ...]
    evicted_prefix_record_count: int = 0
    complete: bool = False
    source_label: str = "Transcript window"
```

`complete=False` 表示快照不能保证包含完整的会话会话记录。预计这是第一个活动窗口来源。

`evicted_prefix_record_count` 是咨询 UI 元数据。读取器在已知较早的记录被修剪或压缩时，应当显示短通知。

来源接口应该保持狭长：

```python
class TranscriptSource(Protocol):
    def snapshot(self) -> TranscriptSnapshot: ...
    def recent_assistant_texts(self) -> tuple[str, ...]: ...
```

`recent_assistant_texts()` 返回助手响应文本最新第一。它不包括工具只包括轮次，空助手消息以及不可用的响应。`/copy [N]` 调用方不应使用第二个不同的过滤器。

`ActiveWindowTranscriptSource` 由绑定的原生 TUI 活动窗口支持。它包括流式输出活动时的 `NativeCodingTuiState.records` 加上当前的 `assistant_draft`。它设置了 `complete=False`，因为活动窗口可能已经驱逐了较早的记录。

`SessionTranscriptSource` 由 persisted/session 物质化历史支撑。在单独使用时，它会设置 `complete=True`，因为它呈现的是完整的可用会话投影。

`SessionTranscriptSource(..., active_window_state=...)` 展示完整会话历史，并在末尾补充仅存在于当前 UI 的活动记录。它是常规交互式 TUI 阅读器的数据源。阅读器以会话历史为基础，只追加活动窗口中尚未被会话投影覆盖的记录，并包含当前助手草稿。只要追加了实时记录，就设置 `complete=False`，并将快照标为 `Full transcript + live window`。

边界矩阵：

| 来源结构 | 包括 | `complete` | 标签 |
| --- | --- | --- | --- |
| 仅活动窗口 | 绑定的 UI 记录 + 当前助理草稿 | `False` | `Transcript window` |
| Session 仅 | 完全实现会话投影 | `True` | `Full transcript` |
| Session 与正在运行的工具 | 会话投影，加上仅存在于活动 UI 中的工具记录 | `False` | `Full transcript + live window` |
| Session+助理草稿 | 会话投影 + 当前流式输出草稿 | `False` | `Full transcript + live window` |
| 回退活动读取器 + 草稿 | 定界 UI 记录+草稿，无会话工厂 | `False` | `Transcript window` |

读取器拥有一个引用到 `TranscriptSource`，而不仅仅是一次性的 `TranscriptSnapshot`。第一个实现可能冻结第一个快照用于显示，但保持来源引用保留一个干净的路径用于未来的活尾重拍。

状态边界：

```text
Session records and transcript source
  - source of truth for /copy [N]
  - source for reader snapshots

TranscriptReaderSurface
  - strict modal input capture
  - header/footer chrome
  - clipped body
  - scroll offset and render/detail mode

Composer, completion, and pending queue
  - do not receive input while the reader is open
  - are restored without text, selection, or cursor mutation on close

Terminal scrollback
  - may contain previously committed transcript lines
  - is not read by /copy [N]
  - is not cleared by reader open/close
```

## 组件

### TranscriptReaderSurface

`TranscriptReaderSurface` 是焦，只读模式的接口。

它负责：

- 滚动向左
- 渲染模式：rich/raw
- 细节模式：compact/detail
- 读取器本地输入处理
- header/footer 铬
- 近似意图

它不负责：

- 助手响应复制历史
- 输入编辑器选择
- 屏幕缓冲区选择
- 会话持久化
- 会话记录记录变更

读取器应尽可能重新使用现有的会话记录渲染路径。它不应该叉马克下，工具，思考或助手消息的造型。

复用必须经过行边界的渲染。内容渲染器拥有记录对行代次；读取器拥有模式布局，剪接，滚动和读取器铬。

等价接口：

```python
def render_transcript_records(
    records: tuple[DisplayRecord, ...],
    *,
    style: TranscriptRenderStyle,
    width: int,
) -> tuple[RenderLine, ...]: ...
```

如果当前的渲染器与主要的会话记录区域或终端滚动历史假设结合，提取这个渲染到行边界是一个先决条件。读取器不能创建第二个会话记录渲染器。

### 原生输入路由

输入路由应为模式第一：

1. 如果会话记录读取器是打开的，则输入编辑器处理前的路由输入给它。
2. 如果读取器使用一个接近的键，关闭它和请求渲染。
3. 如果没有读取器打开，按下 `Ctrl+O` 或 `Ctrl+T`，则打开读取器。
4. 否则将继续完成现有的选择、队列和输入编辑器路由。

这使得 `PageUp` 和 `PageDown` 在读取器活动时无法移动输入编辑器。

由于读取器是严格的模式，步骤 1 在读取器打开时消耗每个键盘事件。识别键变更读取器状态或关闭读取器。不被识别的键是仍然停止传播的无 Op 事件。

### 接口宿主

读取器号机应该使用现有的 surface/modal 基础设施，而不是被硬线装入底部帧。它应抓住焦点，使 TUI 内容高于正常水平。

读取器型为瞬态 UI。它在用户滚动时不得将导航行附加到终端滚动历史。

## 渲染契约

默认读取器布局：

```text
Transcript window
Earlier transcript records were trimmed. Export may include more history.

... rendered transcript lines ...

────────────────────────────────────────────────────────────────
↑/↓ scroll   PgUp/Ctrl+B · PgDn/Ctrl+F page   Home/End jump
Ctrl+O/Ctrl+T/q/Esc close
```

规则：

- 头和脚是读取器铬，而不是会话记录记录。
- 脚步分隔符和提示行应该使用暗灰色的样式，所以它们读作铬而不是会话记录内容。
- 读取器接口应填充可见的终端高度；短会话记录正文被加成，所以页脚仍然固定在底部。
- 正文被剪切到可用的读取器高度。
- 卷轴偏移在尺寸调整和来源刷新之后。
- 如果 `complete=False`，读取器则不能给自己贴上“ Full 会话记录 ” 标签。
- Raw 模式应该更喜欢带有最小装饰的便于复制的逻辑文本。
- Rich 模式应保留当前会话记录主题行为。
- 工具符合主会话记录预览条件的输出(例如运行，测试和搜索工具 ) 在读取器中使用其保存的扩展来源到默认。工具的正文被 Product 策略隐藏，例如读和编辑操作，仍然隐藏。细节模式可能在以后扩展额外的诊断信息或思维块。

脚印只应该给键做广告，说明当前的读取器实现实际上是句柄。`d` 细节和 `r` 原始可能保持内部切换，直到它们产生明显的渲染差异。

## 导出语义

`/export` 仍然是导出的稳态命令条目。

读取器本地导出是一种未来的便利支付，不是第一个读取器切片的一部分。添加后，应授权给同一导出后端，不应发明单独的导出格式或持久化路径格式。

如果读取器来源不完整，导出应该尽可能使用最佳可用的会话级导出来源而不是读取器快照。如果只有活动窗口可用，UI 必须相应标注输出。

## 复制语义

读取器没有执行 `/copy`。

`/copy [N]` 使用 `TranscriptSource.recent_assistant_texts()` 或等效的会话级后端。它不应读取读取器当前可见的行，滚动偏移，rich/raw 模式或选定的范围。

由于读取器是严格的模式，所以读取器打开时带类型的斜杠命令不被接受。用户在输入 `/copy [N]` 之前关闭读取器。

未来屏幕缓冲区复制选择必须是一个单独的层。它可能复制已渲染的屏幕文本，但不能复制变更 `/copy [N]` 语义。

## 生命周期

打开时：

- 快照，即现在的会话记录来源。
- 初始化卷轴在尾部偏移。
- 捕捉焦点。
- 请求调制。

打开时更新：

- 第一个实现可能在打开时保留一个冻结的快照。
- 后期的实现可能支持活尾更新，但它必须定义自动滚动是跟随尾翼还是保留用户的当前偏移。

闭幕词：

- 清除读取器本地状态。
- 将焦点还原为先前聚焦的接口，通常为输入编辑器。
- 请求调制。
- 不清除会话会话记录记录。
- 不清除终端滚动历史。
- 不要变换输入编辑器文本，输入编辑器选择，待队列或命令完成状态。

## 错误处理

- 如果没有会话记录记录，则读取器以空状态消息和相同的近脚打开。
- 如果未来的读取器本地导出失败，读取器应该显示一个 status/error 消息或向现有的命令结果接口授权。
- 如果剪贴板副本在 `/copy [N]` 上失败，命令报告后端错误，并且让读取器状态保持不动。
