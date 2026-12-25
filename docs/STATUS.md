# Loushang Rust V1 研发状态

**Coding 已可本机试用，V1 整体验收未通过。** [逐项验收](acceptance/README.md) · [整体终审](reviews/system/acceptance.md) · [启动方法](../README.md) · [设计与评审索引](design/README.md)

## 恢复入口

先读 [AGENTS.md](../AGENTS.md) 和[基线 1.0](V1.md)。执行 `git status --short --branch` 和 `git log -1 --oneline` 核实工作区。起点 dd67b07ea，开发分支 rust/main，按授权本地提交，不推送。保留既有未跟踪的 .loushang/，不读取或提交。最终安装及完整回归对应程序 6a8f8c8c1。随后的归档提交仅更新文档、证据和桌面缩放验收脚本。

- V01–V03、V05–V08 在[约定范围](V1.md)通过。V09 工程检查与三方终审已执行，放行取决于 V04。远程 CI 未运行。
- V04 已有 [DeepSeek 真实修复](acceptance/deepseek-installed.txt)。[Kimi 官方调用](acceptance/kimi-installed.txt)在任何工具执行前失败，文件未变。官方最小生成请求返回 429 exceeded_current_quota_error。目标模型仍可列出，账户需要可用额度。Kimi 评审调用不计入产品验收。
- 程序位于本机 target/v1-linux-x86_64/loushang。先用 `target/v1-linux-x86_64/loushang models` 复查，缺失时按[构建步骤](acceptance/README.md)安装。须使用支持用户命名空间的 Linux 主机。
- 额度恢复后运行 `python3 scripts/acceptance/cli.py moonshot --binary target/v1-linux-x86_64/loushang`，再以输出目录下的 project 运行 [check.py](../scripts/acceptance/check.py)。按 V04 核实审批、文件、断言和重开记录，更新终审。不得用离线脚本或单一厂商替代。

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
