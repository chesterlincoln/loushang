# KD-017 · 输入编辑器的文本选择与选区

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-017-composer-selection-and-selected-range.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-017-composer-selection-and-selected-range.md)（机器辅助翻译）

## 设计目的

定义原生 TUI 输入编辑器的编辑选择模型。

此设计覆盖可编辑的输入编辑器缓冲区中选择的文本。它没有重新定义命令列出选择，完成菜单选择，会话记录复制选择或终端原生鼠标选择。

## 设计目标

- 保留选中的文本编辑可重复使用和可测试，而不使用终端渲染。
- 保留当前输入编辑器原子安全性，特别是粘贴标记。
- 保持显示宽度脱离编辑索引。
- 使替换和删除一个不可撤销的编辑。
- 保留补全列表选择和输入编辑器文本选择独立。
- 在鼠标选择之前添加键盘选择。
- 避免更改会话记录选择或列表选择行为。

## 核心模型

引入一个小的选择原始：

```python
@dataclass(frozen=True, slots=True)
class SelectionRange:
    anchor: int
    focus: int

    @property
    def start(self) -> int: ...
    @property
    def end(self) -> int: ...
    def normalized(self, length: int) -> tuple[int, int]: ...
    @property
    def is_empty(self) -> bool: ...
```

`anchor` 是选择开始的地方。`focus` 是游标当前的位置。硬件游标和输入编辑器游标始终是焦点端点。

公众输入编辑器 - Facing 状态应为：

```python
selected_range: tuple[int, int] | None
```

`selected_range` 返回缓冲区索引空间中正常的半开放范围 `[start, end)`。当没有活动的非空选择时返回 `None`。空选择不应作为 `(i, i)` 代表。

`start` 和 `end` 暴露了原始的常态化订单而不夹住。`normalized(length)` 是将选择应用到特定的缓冲区上的夹住形式。读输入编辑器选择的代码应为 `selected_range is None` 上的分支，而不是 `start == end` 上的代码。

## 索引单位

选择索引必须使用与自有可编辑的缓冲区相同的单位：

- `EditorBuffer`：图表集索引。
- `ComposerEditBuffer`：输入编辑器原子指数。

它们不得使用：

- Python 代码点索引
- UTF-8 字节偏移量
- 终端显示列
- `wcwidth` 或可见宽度单位

显示宽度仍为渲染值并击中测试关切。输入编辑器可以在鼠标选择添加时将屏幕列转换为原子索引，但存储的选区仍然基于原子。

粘贴标记为原子。选择可能包含一个粘贴标记，但不得拆分一个。这跟随 `ComposerEditBuffer` 的现有原子边界模型。

## 层职责

### SelectionRange

`SelectionRange` 只拥有正态的边界和空的选择检测。它不知道缓冲区，渲染，撤销，完成或按键绑定。

### ComposerEditBuffer

`ComposerEditBuffer` 仍然是内容编辑原始：

- 插入原子
- 删除范围
- 替换范围
- 以原子、字和行移动游标
- 撤销并重做内容快照

它最初不应该是存储持久化选择状态。在缓冲区中保留选择，避免了 UI 交互状态与可重复使用范围编辑的混合。

### 输入编辑器

`Composer` 拥有活动文本选择：

- `_selection: SelectionRange | None`
- `selected_range` 财产
- `has_selection()` 便利查询
- `set_selection(anchor, focus)` 用于明确的选择设置
- `clear_selection()` 为生命周期清理
- 选择扩展操作
- 在类型化和粘贴时替换选中的文字
- 在普通移动、历史回顾、提交、完成应用程序、清除、撤销和重做上清除选择

这使得选择接近完成，历史，剪切环，渲染以及底部帧行为。

共享的选择状态机现在位于 `SelectionController` 中。输入编辑器拥有产品特有选择行为，而 `SelectionController` 仍然足够小，可供其他可编辑的界面组件重新使用。

### TextInput

`TextInput` 在 `EditorBuffer` 中存储可编辑内容，在 `SelectionController` 中存储选择状态。它使用图表集索引进行编辑和选择。显示宽度仍为渲染和水平滚动。

## 编辑语义

### 默认生命周期规则

选择是瞬态交互状态。任何公共 `Composer` 方法，即变更游标位置或缓冲区内容通过默认清除选择，除非方法本身是一个选择扩展操作或选择感知编辑，消耗和清除所选范围。

这个默认适用于普通运动，视觉运动，页面运动，字符跳动，游标命中测试运动，历史召回，提交，清晰，完成应用，撤销，重做以及文本设置方法。

绝不能抛下过期选择的例子：

- `move_visual_up()` 和 `move_visual_down()`
- `move_visual_page_up()` 和 `move_visual_page_down()`
- `jump_to_char()`
- `move_cursor_to()` 或等效命中测试移动
- `insert_newline()`
- `set_text()`
- `delete_word_backward()` 和 `delete_word_forward()`

此规则避免了“ 隐藏的选择” 错误，在不相关的导航后，后面的有类型的字符意外地替换了旧的选中文本。

### 创建选区

选择只通过明确的选择动作创建：

- `shift+left`
- `shift+right`
- `ctrl+shift+left`
- `ctrl+shift+right`
- `alt+shift+b`
- `alt+shift+f`
- `shift+home`
- `shift+end`

以后可添加垂直选择：

- `shift+up`
- `shift+down`
- `shift+pageUp`
- `shift+pageDown`

当没有当前选择，选择动作成功时，旧游标位置变为 `anchor`，新游标位置变为 `focus`。当选择已经存在时，只有 `focus` 变更。

如果 `focus` 返回到 `anchor`，则选择清除。

### 普通游标移动

普通非转移在移动后清除选择：

- 左边，右边
- 向左或向右移动一个单词
- 行开始，行结束
- 上下两层
- 上页，下页

这保持了终端输入行为的可预测性，避免在导航后留下过期隐藏的选择。

### 文本输入并粘贴

文本输入和粘贴替换所选区域(如果有的话)。替换必须是单一的可撤销编辑。

规则：

- 常态 `selected_range`
- 推动一个撤消快照
- 以插入的原子替换所选区域
- 将游标移动到插入原子的末尾
- 清除选择
- 刷新完成数
- 酌情重设 kill/yank 动作状态

如果没有选择，则现有的插入和粘贴行为保持不变。

### 集中应用编辑操作

实现集中选择感知到编辑簿记，而不是在每部编辑方法中传播。

建议的内部模式：

```python
def _replace_selection_with_atoms(atoms, *, last_action): ...
def _delete_selection_or_none() -> bool: ...
def _kill_selection_or_none(*, prepend: bool) -> bool: ...
def _apply_buffer_edit(edit, *, last_action, refresh_completion): ...
```

辅助函数负责：

- 将快照最多一个取消一个逻辑编辑
- 在回退行为之前应用选中范围的替换或删除
- 内容变更时清除重做
- 编辑后清除选择
- cursor/content 变更时刷新完成状态
- 重设置 kill/yank 动作状态，除非编辑为 kill 或 ang

当选择重置后再使用下级的 `replace_range()` 方法时，这可以防止重复撤消快照，而后者也可以撤消记录。

### 删除与退格

选择存在时：

- 后空格删除所选范围。
- 删除所选范围。
- 游标移动到范围开始。
- 删除是可撤消的编辑。
- 选择清场。

后空格和删除不应删除区域旁边的额外原子。

### 剪切与粘贴（Kill / Yank）

选择存在时：

- 终止命令运行在所选范围内，而不是它们正常的 line/word 边界目标
- 将选中的文本推向剪切环
- 选择杀后应该清除
- 如果选择存在，ANK 应替换选择，否则插入游标
- 扬克- pop 只有在扬克动作之后才能继续有效

选择 kill 是独家的：在终止选定文本后，命令决不能同时终止到行的起始，行的结尾，之前的单词或者下一个单词。

这使得选中的文本在保留现有的 kill- ring 模型的同时，表现为普通的 kill 文本。当扬克替换一个选定的范围时，`_last_action` 仍然必须成为 `yank`，这样扬克-pop 就可以替换刚被绑定的文本。

### 完成

输入编辑器文本选择和完成列表选择为独立。

应用选定补全时：

- 如果提供商完成器拥有全部替换，在应用提供商输出之前清除输入编辑器选择
- 以其他方式应用已有的补全前缀替换
- 完成后清除输入编辑器选择

如果文本选择存在，同时可看到完成项，则类型化替换选中的文本，然后从新的游标位置刷新完成项。选择不应成为完成前缀模型。

### 历史、提交、清除、撤销、重做

这些操作清除选择：

- 上个和下个历史
- 提交
- 清除
- 从产品状态设置文本
- 应用程序补全
- 撤销
- 重做

第一个实现不应该通过撤销和重做恢复选择。只有内容和游标被现有的缓冲区快照还原。

撤消和重做在第一个实现中故意只恢复缓冲区内容和游标。选择总是被清除。如果未来的实现需要 undo/redo 来恢复选择，则状态属于输入编辑器级的快照，而不是 `ComposerEditBuffer` 级。

## 渲染

第一个实现包含了键盘选择的可见亮度。

亮点契约：

- `selected_range is None` 时不做任何动作
- 渲染选中的具有专用编辑器选择样式的原子
- 在 `focus` 时保留普通游标
- 当游标和选择样式重叠时，游标样式在焦点单元格中获胜
- 不重复使用已选择的完成列表样式
- 不要将粘贴标记的内部样式与其原子标签不同
- 将选择覆盖到制成的输入编辑器行
- 截图选择到可见的输入编辑器视口
- 关闭并重新打开每个变换的行的 ANSI 样式，这样软化的多行选择无法向后行泄露样式
- 使用共享的 `highlight_selection_by_columns()` 辅助函数显示列距

建议的主题令牌：

```text
editor.selection
```

该令牌应与 `selection.selected` 区分开来，后者已用于列表和命令界面。

## 按键绑定契约

添加编辑器选择动作而不是过载移动动作名称：

```text
tui.editor.selectCharLeft
tui.editor.selectCharRight
tui.editor.selectWordLeft
tui.editor.selectWordRight
tui.editor.selectLineStart
tui.editor.selectLineEnd
```

默认绑定：

```text
shift+left
shift+right
ctrl+shift+left, alt+shift+b
ctrl+shift+right, alt+shift+f
shift+home
shift+end
```

这些必须在普通运动动作前路由。

输入解析应继续生成 `shift+left` 和 `ctrl+shift+right` 等规范化的键 ids。路由器不应检查原始终端逃生序列。

路由器优先是：

1. 活动焦点接口
2. 输入编辑器文本选择按键绑定
3. 完成列表导航和应用
4. 提交、新行、标签和产品命令键
5. 普通输入编辑器游标和编辑按键绑定
6. 文本和粘贴事件

这保留了接口焦点，同时确保 `shift+left` 或 `ctrl+shift+right` 扩展输入编辑器文本选择，即使完成项目可见。未修改的 `up`，`down`，`tab`，`enter` 和 `escape` 保留其完成列表行为，同时完成列表可见。文本和粘贴事件替换活动选择，无论完成项目是否可见。

## 鼠标选择

鼠标选择在第一个实现的作用域中被淘汰。

模型已经准备好了，因为 anchor/focus 是方向性的。未来的鼠标实现应：

- 将输入编辑器屏幕坐标转换为原子索引
- 在鼠标按键上设置锚点
- 更新拖动焦点
- 在释放之后保留选择
- 忽略会话记录和列表接口坐标

输入编辑器应暴露明确的选择设置器，而不是要求鼠标处理器对私域进行变更。

层的转换必须账户表示提示词宽度，继续执行提示词宽度，软包装，可见输入编辑器卷轴偏移以及粘贴标记显示宽度。

## 失败处理

如果选择边界在外置状态变更之后，位于当前缓冲区之外，则将其夹在缓冲区长度上。如果夹住的范围是空的，则清除选择。

如果一个选定的区域交叉一个原子必须保持原子，那么范围必须扩大或夹住原子边界。有了 `ComposerEditBuffer` 原子指数，这已经是天然的行为。

如果一个终端不能报告转向修改的导航键，用户仍然通过终止命令和完成前缀替换来保留普通范围的编辑。选择按键绑定可以被配置所压倒。
