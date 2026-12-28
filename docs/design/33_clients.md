# 33 CLI、TUI 与 GUI 交互

同一个操作可以有不同入口。以选择模型为例，终端用户可以通过命令选择，图形界面可以使用下拉列表。同一会话、相同权限下，两个入口应列出相同的可选模型，提交完整的模型标识，并根据后端返回的结果更新显示。

## 各入口负责什么

| 入口或组件 | 职责 |
| --- | --- |
| CLI | 解析启动参数、明确目标、调用相应操作并反馈结果 |
| TUI | 处理键盘输入、布局、渲染、选择与复制 |
| HarnessTUI | 将会话快照和操作转换为终端交互，管理窗口草稿、审批和工具展示 |
| GUI | 组织工作区、会话、输入区与操作控件，向当前连接发送请求 |
| Web 宿主适配器 | 将浏览器请求交给共享客户端，处理本地连接边界 |

## 切换会话时保护输入

假设用户正在会话 A 中编辑一段草稿，切换到会话 B 时，A 的审批请求刚好到达。审批必须绑定原来的会话、连接和具体问题。界面不能仅依据当前高亮的标签页决定响应对象。

历史读取期间可以显示已验证内容和未发送的草稿。输入框应区分当前展示的会话和实际可执行的目标。准备失败时保留原草稿及目标，避免误发到另一个已就绪的会话。

## 终端选区与复制

终端窗口改变宽度时，需要重新计算换行和选区。编辑器中的选区用于处理所选文本。原生 TUI 的 `/copy` 则复制最近一条结构化助手回复，`/copy 2` 取倒数第二条。这条命令不读取屏幕选区、终端自动换行或滚屏历史。没有对应回复时应明确告知用户。

## 桌面与浏览器接入

基准中的桌面端在进程内转发本地请求，浏览器通过本机回环监听器访问适配器。两者复用 AppServer 客户端。列出已保存的连接不应启动后台服务，返回的连接信息不包含模型提供商凭据。切换连接时要取消旧订阅、重新建立客户端，已受理的任务仍由原宿主负责。

**设计依据**　[HarnessTUI](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesstui/README.md) · [TUI](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/tui/README.md) · [GUI 规范](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/gui-ui-guidelines.md) · [Web 宿主](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/gui-web-host-interface.md) · [加载期间输入](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md) · [窗口尺寸变化](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/architecture-decisions/ARD-003-resize-repaint-and-history-policy.md) · [历史复制](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/tui/native-terminal-core/key-designs/KD-018-transcript-reader-and-copy-semantics.md)

---

[← 事件、追踪与诊断](32_events_diagnostics.md)　·　[目录](00_index.md)　·　[Rust 工程结构与依赖 →](34_rust_workspace.md)
