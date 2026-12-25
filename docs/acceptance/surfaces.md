# V08 · Web 和桌面实操

两个真实进程分别创建全新合成仓库。使用 --exercise 本地教学响应，工具实际写入和隔离执行。脚本仅从公开启动入口、图形交互和文件结果验收。截图中的临时路径和会话均为合成数据。两端独立复跑 [check.py](../../scripts/acceptance/check.py) 核对源文件和验收文件全部字节，原始减法退出 1，修改成加法后退出 0 且输出 2 checks passed。

## 浏览器

使用 Chrome stable、Playwright Core 1.66.1、本机随机端口和一次性地址。通过 [脚本](../../scripts/acceptance/web.cjs) 操作页面。

- 初次打开见[空白工作台](screens/web-dark.png)，能核对文件、模型和命令。实测浅色、深色、缩放至 130%、长输入、Tab 焦点、Ctrl+Enter 提交与 Esc 取消慢响应。HTML 样式的用户输入保持文本。
- 待审批时关闭服务，页面显示连接中断。重启后恢复会话。对新任务在请求成功后模拟丢失一次回执，提示核对记录。追读后总计三条用户任务，未重复提交。审批时模拟离线，按钮禁用。重新联网能继续处理。
- 同意复现后看到失败断言和[可核对的差异](screens/web-review.png)。窗口收窄至 [340×650](screens/web-narrow.png) 无横向溢出。双击拒绝后源文件未改。另批新提案、批准复测，出现[验证依据](screens/web-verified.png)，输入框已清空。滚动后可回到最新，重启仍显示结论，刷新丢失短期令牌后禁止继续。
- 首轮发现当前提案与记录重复、丢失回执后输入还可再次直接发送、滚动时丢失最新位置。改为当前提案只在审批区显示，未知结果清空待发输入并提示核对，随内容尺寸调整滚动，复跑通过。

## 独立 GTK 窗口

使用 [桌面脚本](../../scripts/acceptance/desktop.sh) 在私有 Xvfb 上启动原生 GTK3 与 WebKitGTK 4.1 窗口。使用 xdotool 驱动实际鼠标和键盘，截图只取测试窗口所在区域。首轮虚拟屏显示空白，软件渲染下实测完成。未验证物理显示器、Wayland 或 GPU 合成。测试自动定位使用浅色、1160×800 和默认字号，换主题或系统缩放须人工复核。

- [首次启动](screens/desktop-intro.png) 从任务框提交慢响应，Esc 后[确认已停止](screens/desktop-stopped.png)。待审批时强制退出，再启动看到[上次运行中断](screens/desktop-recovered.png)和只读提案，未执行。
- 长任务通过剪贴板输入、Tab 切换焦点、鼠标发送。验证 [Ctrl 加号缩放](screens/desktop-zoom.png) 和 Ctrl+0 还原，窗口缩至 465×630 再恢复。命令批准后复现失败，拒绝修改并对照原文件，[新提案与拒绝记录](screens/desktop-resubmit.png)分别有独立序号。
- 双击批准新写入后仍须单独批准复测。[上滚查阅](screens/desktop-scroll.png)，Ctrl+Q 关闭并[重启复核](screens/desktop-reopened.png)，显示基线 #15 和复测 #26。实际窗口未复用浏览器上下文。

## 重跑

工程根执行，另需 Chrome、Node.js 22+、Python 3、Pillow、PyGObject、GTK3、Xvfb、xauth、xdotool、dbus-run-session。测试机缺少系统 Xvfb 和 xdotool，使用本机发行版相应包解压到临时目录加入 PATH 和库搜索路径。

```sh
cargo build --frozen --features desktop
python3 scripts/acceptance/access.py
tools=$(mktemp -d)
npm install --prefix "$tools" --ignore-scripts playwright-core@1.66.1
NODE_PATH="$tools/node_modules" node scripts/acceptance/web.cjs
sh scripts/acceptance/desktop.sh
```

准入测试包括跨源、错误 Host、重复头、单次启动码、凭证互用、未知字段、超大请求和旧审批。到期边界和 RPC 正忙时撤权在 cargo test --bin loushang 中使用受控时钟边界验证，未实际等待 30 分钟。

## 6a8f8c8c1 逐图核对

Codex 核对真实测试截图和脚本断言。只记录实际可见状态，脚本发现页面异常或 HTTP 错误状态会失败。Chrome 合成会话已重新执行，脚本退出 0。

| Web 证据 | 预期与核对结果 |
| --- | --- |
| [深色首屏](screens/web-dark.png) | 左侧限定两个文件、固定验证命令，底部为本地练习输入，中央有任务示例。可达 |
| [审批](screens/web-review.png) | 原断言错误可见，下方有第 17 项提案、完整差异和两个不同动作。没有覆盖 |
| [340×650](screens/web-narrow.png) | 侧栏收起，预览获得焦点，按钮与差异可见。打开侧栏再 Esc 收起，双击拒绝后文件未改 |
| [320×520](screens/web-short.png) | 前次已拒绝和新提案 #20 分开显示。预览有独立滚动区，两个按钮和停止均可达。放大至 130% 时视口仅显示局部，按 End 阅读，Tab 依次确认焦点在拒绝和批准，Enter 批准写入，再按同样方式批准复测。恢复原比例后滚动并点击回到最新，缩放下未依赖鼠标坐标 |
| [完成](screens/web-verified.png) | 实测脚本报告 2 checks passed，结论区显示基线 #15、复测 #26，发送框空白 |

### 桌面逐图核对

Codex 逐图核对，窗口几何为 (0,0) 1160×800，窄屏为 465×630，截图取虚拟屏原窗口区域，窄屏右侧黑色是未占用的虚拟屏。固定环境两次完整运行均退出 0。核对第一份时发现 zoom 与 check 图相同，增加侧栏确实变宽并还原的条件后重新跑完整流程。下表仅 zoom 使用第二次同版本程序复验截图，两次均在独立合成副本中核验文件。最初 cargo test 还会生成不含 desktop 的本地二进制，已用带 desktop 特性的二进制复验。

| 桌面证据 | 核图结论 |
| --- | --- |
| [intro](screens/desktop-intro.png) · [generating](screens/desktop-generating.png) · [stopped](screens/desktop-stopped.png) | 初始焦点在输入框。提交 #1 后显示处理中和停止按钮；Esc 后显示已停止，#2 为取消记录，可再输入 |
| [before-disconnect](screens/desktop-before-disconnect.png) · [recovered](screens/desktop-recovered.png) | 提案 #7 有批准和拒绝。重开 #7 只读，#8 上次运行中断，无批准按钮 |
| [focus](screens/desktop-focus.png) · [check](screens/desktop-check.png) | 长文本输入后焦点在发送按钮。发送后预览 #13 获得焦点，固定命令与输入清晰 |
| [zoom](screens/desktop-zoom.png) · [narrow](screens/desktop-narrow.png) · [restored](screens/desktop-restored.png) | 放大时侧栏由约 274 增至 301 像素。缩窄时收起侧栏，命令换行且两个审批动作可见。还原后仍待同一项 #13 |
| [diff](screens/desktop-diff.png) · [resubmit](screens/desktop-resubmit.png) | 可见原始失败及 #17 的减号变加号。#18 已拒绝，下一次提案为 #20，脚本检查原文件未改 |
| [retest](screens/desktop-retest.png) · [verified](screens/desktop-verified.png) | 双击批准后 #21、#22 分别为批准和写入记录，#24 仍等待独立决定。批准后 #26 确认两条断言通过 |
| [scroll](screens/desktop-scroll.png) · [reopened](screens/desktop-reopened.png) | 上滚可见实际写入差异和回到最新。重开后显示就绪及原始基线 #15、复测 #26，无新执行 |
