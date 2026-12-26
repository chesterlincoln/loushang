# Loushang Rust V1 验收报告

本机可试用 Coding。**V1 尚未通过整体验收**。Kimi 官方模型的账户配额阻断了真实修复。没有替换服务商、改用其他密钥或用评审结果抵扣该项。

## 可复现版本

- 程序与 Cargo.lock 对应 rust/main 的 6a8f8c8c16303d57f6df33a88821b763cbe14ed2。随后的验收脚本仅增强桌面缩放检测。按[使用说明](../../README.md)可重新构建。代码未推送，未对外发布。
- Linux x86_64，rustc 1.100.1，Node.js 24.18.0，bubblewrap 0.12.0，Chrome 159.0.8154.112，GTK3 3.24.52，WebKitGTK 4.1 运行库 2.52.6。Linux 用户命名空间可用。用现有系统包和锁定依赖缓存，从 git archive 的新目录与空 target 构建，不代表全新系统安装。
- 完整[回归脚本](../../scripts/check-workspace.sh)与安装均退出 0。保留[逐项测试与示例清单](workspace.txt)。测试 138 通过，0 失败，0 忽略。14 个 Rust 示例逐一执行，其中 live 无参数。JS 状态测试与示例通过。另启用 desktop 编译及 Clippy。CI 配置已更新，未运行远程 CI。
- 清洁安装产物 loushang 0.1.0 为动态链接的本机调试构建，SHA-256 为 3af4f648ece717f4eac9f549f473816215f49b24d8381505953d19bb58e88d62。本机副本在 target/v1-linux-x86_64/loushang，不纳入 Git，cargo clean 后须重建。下述命令在项目根运行，先按 README 准备工具链与依赖。

```sh
dir=$(mktemp -d)
git archive 6a8f8c8c1 | tar -x -C "$dir"
cd "$dir"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=10
cargo fetch --locked
sh scripts/check-workspace.sh
cargo install --path . --frozen --features desktop --debug --root "$dir/installed"
"$dir/installed/bin/loushang" models
```

## 按[基线 1.0](../V1.md)核对

| 编号 | 结果 | 证据与限制 |
| --- | --- | --- |
| V01 | 通过 | 两轮独立归档构建。最终安装的二进制经过四端实操。launcher 无凭证可列模型和查看本地记录，有明确的缺失变量提示 |
| V02 | 通过 | 对照 [Python 固定版本](../baseline/ai/README.md)，12 个提供商、14 个端点、44 个绑定；源目录摘要、模型身份、简写歧义、扩展与刷新失败均有验证 |
| V03 | 在约定的协议范围通过 | [三协议实测范围](../design/ai/03-transport.md)。Chat Completions、Responses、Messages 各有本地 HTTP 完整与流式、工具往返、用量、断流、认证与取消验证。应用层另测预检、结构化结果、重试和计价。线上只证实 DeepSeek 修复，不推定 44 项可在线调用 |
| V04 | **未通过** | 最终安装的 [DeepSeek](deepseek-installed.txt) 实际读取 #3、#4，基线失败 #8，拒绝 #11 后确认未改，批准 #14，写入 #15，复测 #19，正常结束 #21，重开复核通过。[Kimi](kimi-installed.txt) 同任务在调用阶段退出 1，未进入工具、未改源码。向官方 api.moonshot.cn 的固定最小请求再次返回 429 exceeded_current_quota_error。需要 MOONSHOT_API_KEY 对应账号可用额度后重跑 |
| V05 | 通过 | [工作区](../design/hosting/01-workspace.md)与[治理](../design/harness/02-governance.md)覆盖拒绝、过期、重复、撤权、越界、命令断网、限额与取消回收。脚本对照真实文件，审批与执行分开。只对受控宿主能力验证，不防同用户恶意竞争 |
| V06 | 通过 | [会话](../design/harness/01-session.md)及[应用宿主](../design/apphost/01-service.md)验证故障、重放和人工核实。真实终端断开、窗口强制结束、浏览器丢回执后分别恢复。待核实操作和重复说明通过宿主测试验证 |
| V07 | 通过 | [插件](../design/production/01-capabilities.md)权限、依赖、更新、冲突与旧句柄检查。安装产物通过 data/inspect.json 核对未启用、错摘要拒绝、启用后真实读取 inspect_source、重启撤下后调用 read。方法由 [Coding](../design/production/02-coding.md) 组合，验证履约证据、失效及伪造结果 |
| V08 | 通过 | [CLI、TUI](terminals.md)与[Web、独立桌面](surfaces.md)实操。安装后四端均用新副本执行本地练习，文件、验证进程和审批真实。拒绝不改文件，重提后只将一处减号改为加号，原测试字节不变，独立复跑从失败到两条通过 |
| V09 | 工程验证通过，发布仍受 V04 限制 | 各节点两轮记录见[正式设计索引](../design/README.md)及[整体终审](../reviews/system/acceptance.md)。本机完整验证覆盖默认特性、桌面构建、所有示例和四端，未做其他平台发行验证 |

### 逐端点核对

用已安装的 `loushang models` 汇总下表。内置数据与 [Python 上游快照](../baseline/ai/README.md) 的 models.json 逐字节相同。[路由测试](../../tests/routes.rs)对每个绑定检查请求准备、上游模型名、认证隔离和协议字段。三种协议在本地回环服务上分别验证。表中“未测”指没有向该端点发起真实生成验收。

| 提供商 | 端点 | 协议 | 离线绑定数 | 真实 Coding |
| --- | --- | --- | ---: | --- |
| anthropic | anthropic-messages | anthropic-messages | 4 | 未测 |
| baidu-qianfan | openai-completions-cn | openai-completions | 3 | 未测 |
| dashscope | openai-responses | openai-responses | 4 | 未测 |
| deepseek | openai-completions | openai-completions | 2 | deepseek-v4-pro 通过，其余未测 |
| kimi-code | kimi-code-anthropic | anthropic-messages | 3 | 未测，未配置独立凭证 |
| kimi-code | kimi-code-openai | openai-completions | 3 | 未测，未配置独立凭证 |
| minimax | anthropic-messages | anthropic-messages | 3 | 未测 |
| moonshot | openai-completions | openai-completions | 2 | kimi-k3.1-pro 配额不足，其余未测 |
| openai | coding-responses | openai-responses | 5 | 未测 |
| openai | openai-responses | openai-responses | 5 | 未测 |
| stepfun | openai-completions | openai-completions | 2 | 未测 |
| tencent-hunyuan | openai-responses | openai-responses | 2 | 未测 |
| volcano-ark | openai-completions-cn-beijing | openai-completions | 3 | 未测 |
| zai | openai-completions | openai-completions | 3 | 未测 |

### 复验与观察

- 真实出口仅使用全新合成任务。运行 python3 scripts/acceptance/cli.py moonshot --binary 安装路径，成功后以打印的证据目录运行 python3 scripts/acceptance/check.py 证据目录/project。须核对两文件读取、拒绝后无变化、重新批准修改、测试不变、复测、重启与实际差异，并更新整体终审。未满足时不得宣布完成。
- 安装后在同一 Linux 主机测空环境启动到进程正常退出。models 与 CLI 离线练习空输入各预热 1 次、采样 20 次，计入创建进程和加载动态库。中位数分别为 50.9、73.0 ms，第 19 个顺序统计量分别为 63.2、96.4 ms。建议同机同构建下两者 p95 超过 300 ms 时排查。该建议不约束真实网络延迟。
- 进一步改进包括长日志初次加载性能、读屏器与不同桌面环境验证、更多模型实测及细分服务商配额错误。当前 Unavailable 还可能表示临时限流；本次配额判断有独立官方调用依据。
