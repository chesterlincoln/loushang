# PL02-H · 嵌入式只读扩展宿主评审

[产品差距](../../baseline/plugins/host.md) · [使用契约](../../proposals/plugin-host.md) · [装配前置](assembly.md)

## PL02-H-D1 黑盒设计

2026-12-26 UTC。仅限 PL02-H.1，Rust `778bff359de674136fca6f6ebba7a0130f4138bb`、lane/gui `0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。归档位于本次工作区外的 `01a2ada0-e19f-78f1-9225-093efc874989/R2/PL02-H-D1/`。送审卷含 20 块原始材料，逐块 SHA-256 与原件和正文一致，未交付敏感信息。

| 材料 | SHA-256 |
| --- | --- |
| request.txt · 5066 行、189392 字节 | `0932726a20ffa8542e91beb45c23d8e9623cbd977b7a0398d98b46fa983cb589` |
| files.sha256 · 含现状、提案、固定依赖、全部原型改动、验证和结果 | `fbbe950d2fa4000cf1cd51f8b1b683095c0ec02459cf132e009d89585aab7fcb` |
| results.txt | `c485bb6611796d20f95c21b10c4e5453861c529c6d935d8d50b5385654577a76` |
| self.md · Codex 原型作者 | `8badbec01301422f3028022ab31f9579c3dc7b28e2447526a10af54ef426fbf8` |

原型作者自评通过。初稿只检查读请求准备后的旧句柄，未能区分重载后才送达的同名调用。加入原始工具快照，复验同名重装、接管与跨工作区拒绝。集成核对发现会话名与存储限制不一致，已对齐并与真实 Session::open 测试。外层仍须持有真实写者、串行执行权限变更和保存原请求关联。后续需避免签名与存储规则漂移。

独立工程按 `bash validate.sh` 执行格式、全部目标检查和 Clippy、4 项插件单测、11 项宿主契约和公开示例。真实工作区只读调用成功。拒绝迟到回答、失效调用和越权读取。旧入口可组成 129 项，AI 离线预检拒绝。新宿主实际检查 128 项成功，超额保留原路由。未修改主工程源码，未跑无关模块、真实模型或多端验收。

两名不继承对话的独立 Codex agent 均明确通过 PL02-H-D1，实际身份、时间与原件见归档的 attempts。双方均确认首尾词、20 块内容、字节数、SHA-256 及全部五视角，均未中断。两方仅审阅运行证据。未调用外部模型。

| 评审者及 UTC 时段 | 原件 SHA-256 | 建议及处置 |
| --- | --- | --- |
| A，`/root/wait_host_a`，05:42:53–05:43:51 | agent-a.md `5bff767b288bbb918fa253d57d4d0af19eda5a549f4662627bb8f50d9459efec` | 采纳共用签名生成、卸载重装、权限与 ID 边界、硬链接替换、同步超时说明和故障纠正。原票据与快照关联必须贯穿宿主和客户端。 |
| B，`/root/wait_host_b`，05:43:41–05:44:36 | agent-b.md `c3d78c907bb7d1a9e94bf0c66ee44e97bc267a32cfc4ae36c6460a2874e24b4c` | 采纳显式取消保旧、可控时钟、缓存期限、票据消费和 Offer 使用界限。审批界面截止提示与拒绝入口留待 H.2。 |
| Codex 集成核对通过 | integration-review.md `099d7308270177451a2564cab1d3c2614b70a14b7415414c821c650fd8c4d4cb` | 采纳真实读取、绑定与权限对照。Harness 的存储校验为私有，当前继续通过公开 Session::open 校准同一字段，避免依赖存储实现。 |

D1 通过限于同步嵌入者。PL02-H.2、PL01-R2c、PL02-G、J25 与完整产品仍待后续。

## PL02-H-I1 正式实现

[使用及内部设计](../../design/plugins/03-host.md) · [宿主](../../../src/production/coding/extensions.rs) · [公开回归](../../../tests/plugin_host.rs) · [示例](../../../examples/plugin_host.rs)

2026-12-26 UTC。实现归档与设计卷同级，目录 `PL02-H-I1/`。以 Rust `78d7e0d5d75a1b080f65427cdeeef65bd25af50e` 为独立包基础，79 份复用文件比对原提交一致。主仓并行的 Session 改动另记 projection.txt 和 workspace.txt，不覆盖其源码。D1 示例和原 11 项契约按原字节复跑。32 块材料比对原件及请求正文一致。

| 材料 | SHA-256 |
| --- | --- |
| request.txt · 6035 行、242451 字节 | `93cb2f03bc4bb52b6d2d95f3b8952faad1ebd6a21f6ae3b25f703b1d2da93c4c` |
| files.sha256 | `3885eb3b6e51557b074ff12d0272c152b36dd162154dd241516f44e53b337900` |
| workspace.txt · 主仓模块 | `8da8a510b623113d571c204ee870af9fe826a6165ade9c721843796ab6b3edb9` |
| results.txt · 独立包定向验证 | `29f64d87af7ca908f473a0d18ea95b0400abb3cc0afec1a77b651414777e75c0` |
| isolated-all.txt · 独立全量测试 | `29cebbda49e19e3c6a7e2e0aba8349729c32f6c0bab2a803de66905a338cb88d` |
| self.md · Codex 实现作者 | `c792a3f7282a877678ffc36ece5384496a0677acce3d2c2b45c288cec2d3eb16` |

- 预检与实际工具共用内置操作、签名编译和稳定排序。保留旧手动入口和未知操作过滤。内部时钟测试覆盖截止点前、恰好到期和到期后。确认新旧工具都按声明顺序生成完整签名，129 项预检拒绝后仍能读取。
- 17 项宿主回归均通过。新增空组卸载和同名重装、显式取消保旧、写者与调用 ID 的空白和控制字符及 512/513 字节、同名交接后旧许可、硬链接替换、手动注册兼容。原有 D1 真实睡眠用例未改，极端调度抖动仍有风险。
- 主仓定向格式、检查、Clippy、插件和 Coding 回归及示例通过。独立工程格式、全目标检查和 Clippy、全量测试共 220 次执行（含原契约单独复跑）、相关示例通过。对只读示例跟踪执行、连接和发送，只有启动自身。初次 Clippy 报告过滤写法，已改为分步过滤与映射。受限环境禁止 bwrap 嵌套命名空间，主仓及独立工程各有 4 项旧命令回归失败，保留原日志。获准在宿主复跑两份 Coding 回归各 8 项通过，两个 Coding 示例均实际到达 Verified。
- 实现作者自评通过，等待同卷两名独立评审与集成核实。主仓完整联调、真实模型及多端未在此轮验收。

首次安排 /root/restore_host_a 于 2026-12-26 UTC 在同批 H06-D1 完成后因暂停中断。PL02-H-I1 送审卷 SHA-256 为 `93cb2f03bc4bb52b6d2d95f3b8952faad1ebd6a21f6ae3b25f703b1d2da93c4c`。未得到完整独立回执，不能计为通过，需按原件另起独立评审。

```text
- 身份为 Codex 独立评审 A，`/root/host_i_retry`。UTC 起止为 2026-12-26 08:40:05 至 2026-12-26 08:41:29。
**PL02-H-I1 正式实现通过。** 限 PL02-H.1 嵌入式只读别名，未发现阻断。Codex 新独立 agent /root/restore_host_b，UTC 2026-12-26 08:38:33 开始。首部 PL02-H-I1-晴川-28，尾部 PL02-H-I1-秋水-72。实算 request.txt SHA-256 为 93cb2f03bc4bb52b6d2d95f3b8952faad1ebd6a21f6ae3b25f703b1d2da93c4c。分段读完 1–6035 行，242451 字节，按顺序、路径、正文原字节复算 32/32 块均符，无遗漏或评审中断。仅审此卷，不另运行工程或读取卷外材料。
UTC 2026-12-26 08:39:42 结束。
93cb2f03bc4bb52b6d2d95f3b8952faad1ebd6a21f6ae3b25f703b1d2da93c4c  request.txt
62e830a11d9ec7c6b0677d4ff81628b15a021715349ce8122b7658ebee652639  agent-a.md
6fe2892a1549bc25b02f7af407f0dea06bf68febb3b9a09f99c231664583d451  agent-b.md
c792a3f7282a877678ffc36ece5384496a0677acce3d2c2b45c288cec2d3eb16  self.md
77f44cc21f4bad6abeb56e4d5d62e3ead3eb56cfb8f6381534dc8c56f3a84747  integration-review.md
3885eb3b6e51557b074ff12d0272c152b36dd162154dd241516f44e53b337900  files.sha256
8da8a510b623113d571c204ee870af9fe826a6165ade9c721843796ab6b3edb9  workspace.txt
29f64d87af7ca908f473a0d18ea95b0400abb3cc0afec1a77b651414777e75c0  results.txt
324e5a3bb4b11d3b52dddeb5f67f3f762fcbe769766096dfadf94bc7ba81672f  projection.txt
9d82d5e626451f00f90701a27c39ba86fa6346e6dbc0e6b5c8909623b9c08fd1  recheck.sh
6da409d6417e59ff79478f92ebe0131540ee0b7ad9a30fccbee44d5dfd9185de  recheck.log
```

原卷重审的 A 与 B 均通过，分别核实 32 份完整材料，基于随卷运行结果。采纳两项建议。在主仓 d7264b9da 加本批本地变更重新检查，recheck.sh 和 recheck.log 同时覆盖 runtime、naming 和接管路径，12 份输入首尾一致。定向检查、严格 Clippy、51 项测试和插件宿主示例通过。不能倒推首次未记录的两份文件全程未变。另补记无效交接不能撤销旧权限，外层必须停止准入。未把只读别名作为外部可执行插件或真实客户端接入验收。
