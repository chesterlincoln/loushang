# 工作区与终端的平台能力

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/workspace-platform-capabilities-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/workspace-platform-capabilities-boundary.md)（机器辅助翻译）

## 设计决策

仓库元数据发现和终端剪贴板访问属于共享能力，不归 Coding 产品独占。各项能力的负责组件如下。

- `loushang.harness.workspace.git` 负责发现 Git 工作树并读取分支信息。
- `loushang.tui.clipboard` 通过宿主的剪贴板命令复制文本。
- `loushang.tui.clipboard_image` 读取剪贴板图片并做规范化处理。

`loushang.coding.platform` 不再负责或重新导出这些能力。已移除的 `loushang.coding.platform.git`、`loushang.coding.platform.clipboard` 和 `loushang.coding.platform.clipboard_image` 模块不得恢复。内部调用方直接从负责模块导入，不保留兼容外观接口。

## 依赖方向

职责归属拆分保存独立基础软件包：

```text
Coding ───────> Harness workspace Git
   └──────────> Native TUI clipboard capabilities

Harness       Native TUI
   (no TUI)      (no Harness or Coding)
```

Harness Git 支持只使用文件系统和进程原始。原生 TUI 剪贴板支持只使用宿主平台原始语。因此，Harness 和 TUI 仍是同行；既不是另一个基础导入。HarnessTUI 可能继续依赖 Harness 和 TUI，而不反转两个依赖。

## Product 边界

Coding 仍然拥有产品特有平台策略和投影，包括：

- 更改日志和 Loushang 版本行为；
- stdout 接管和恢复；
- 脚快照装配和缓存；
- 用于曝光 `/copy` 的决策和命令的用户界面结果。

这些适配器消耗了规范共享的能力。它们不会通过包装或再导出获得职责归属。

## 兼容性策略

这是内部规范路径切换。在 `loushang.coding.platform` 下重新使用别名，包括懒惰的软件包导出，会恢复第二个负责方，并被禁止。测试既强制要求退役路径缺席，又直接要求导入退出规范模块。
