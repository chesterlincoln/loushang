# Loushang Rust V1 研发状态

从这里恢复。先读 [AGENTS.md](../AGENTS.md) 和[基线 1.0](V1.md)，执行 `git status --short --branch`、`git log -1 --oneline`，核对当前节点的文件和验证结果。当前版本以工作区 HEAD 为准，未提交文件以实际状态为准。评审依据按各记录中的快照定位。

## 决策与执行

- 在 `rust/main` 适时本地提交，不推送。用户已有的未跟踪 `.loushang/` 不纳入提交，不作为评审输入。已确认 Linux x86_64、CLI、TUI、Web、桌面 GUI 四端和两家真实模型验收；产品能力参照 Python，不能缩成只支持两家。后续由 Codex 结合两方评审自主决策，不反复征询。
- 日常只查变动范围，运行对应示例。完成大模块时做集成，最后跑全套测试与真实验收。两轮评审、修复与复验按工作规范执行。
- 起点 `dd67b07ea` 只有文档。上游对照 [31d3e7ca651e](baseline/system/README.md)。Rust 1.100.1、Cargo 1.100.1，已安装 rustfmt、Clippy。宿主 Linux 的 bubblewrap 在独立命名空间执行 true 成功，开发沙箱内禁止嵌套创建命名空间。此项仅为环境探测。

## 里程碑与恢复点

| 阶段 | 验收 | 状态 |
| --- | --- | --- |
| 总体设计与最小任务原型 | V04–V07 的契约预演 | [架构设计轮](reviews/system/architecture.md)通过，已接通真实 CLI 路径 |
| AI 目录、调用和协议 | V02、V03 | [参考清单](baseline/ai/README.md)，三节点两轮通过，线上范围受限 |
| Agent、Harness 与受控工具 | V04–V06 | 两轮通过，受控命令需 Linux 用户命名空间 |
| 方法、工作记录、插件与 Coding 装配 | V04、V07 | 两轮通过，真实仓库联测 25 项通过 |
| AppHost、共享操作和四端体验 | V01、V08 | 宿主与终端两轮通过，图形端实现验收中 |
| 清洁安装、双厂商实测、完整回归与三方终验 | V01–V09 | 待验收 |

## 当前节点

- 里程碑起点 `591b54c08`。总体设计与 [Coding 内存原型](../prototypes/coding/README.md)通过三方设计轮，5 个断言场景及示例通过，真实执行和持久化另验。
- [AI 01](design/ai/01-catalog.md) 实现 `c02de7383`、[AI 02](design/ai/02-invocation.md) 实现 `799219193`，两轮完成。44 项目录、选择与扩展 V02 通过。
- [AI 03](design/ai/03-transport.md) 原型 `9662b610f`，正式实现 `bfd8de606` 两轮完成。运行 `sh scripts/check-ai.sh`，共 61 项通过，覆盖三协议完整与流式回环、取消断开、工具往返、错误与限额。运行五个示例入口，其中 live 不带参数。远程 CI 尚未执行。
- [Agent](design/agent/01-loop.md) 原型 `24cd370f9`，正式实现 `dbe4d0f25`，两轮完成。`cargo test --frozen --test agent` 10 项和 `cargo run --frozen --example agent` 通过。

## 真实模型限制

- 先在固定合成提示上运行流式探测。DeepSeek V4 Pro 首次收到 OK，增量与结果一致。Kimi K3.1 Pro 使用 Moonshot 官方端点，列模型成功且存在该 ID，生成请求为 429，exceeded_current_quota_error，提示余额不足。缩短输出预算和宿主网络复核没解决。不更换凭证目的地。DeepSeek 通过 CLI 实际读取、基线失败、拒绝后重新审批、修改减号为加号、两条断言通过及重启复查。Kimi 同任务在调用时失败，评审模型不能抵扣。

## 会话、工作区与本地扩展

按各节点评审记录区分已完成和复核中。工作区原型 88ed0e80c，审批预览补充 435cedee4。用 cargo test --frozen --test 名称 及 cargo run --frozen --example 名称 重跑对应项。

- [会话基准](baseline/harness/README.md) · [H01](design/harness/01-session.md) · [评审](reviews/harness/01-session.md)。e82402e17，三方两轮完成。session 真实文件锁与原子日志 12 项、替换后同步故障单测和示例通过。内存构造仅内部回放。
- [工作区基准](baseline/hosting/README.md) · [W01](design/hosting/01-workspace.md) · [评审](reviews/hosting/01-workspace.md)。workspace 真实宿主验证 14 项、示例通过，含隔离命令先失败再通过、无网络、双流截断及取消清理。需要 Linux bubblewrap 和允许用户命名空间的环境。
- [产品与扩展基准](baseline/production/README.md) · [P01](design/production/01-capabilities.md) · [评审](reviews/production/01-capabilities.md)。e82402e17，三方两轮完成。plugins 6 项、plugin 示例通过。已集成到 Coding。
- [H02](design/harness/02-governance.md) · [评审](reviews/harness/02-governance.md)。governance 7 项、示例通过，验证按完整签名和代次审批、取消与未知结果，初验通过，下见装配结果。

## 跨层装配

- [Coding](design/production/02-coding.md) · [方法与履约评审](reviews/production/02-coding.md)。实际工作区、会话、插件、隔离验证与方法初次组合，cargo test --test coding 及示例已运行。追加二次编辑反例，冻结计划输入，三方复核通过。
- [宿主基准](baseline/apphost/README.md) · [应用操作](design/apphost/01-service.md) · [评审](reviews/apphost/01-service.md)。真实异步服务 8 项、示例与 Clippy 通过，覆盖关停、接管、重复和恢复。两轮完成。
- H02 当前已接入唯一 Agent 循环，governance 9 项及 governance、run 示例通过，两轮评审完成。W01 两轮评审通过，17 项集成和 1 项单测通过，含同输入复验、旧计划拒绝和指纹绑定。
- Linux 客户端准备使用 clap、crossterm、hyper 及可选 desktop 特性 GTK3/WebKitGTK。cargo check --locked --lib --features desktop 已在本机验证依赖可构建，终端已实操，桌面实操另验。

## 终端与图形工作台

W01、H02、C01 复核 a744dc362，A01 实现 bb4ecacd3。U01 真实终端、启动器、合成练习和测试 51813bdd1，见[操作证据](acceptance/terminals.md)与[评审记录](reviews/apphost/02-clients.md)。U02 图形交互原型 bf671423a 已运行 Chrome 340px 检查，见[评审](reviews/apphost/03-web.md)。V04 仍缺 Kimi 官方调用成功证据。下一步验证图形端、清洁安装、最终回归及整体验收。
