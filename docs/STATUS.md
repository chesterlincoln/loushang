# Loushang Rust V1 研发状态

**Coding 已可本机试用，V1 整体验收未通过。** [逐项验收](acceptance/README.md) · [整体终审](reviews/system/acceptance.md) · [启动方法](../README.md) · [设计与评审索引](design/README.md)

## 恢复入口

先读 [AGENTS.md](../AGENTS.md) 和[基线 1.1](V1.md)。执行 `git status --short --branch` 和 `git log -1 --oneline` 核实工作区。起点 dd67b07ea，开发分支 rust/main，按授权本地提交，不推送。保留既有未跟踪的 .loushang/，不读取或提交。最近安装及完整回归对应程序 6a8f8c8c1。随后的归档提交仅更新文档、证据和桌面缩放验收脚本。

- V01–V03、V05–V08 已有通过证据。V09 已有工程检查和 1.0 终审记录，待 1.1 的 V04 完成后复审。远程 CI 未运行。
- V04 按[新版要求](V1.md#线上核验目标)走 MCP。DeepSeek 与 Kimi 的 MCP 文本问答连通性已确认，两条 Rust Coding 路径均已完成首次实测，待清洁安装复核。旧版 [DeepSeek](acceptance/deepseek-installed.txt) 与 [Kimi](acceptance/kimi-installed.txt) 走官方直连，仅保留历史记录，无需等待官方账户充值。
- 程序位于本机 target/v1-linux-x86_64/loushang。先用 `target/v1-linux-x86_64/loushang models` 复查，缺失时按[构建步骤](acceptance/README.md)安装。须使用支持用户命名空间的 Linux 主机。
- M01 已接入 --mcp 和 [离线示例](../prototypes/mcp/README.md)。运行 `python3 -B scripts/acceptance/mcp.py` 检查协议与取消。真实验收使用 `python3 scripts/acceptance/cli.py deepseek` 和 `python3 scripts/acceptance/cli.py kimi`，各自传入 --binary 指定安装产物，再以 [check.py](../scripts/acceptance/check.py) 独立复验。后续更新终审。

## 里程碑

| 范围 | 程序提交 | 契约与验证 |
| --- | --- | --- |
| 交付基线与原型 | 591b54c08、5488563da | [Python 现状](baseline/system/README.md) · [架构评审](reviews/system/architecture.md) · [Coding 原型](../prototypes/coding/README.md) |
| AI | c02de7383、799219193、bfd8de606 | [Python 能力基准](baseline/ai/README.md) · [三节点设计](design/ai/README.md) · [12 个提供商、14 个端点、44 个绑定](acceptance/README.md#逐端点核对) |
| Agent | dbe4d0f25 | [唯一模型和工具循环](design/agent/01-loop.md) |
| Harness、工作区和本地插件 | c602b21e9、e82402e17、a744dc362 | [会话与治理](design/harness/README.md) · [隔离执行](design/hosting/01-workspace.md) · [声明式插件](design/production/01-capabilities.md) |
| Coding 与 AppHost | 0e158c202、a744dc362、bb4ecacd3 | [方法与履约](design/production/02-coding.md) · [应用操作](design/apphost/01-service.md) |
| 客户端 | 51813bdd1、377e82e27、6a8f8c8c1 | [CLI 与 TUI](acceptance/terminals.md) · [Web 与桌面 GUI](acceptance/surfaces.md) |

各实现节点已完成设计与实现两轮三方评审。日常执行相关测试与示例，大模块做集成验证。最终以空构建目录执行 `sh scripts/check-workspace.sh`，138 项测试通过，14 个 Rust 示例逐一运行，详见[完整回归记录](acceptance/workspace.txt)。后续改进见[验收报告](acceptance/README.md#复验与观察)。
