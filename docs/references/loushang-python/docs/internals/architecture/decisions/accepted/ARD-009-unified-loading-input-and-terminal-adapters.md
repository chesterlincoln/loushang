# ARD-009：在终端适配器后统一加载期间的输入

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/accepted/ARD-009-unified-loading-input-and-terminal-adapters.md)

## 问题与方案

Coding 仅在 Linux 上选择独立的加载期间输入与渲染职责方。macOS 和 Windows 使用主准备循环。同步准备过程可能推迟输入处理和应用回显，而屏幕上却显示“可以输入”。应用负责输入期间，终端 ECHO 被禁用。

要求的行为是：同步准备 Session 期间可以及时编辑草稿，但禁止提交；准备之后以无损、排他的方式移交输入。Session 准备和 Product 绑定必须保留在主线程。

| 方案 | 行为及代价 |
| --- | --- |
| 保留平台特有的启动分支 | 在使用主循环的平台上仍存在输入及回显延迟 |
| 将 Product 准备移至工作线程 | 改变回调、ContextVar 和 Session 职责归属；显著扩大修改范围 |
| 共享加载职责方并适配终端输入 | 已选定；保留 Product 职责归属，并将原生平台差异限定在 TUI 中 |

## 已接受的契约

`LOAD-INPUT-001`：原生终端在所有操作系统上采用同一启动顺序：进入一个终端租约；启动独立的加载输入与渲染职责方；观测其第一帧；在主线程准备 Product；请求移交；取消并等待最后一次读取和加载工作线程结束；绑定 Product UI；按照加载策略消费积压输入，直到输入边界为空；启用提交。

`LOAD-INPUT-002`：TUI 负责 `NativeTerminalInputReader` 和原生后端选择。读取器具有排他性，可以取消，且只有在前一次读取结束后才可以移交。取消保留未完成的解码和原生按键状态。边界检查不消费任何内容，并拒绝正在进行的读取。任何绑定事件循环的任务或阻塞式原生读取都不得在移交之后继续存在。

Linux 与 macOS 共享 POSIX 增量 UTF-8 读取器。Windows 直接轮询 Win32 输入记录：排他的职责方在调用 `ReadConsoleInputW` 前通过 `PeekConsoleInputW` 确认输入可用性。它保留虚拟键码和扫描码为零的 VT 字符，转换原生扩展按键及重复按键，并保留 UTF-16 和 VT 突发输入状态。非文本记录不阻止准入。取消后不得有辅助线程继续读取控制台。现有模式适配器负责原生设置与恢复。[Win32 输入契约](https://learn.microsoft.com/en-us/windows/console/low-level-console-input-functions) 定义不消费输入的即时窥视及可用记录读取。

`LOAD-INPUT-003`：HarnessTUI 负责加载策略、渲染、解析器与草稿移交、等待清理完成和启用提交。它依赖读取器端口，绝不依赖原生实现。Coding 负责 Product 准备及绑定；原生输入与注入的类文件输入之间的区别属于能力差异。

工作线程绝不运行 Product 动作。加载期间输入的文本保持为未发送草稿；加载期间的 Enter 不得在就绪后变为隐式提交。输入及 Product 清理全部完成后恢复租约，包括取消或失败的情况。注入的流保留异步运行器。Hosted/mux/RPC 路由以及工作区和 Session 格式保持不变。
