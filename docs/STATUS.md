# Loushang Rust V1 研发状态

从这里恢复。先读 [AGENTS.md](../AGENTS.md) 和[基线 1.0](V1.md)，执行 `git status --short --branch`、`git log -1 --oneline`，核对当前节点的文件和验证结果。当前版本以工作区 HEAD 为准，未提交文件以实际状态为准。评审依据按各记录中的快照定位。

## 决策与执行

- 在 `rust/main` 适时本地提交，不推送。用户已有的未跟踪 `.loushang/` 不纳入提交，不作为评审输入。已确认 Linux x86_64、CLI、TUI、Web、桌面 GUI 四端和两家真实模型验收；产品能力参照 Python，不能缩成只支持两家。后续由 Codex 结合两方评审自主决策，不反复征询。
- 日常只查变动范围，运行对应示例。完成大模块时做集成，最后跑全套测试与真实验收。两轮评审、修复与复验按工作规范执行。
- 起点 `dd67b07ea` 只有文档。上游对照 [31d3e7ca651e](baseline/system/README.md)。Rust 1.100.1、Cargo 1.100.1，已安装 rustfmt、Clippy。宿主 Linux 的 bubblewrap 在独立命名空间执行 true 成功，开发沙箱内禁止嵌套创建命名空间。此项仅为环境探测。

## 里程碑与恢复点

| 阶段 | 验收 | 状态 |
| --- | --- | --- |
| 总体设计与最小任务原型 | V04–V07 的契约预演 | [架构设计轮](reviews/system/architecture.md)通过，真实路径待集成 |
| AI 目录、调用和协议 | V02、V03 | [参考清单](baseline/ai/README.md)，目录已通过，调用原型验证中 |
| Agent、Harness 与受控工具 | V04–V06 | 待开发 |
| 方法、工作记录、插件与 Coding 装配 | V04、V07 | 待开发 |
| AppHost、共享操作和四端体验 | V01、V08 | 待开发 |
| 清洁安装、双厂商实测、完整回归与三方终验 | V01–V09 | 待验收 |

## 当前节点

- 基线起点提交 `591b54c08`。总体契约及 [Coding 内存原型](../prototypes/coding/README.md)已完成 A0 初审，A1 的 Kimi 请求超时，A2 三方复核通过。按原型说明运行，5 个断言场景及示例通过，未验证持久化与真实执行。
- [AI 01 目录与身份](design/ai/01-catalog.md)黑盒设计三方复审已通过。[评审记录](reviews/ai/01-catalog.md)。首轮发现解析与排序缺口，补充后 `cargo test --test catalog` 4 项通过。已运行 `select_model` 筛选、简写、歧义及精确重试，Clippy 针对上述目标通过。示例使用内存替身，不代表 44 个绑定已接通。原型提交 `d4ada1d11`。
- 进度以实测为准，项目级验证尚未完成。用户明确按最终版 Goal 自主推进，避免再次询问。每个大模块做集成，全部完成后做全面验证。

### 目录正式实现

已用编译时目录替换三项内存数据。定向验证命令 `cargo test --offline --lib ai::catalog::audit`（2 项）、`cargo test --offline --test catalog`（11 项）以及 `cargo clippy --offline --lib --tests --examples -- -D warnings` 均通过。运行 [select_model](../examples/select_model.rs) 和 [extend_catalog](../examples/extend_catalog.rs)，可列 44 项、诊断歧义、精确恢复；追加一项后仍保留原快照。AI01-I2a、I2b 三方均通过，V02 节点完成（实现 c02de7383）。AI 02 调用与结果进入原型阶段。

### AI 02 调用与结果

[调用契约](design/ai/02-invocation.md) · [评审](reviews/ai/02-invocation.md)。定向 `cargo test --offline --test invocation`、`cargo run --offline --example stream`、`cargo clippy --offline --test invocation --example stream -- -D warnings` 已跑通 10 项原型测试、流式问候和结构化语言识别。D3 的失败用量缺失已复现并修复。网络与实际并发尚未验证。已整理后续[网络协议](proposals/ai-transport.md)、[Agent 现状](baseline/agent/README.md)与[循环契约](design/agent/01-loop.md)。
D4 定向复审三方通过，开始正式运行时实现。

原型提交 `63be62e99`。正式运行时已替换替身。运行 `sh scripts/check-ai.sh`，锁定依赖，目录 2+11 项、调用 18 项、生命周期 5 项和三个示例均通过，含定向 Clippy、格式和数据哈希检查。新增 GitHub Actions 工作流尚未远程运行。AI02-Ia 至 Ic 分组进行实现评审。

### 集成复验与外部条件

- AI 02 已修复准备完成时取消的通知和缓存量缺失时成本误报。独立源副本定向验证 41 项，通过。费用断言增强后再运行 invocation 21 项通过。
- [AI 03 传输](proposals/ai-transport.md)原型提交 `9662b610f`。[设计轮](reviews/ai/03-transport.md)通过，正式实现已有 7 个回环及协议测试和 4 个公开路由测试通过。凭证不会发往回环，使用虚构令牌。以实现轮复核为准。
- [Agent](design/agent/01-loop.md)原型提交 `24cd370f9`，设计轮通过。正式实现已跑 10 项测试和 agent 示例，[三方评审](reviews/agent/01-loop.md)已完成。
- 仅在固定合成提示上运行流式探测。DeepSeek V4 Pro 首次收到 OK，增量与结果一致。Kimi K3.1 Pro 使用 Moonshot 官方端点，列模型成功且存在该 ID，生成请求为 429，exceeded_current_quota_error，提示余额不足。缩短输出预算和宿主网络复核没解决。不更换凭证目的地。此项及 V04 两次完整 Coding 闭环均未通过，不能用评审结果抵扣。
AI 02 提交 `799219193`。Ia、Ib、Ic 与修订复核均已完成。正式调用层两轮通过，V03 还需网络协议复审。
