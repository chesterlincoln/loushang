# Loushang Rust V1 研发状态

**Coding 已可本机试用，V1 整体验收未通过。** [逐项验收](acceptance/README.md) · [整体终审](reviews/system/acceptance.md) · [启动方法](../README.md) · [设计与评审索引](design/README.md)

## 恢复入口

先读 [AGENTS.md](../AGENTS.md) 和[基线 1.2](V1.md)。开发分支 rust/main，按授权本地提交，不推送。保留既有未跟踪的 .loushang/，不读取或提交。

已撤销把评审 MCP 嵌入产品的三次误改，恢复 bf6fb2004 的程序和原始验收记录。历史记录为基线 1.0，不能作为 1.2 放行依据。下一步对照 lane/gui 验证自定义模型目录，分别执行两家真实模型修复，重新验收四端与三方终审。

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
