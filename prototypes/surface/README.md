# 工作台交互原型

使用 Node.js 22+ 从项目根运行 node prototypes/surface/test.mjs 和 node prototypes/surface/example.mjs。前端和假服务通过同一份动作投影验证审批、取消、恢复、过期序号和结果不明。tick、fault、unknown 只能模拟服务内部变化。

浏览器验证使用临时目录，只复制原型及其导入的动作文件。另装 Chrome stable 与 playwright-core 1.66.1。以下命令在首个终端运行，第二个终端把端口替换为实际值，并按本机安装位置配置 NODE_PATH。

```sh
d=$(mktemp -d)
mkdir "$d/web" "$d/prototypes"
cp -r prototypes/surface "$d/prototypes"
cp web/actions.mjs "$d/web"
python3 -m http.server 0 --bind 127.0.0.1 --directory "$d"
```

```sh
node prototypes/surface/browser.cjs http://127.0.0.1:端口/prototypes/surface/
```

浏览器通过按钮模拟失联、响应丢失与恢复，验证 340px 窗口和键盘。完整应用需要独立执行准入、隔离、真实进程、浏览器和桌面验证。
