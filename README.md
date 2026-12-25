# Loushang Rust

面向复杂工作的组织、运行、治理与交付。Rust V1 从软件研发场景开始，目标是让用户能审阅执行计划、控制工具权限、恢复中断的会话，并用实际差异和测试结果验收工作。

- [V1 验收报告与剩余限制](docs/acceptance/README.md) · [图形端实操截图](docs/acceptance/surfaces.md)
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

输入「修复加法，拒绝后再申请一次」。这是本地练习，模型为固定脚本，审批、写文件、跑断言和日志均为实际操作。看到验证命令，读完再输入 `:yes 7`，用屏幕当前序号替换 7。首次写入用 `:no 序号`，查看文件未变。再次收到提案后核对一行差异，批准修改和原命令复测。最后应见「修复已验证」、基线与复测序号。输入 `:quit`，再次执行同一启动命令查阅记录。

将 cli 换为 tui 打开终端界面，Enter 提交、Esc 停止、PgUp / PgDn 翻页、Ctrl+C 退出。关闭一个客户端后再重开。所有端共用会话，审批不会继承。操作中断且结果不明时先人工核实仓库，终端用 `:resolve 核实说明` 记下检查结论。

## 通过 MCP 运行 Coding

四端使用同一个 `--mcp` 参数。它指向工作区外、本用户私有的 JSON 文件，指定可信的本地 stdio 服务。服务拥有当前用户的执行权限，请仅使用自己核实过的程序和配置。工具只返回完整文本建议，Rust 校验每次提案并管理审批。连接失败会停止，绝不回退到直连。仅在允许发送任务、授权文件和测试结果时使用，线上服务可能计费。

已配置本机 Codex 的 DeepSeek、Kimi 问答服务时，用 Python 3.11+ 从配置导出一个新文件。导出器只适配以 Python 隔离模式启动、同目录有 service.toml 的本地问答服务。服务指定的凭证变量须在环境中可用，禁止把密钥写入 JSON。下面在新建合成仓库中启动 Kimi。切换到 DeepSeek 时，将 kimi 换成 deepseek，并使用新的临时目录。

```sh
bin="$PWD/target/debug/loushang"
sample=$(mktemp -d)
python3 scripts/mcp_profile.py kimi "$sample/mcp.json"
"$bin" sample --root "$sample/live"
"$bin" cli --root "$sample/live" --state "$sample/state" \
  --mcp "$sample/mcp.json" \
  --read test_addition.py --edit addition.py \
  --check /usr/bin/python3 -B test_addition.py
```

输入「先读取两个文件，复现失败，修复加法并复测。首次写入如果被拒绝，请重新提议一次」。按当前序号逐次核对。重新打开时沿用原配置和路径。参见[离线 MCP 示例](prototypes/mcp/README.md)。

`loushang models` 仍列出与 [Python 基准](docs/baseline/ai/README.md)一致的 44 个内置绑定。MCP 服务配置独立于内置目录。原有 `--model` 与 `--mcp` 互斥，研发、评审和真实验收统一使用 MCP。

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
