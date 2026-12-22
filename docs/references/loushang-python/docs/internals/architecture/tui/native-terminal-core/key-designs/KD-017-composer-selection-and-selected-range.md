# KD-017 · 输入编辑器的文本选择与选区

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-017-composer-selection-and-selected-range.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-017-composer-selection-and-selected-range.md)（机器辅助翻译）

## 设计目的

本文定义原生 TUI 输入编辑器的文本选区模型。

本设计仅涉及编辑缓冲区中的文本选区，不改变命令列表选择、补全菜单选择、会话记录复制选区或终端原生鼠标选择的行为。

## 设计目标

- 选区编辑逻辑可以独立复用和测试，无须渲染终端。
- 保持编辑器现有的原子单元边界，尤其不能拆分粘贴标记。
- 编辑索引不使用显示宽度。
- 替换或删除操作各自作为一次可撤销的编辑。
- 补全列表的选中项和编辑器的文本选区相互独立。
- 先支持键盘选择，再支持鼠标选择。
- 保持会话记录选区和列表选择的现有行为。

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

面向输入编辑器公开的状态应包含以下内容。

```python
selected_range: tuple[int, int] | None
```

`selected_range` 返回缓冲区索引空间中正常的半开放范围 `[start, end)`。当没有活动的非空选择时返回 `None`。空选择不应作为 `(i, i)` 代表。

`start` 和 `end` 只对原始选区的两个端点排序，不将其限制在缓冲区范围内。`normalized(length)` 才是将选区应用到具体缓冲区时使用的限界结果。读取编辑器选区的代码应依据 `selected_range is None` 分支处理，不能依据 `start == end`。

## 索引单位

选区索引必须与对应的可编辑缓冲区使用相同的单位。

- `EditorBuffer` 使用字素簇索引。
- `ComposerEditBuffer` 使用编辑器原子单元索引。

以下单位不得用于选区索引。

- Python 码点索引
- UTF-8 字节偏移量
- 终端显示列数
- `wcwidth` 或其他按可见宽度计算的单位

显示宽度只用于渲染和命中检测。以后支持鼠标选择时，编辑器可以将屏幕列号转换为原子单元索引，但保存的选区范围仍以原子单元为单位。

粘贴标记是不可分割的整体。选区可以包含整个标记，但不能只包含其中一部分。这一规则沿用 `ComposerEditBuffer` 的原子单元边界模型。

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
- `selected_range` 属性
- `has_selection()` 便利查询
- `set_selection(anchor, focus)` 用于明确的选择设置
- `clear_selection()` 为生命周期清理
- 选择扩展操作
- 在类型化和粘贴时替换选中的文字
- 在普通移动、历史回顾、提交、完成应用程序、清除、撤销与重做上清除选择

这使得选择接近完成，历史，剪切环，渲染以及底部帧行为。

共享的选择状态机现在位于 `SelectionController` 中。输入编辑器拥有产品特有选择行为，而 `SelectionController` 仍然足够小，可供其他可编辑的界面组件重新使用。

### TextInput

`TextInput` 在 `EditorBuffer` 中存放可编辑内容，在 `SelectionController` 中存放选区状态。编辑和选择都使用字素簇索引。显示宽度仅用于渲染和水平滚动。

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

此规则避免了“ 隐藏的选择” 错误，在不相关的导航后，后面的带类型的字符意外地替换了旧的选中文本。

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
- 重置剪切与粘贴的动作状态，剪切或粘贴操作本身除外

当选择重置后再使用下级的 `replace_range()` 方法时，这可以防止重复撤消快照，而后者也可以撤消记录。

### 删除与退格

选择存在时：

- 后空格删除所选范围。
- 删除所选范围。
- 游标移动到范围开始。
- 删除是可撤销的编辑。
- 选择清场。

后空格和删除不应删除区域旁边的额外原子。

### 剪切与粘贴（Kill / Yank）

存在选区时，遵循以下规则。

- 剪切命令作用于选区，忽略通常使用的行或单词边界。
- 将选中文本放入剪切环。
- 剪切后应清除选区。
- 粘贴时若有选区，应替换选区内容，否则在光标处插入。
- 只有刚执行过粘贴操作，才能使用 yank-pop 轮换粘贴内容。

剪切选区是独占操作。剪切选中文本后，同一命令不得再向行首、行尾、上一个单词或下一个单词继续剪切。

这样既保留现有剪切环模型，又使选中文本与普通剪切文本的行为一致。粘贴替换选区后，仍须将 `_last_action` 设为 `yank`，使 yank-pop 能够替换刚粘贴的文本。

### 补全

输入编辑器中的文本选区与补全列表中的选中项互相独立。

应用选中的补全项时，遵循以下规则。

- 若补全提供方负责完整替换，应先清除编辑器选区，再应用提供方的输出。
- 其他情况下沿用现有的补全前缀替换逻辑。
- 应用补全后清除编辑器选区。

当补全列表可见且有选中文本时，输入操作先替换选中文本，再从新的光标位置刷新补全项。选区不应充当补全前缀模型。

### 历史、提交、清除、撤销、重做

这些操作清除选择：

- 上个和下个历史
- 提交
- 清除
- 从产品状态设置文本
- 应用程序补全
- 撤销
- 重做

第一个实现不应该通过撤销与重做恢复选择。只有内容和游标被现有的缓冲区快照还原。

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

如果外部状态变化导致选区端点超出当前缓冲区，就把超出的端点限制在缓冲区末尾。调整后范围为空时，清除选区。

如果选区与必须保持完整的原子单元相交，就必须扩展或收缩选区，使端点落在原子单元的边界上。使用 `ComposerEditBuffer` 的原子索引时，自然满足这一要求。

若终端无法报告带 Shift 修饰键的导航键，用户仍能通过剪切命令和补全前缀替换进行常规范围编辑。可通过配置覆盖选区快捷键。
