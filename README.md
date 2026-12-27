# Loushang Rust

面向复杂工作的组织、运行、治理与交付。Rust V1 从软件研发场景开始，目标是让用户能审阅执行计划、控制工具权限、恢复中断的会话，并用实际差异和测试结果验收工作。

- [持续研发 Goal](docs/GOAL.md) · [逐包重审台账](docs/reviews/README.md)
- [完整产品目标与交付范围](docs/PRODUCT.md)
- [首个修复流程的验收报告与剩余限制](docs/acceptance/README.md) · [图形端实操截图](docs/acceptance/surfaces.md)
- [研发进度与验证入口](docs/STATUS.md)
- [V1 目标与验收清单](docs/V1.md)
- [Rust 设计](docs/design/README.md)
- [上游分析](docs/baseline/system/README.md) · [Python 版参考资料](docs/references/README.md)
- [开发工作规范](AGENTS.md)

## 在 Linux x86_64 试用

准备稳定版 Rust 与 Cargo（实测 1.100.1）、pkg-config、OpenSSL 开发库、bubblewrap、util-linux、Git、Python 3。验证命令需要可用的非特权用户命名空间，隔离失败会停止执行。使用普通用户，保持工作区和私有状态目录分开。

```sh
cargo build --locked
bin="$PWD/target/debug/loushang"
sample="$(mktemp -d)"
"$bin" sample --root "$sample/project"
"$bin" cli --exercise --root "$sample/project" --state "$sample/state"
```

在已有仓库中只想定位代码时，先按[本机查找说明](docs/design/apphost/10-browse.md)配置完整私有目录清单，再运行 `"$bin" browse --root . --tree src --ext rs`。确认范围后输入 `/total` 查找，再输入编号读命中行。用 `+` 和 `-` 向后或向前读六行。此入口不调用模型，也不运行项目命令。

试用上面的离线练习时，输入「修复加法，拒绝后再申请一次」。这是本地练习，模型为固定脚本，审批、写文件、跑断言和日志均为实际操作。看到验证命令，读完再输入 `:yes 7`，用屏幕当前序号替换 7。首次写入用 `:no 序号`，查看文件未变。再次收到提案后核对一行差异，批准修改和原命令复测。最后应见「修复已验证」、基线与复测序号。输入 `:quit`，再次执行同一启动命令查阅记录。

将 `cli` 换为 `tui` 打开终端界面。按 Enter 提交，PgUp / PgDn 翻页，Ctrl+C 退出。Esc 会清空输入框。任务运行中或等待审批时，Esc 还会请求停止，请查看状态确认结果。窗口变窄时，底部会隐藏部分提示，按键仍然有效。

关闭一个客户端后再重开。所有端共用会话，审批不会继承。执行中断且结果不明时，终端用 `:resolve 备注` 记录一次观察，最多 512 字节。备注不会解除待核实状态。当前客户端尚未接入跨进程的原执行方确认，失联后不能在此会话继续，也不要盲重试。

## 连接模型和自己的仓库

`loushang models` 无需凭证，列出内置目录的 44 个绑定、协议、基础 URL 和工具支持。模型身份为 provider:endpoint:model。产品使用支持工具与环境变量 API Key 的绑定。需要外部令牌的绑定通过 [AI SDK](docs/design/ai/README.md) 使用。该目录对照 [Python 能力基准](docs/baseline/ai/README.md)，各端点实测状态见[验收记录](docs/acceptance/README.md#逐端点核对)。

选择可发送给服务商的文件和测试输出，先自行检查敏感信息。从 `"$bin" models` 中选择支持工具调用和 API Key 的完整模型 ID，赋给 MODEL_ID。另行安全配置对应端点的环境凭证。发送任务会产生实际 API 费用。

```sh
"$bin" sample --root "$sample/live"
"$bin" cli --root "$sample/live" --state "$sample/state" \
  --model "${MODEL_ID:?请先用 models 选择完整 ID}" \
  --read test_addition.py --edit addition.py \
  --check /usr/bin/python3 -B test_addition.py
```

- 读权限允许直接取用文件。写入仅可提议替换现有文本。每次写入或验证均需单独确认。--check 后全部参数属于用户指定的验证命令，输入仅为授权副本。参见[隔离和限制](docs/design/hosting/01-workspace.md)。
- 日志包含会话文本、工具结果和差异，存放在 --state 或默认用户状态目录下的 loushang/sessions，目录限本人使用。--session 显式命名，工作区、授权、产品或模型不匹配会拒绝打开。默认只在本地显示历史，--history 允许向当前模型重发最近成功问答摘录。
- 加入 --plugin data/inspect.json 查看本地扩展声明和摘要。核实后追加 --enable 摘要 并重新启动，启用 inspect_source 只读能力。撤下 --enable 重启即停用。须放在 --check 前。详见[扩展契约](docs/design/production/01-capabilities.md)。

## 来源与归属

本项目包含北京楼上星链软件开发有限责任公司开发的软件和文档。见 [LICENSE](LICENSE)、[NOTICE](NOTICE) 和[模型数据来源](data/README.md)。

## 开发入口

- [Coding 执行与交付契约](docs/design/01-system.md) · [内存原型及运行方式](prototypes/coding/README.md)
- [AI 目录契约](docs/design/ai/01-catalog.md) · [模型选择示例](examples/select_model.rs)
- [模型调用与网络验证](docs/design/ai/03-transport.md) · [Agent 循环](docs/design/agent/01-loop.md)

## Web 和桌面工作台

使用已配置的合成目录或自己的仓库。下列示例各开一份新项目。桌面版需要 GTK3 和 WebKitGTK 4.1 及开发库，编译启用 desktop 后四种模式都可用。

```sh
cargo build --locked --features desktop
"$bin" sample --root "$sample/browser"
"$bin" web --exercise --root "$sample/browser" --state "$sample/state"
# 用 Ctrl+C 停止本机 Web 服务后再执行下面两行
"$bin" sample --root "$sample/desktop"
"$bin" gui --exercise --root "$sample/desktop" --state "$sample/state"
```

Web 打开终端第一行的一次性私有链接，不要转发或写入共享日志。两分钟内绑定，30 分钟后失效。刷新页面需关闭服务后重新启动。桌面版使用独立窗口，Ctrl+Q 退出。输入任务后 Ctrl+Enter 发送，Esc 停止整轮任务。「拒绝」只影响当前提案。未收到确认时先检查会话与文件。重启复用原有参数，不再运行 sample。虚拟显示空白时可用 WEBKIT_DISABLE_COMPOSITING_MODE=1 启动桌面端。

[两端实操与重跑说明](docs/acceptance/surfaces.md) · [工作区全面验证脚本](scripts/check-workspace.sh)。后者需要 Node.js 22+ 和桌面开发库，先运行 cargo fetch --locked，再运行 sh scripts/check-workspace.sh。
