# ARD-003 · 窗口缩放、重绘与历史记录策略

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-003-resize-repaint-and-history-policy.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-003-resize-repaint-and-history-policy.md)（机器辅助翻译）

## 背景

引用 TUI 在尺寸调整期间是视觉稳定的，因为它将宽度和高度变更作为全后置事件。它重建了当前逻辑的行，并重新油漆可见的 UI，而不是试图通过复杂的递增补丁来保存过期行映射。

早期的 loushang 草案强调终端历史保存过于强烈。这使得尺寸调整行为变得脆弱：软包装变更，覆盖几何变更，游标行移动，底部帧可以在流式输出时移动。

## 设计决策

偏好尺寸调整的确定性视觉稳定性：

- 宽度和高度变更触发器完整重构当前逻辑行
- 尺寸调整通常使用运行时的尺寸调整重漆管理的可见 UI
- 行尺寸调整之后的级别差异只有在明显稳定到尺寸调整重新油漆时才允许
- 清空滚动历史是默认尺寸调整重漆路径的一部分
- 清除滚动历史仍然是策略控制，对于优先保存 Shell 历史的部署可能禁用

默认产品的权衡是：

1. 稳态状态流式输出使用行级差异和附加更新
2. 尺寸调整优先进行全重合成加确定性尺寸调整再油漆，包括默认的清晰滚动历史
3. 不安全的视口状态转换使用恢复重漆器或其他安全重铸器路径
4. 尺寸调整外的终端滚动历史清除仍然被禁用，除非明确的用户策略允许它

## 影响与取舍

- 实现可以避免脆弱的尺寸调整差异逻辑，仍然保持稳定的状态行级差异循环。
- 终端历史保护成为最佳努力，而不是初级尺寸调整不变量。
- 测试必须区分尺寸调整清晰的滚动历史和稳状态和恢复清晰的滚动历史。
- Render 诊断信息必须暴露重新喷漆的种类和清晰的滚动历史策略。
