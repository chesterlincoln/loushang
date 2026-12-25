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
