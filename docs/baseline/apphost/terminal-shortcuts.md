# TUI01 · 末行按键提示

上游 zhnt/loushang 的 lane/gui 工作树为 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。只查 docs/internals/architecture/tui/README.md 和 native-terminal-core/{README.md,layout-requirements.md}。上游将后者列为当前设计草案。LR-002、LR-003、LR-008 要求底部保留单行、优先隐藏低优先信息、避免最后一格触发换行，空间不足时保住状态与输入区。这些段落未规定这组 Rust 快捷键或文案。LR-001 关于原生滚动区是独立的产品差距。当前 Rust TUI 仍接管备用屏幕，不能凭末行修正宣称补齐。

本地实测 AP07-I3 169–170、182–185。48×16、NO_COLOR=1 的首帧中末行只显示到 Ctrl+C，丢失“退出”。读者可能把退出理解成停止当前工作。现有 Esc 先清空本地输入，再调用取消，AppHost 仅会在运行或待审批时请求停止。既有按键处理与退出判定分别见 AP07-I3 的 032、016–017 和 015。当前脚本能证明按键可执行，不能证明提示完整。审批内容被裁切、控件焦点、历史滚动区和屏幕阅读器仍按 P08 单独跟踪。
