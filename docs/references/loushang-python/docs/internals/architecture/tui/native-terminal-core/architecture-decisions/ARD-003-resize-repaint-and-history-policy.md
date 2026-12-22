# ARD-003 · 窗口缩放、重绘与历史记录策略

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-003-resize-repaint-and-history-policy.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-003-resize-repaint-and-history-policy.md)（机器辅助翻译）

## 背景

参考 TUI 将宽度或高度变化视作全量渲染事件。它重新生成当前逻辑行并重绘可见界面，避免通过复杂的增量补丁维持已过期的行映射，因此在调整窗口大小时仍能保持画面稳定。

早期 Loushang 草案过于强调保留终端历史。窗口尺寸变化会改变软换行、浮层位置和大小以及光标所在行，流式输出期间底部区域也可能移动，因此强行保留旧布局会降低稳定性。

## 设计决策

调整窗口大小时，优先保证重绘结果稳定且可预测。

- 宽度或高度发生变化时，重新排布全部当前逻辑行。
- 通常应重绘由运行时管理的可见界面。
- 只有能证明逐行差量更新与尺寸变化后的全量重绘同样稳定时，才允许使用逐行差量更新。
- 默认的尺寸变化重绘流程会清空终端滚动历史。
- 是否清空滚动历史仍由策略控制。优先保留 Shell 历史的部署可以关闭该行为。

产品默认采用以下策略。

1. 常规流式输出使用逐行差量更新和追加写入。
2. 调整尺寸时优先重新排布全部逻辑行，按确定的流程重绘，默认同时清空滚动历史。
3. 若视口切换不安全，执行恢复性重绘，或采用其他安全的方式重新确定锚点。
4. 除调整尺寸外，默认不清空终端滚动历史，除非用户策略显式启用。

## 影响与取舍

- 实现可以省去容易出错的尺寸变化差量计算，保留稳定运行时的逐行差量渲染循环。
- 调整尺寸时尽量保留终端历史，但不将其作为首要约束。
- 测试必须区分调整尺寸、常规运行和恢复重绘时清空滚动历史的行为。
- 渲染诊断必须说明重绘类型和清空滚动历史的策略。
