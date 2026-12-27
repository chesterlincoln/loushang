# AI35 · 预览工具提案，确认整批后再送审

[R06 现状](../../baseline/ai/r06.md) · [R06 设计](../../proposals/r06.md) · [D11 评审](../../reviews/system/launch.md#d11--r06-三协议工具批次设计) · [契约测试](../../../scripts/response-matrix/tests/matrix.rs) · [示例](../../../scripts/response-matrix/examples/read.rs)

## 在本机运行

Linux x86_64 需要 [SDK 构建依赖](26-package.md)、Python 3.11 以上版本和支持 `req -addext` 的 OpenSSL。使用已缓存锁定依赖的可信工程，在仓库根执行下列命令。只需要本机 IPv4 回环和可写的临时目录，无需账号、待查文件或外网。

```sh
sh scripts/check-ai.sh --responses
```

驱动只导出 AI，在独立的 receive-lab 工程离线解析依赖。主锁之外仅允许新增该下游包。冻结构建后先用定长 one 核对[尝试与实际收件](15-retry.md)，预期七次调用、六次收件。再在同种传输下核对三协议的估价与跟踪，六次收件。随后分别用定长 one 和 HTTP 分块 two 启动 HTTPS 服务，每种传输都应显示 **契约 30 次、交错与回填 26 次、示例 25 次**回环请求核对通过，进程退出 0。直接运行测试或示例二进制会缺少服务、临时端口和信任配置。

已有独立 AI SDK 源码包时，可指定一份新的可写副本，令 `SDK` 指向其绝对路径。包根需有 loushang 的 Cargo.toml、锁文件、源码和目录数据，[下游工程](../../../scripts/response-matrix/Cargo.toml)的路径依赖为 `..`。从可信仓库根执行以下命令。这种方式由接收方自行核对 SDK 来源和裁剪后的锁文件。

```sh
set -eu
: "${SDK:?请指定临时 SDK 绝对路径}"
client="$SDK/client"
source_dir=scripts/response-matrix
mkdir -p "$client/src" "$client/tests" "$client/examples"
cp "$source_dir/Cargo.toml" "$source_dir/run.py" "$source_dir/wire.py" "$client/"
cp "$source_dir/src/lib.rs" "$client/src/"
cp "$source_dir/tests/matrix.rs" "$source_dir/tests/attempts.rs" "$client/tests/"
cp "$source_dir/examples/read.rs" "$client/examples/"
cd "$client"
cp ../Cargo.lock .
cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --format-version 1 >/dev/null
python3 -IBu run.py
```

## 识别可送审的结果

[下游装配](../../../scripts/response-matrix/src/lib.rs)用同一组 read 声明选择 Chat、Responses 和 Messages。普通调用等待 `complete`。流式示例先用 `next` 统计 `ToolStarted`，再用 `finish` 确认本次结果。无需预览时可直接用 `finish` 排空。只有成功且 `Stop::ToolUse` 才把原样的 `Reply.calls` 整批交给宿主核权。示例仅打印数量和处置建议，不披露参数或推理，不读取文件、不发起审批或执行工具。

| 场景 | 本次结果 | 调用方操作 |
| --- | --- | --- |
| text | Complete | 核验正文，未提出工具 |
| wrong、half | Protocol | 参数错型或只有一项完整，整批丢弃 |
| misplaced、hold | Protocol | Responses 标注错位，停止展示后续内容，整批丢弃 |
| length | Length | 调用列表为空，丢弃候选并调整预算 |
| eof、cut | Protocol | HTTP 实体完整但缺协议终帧，不能确认 |
| broken、damaged | OutcomeUnknown | HTTP 实体传输损坏，核实原请求，勿自动重发 |
| cancel | Cancelled | 本次未确认，不送审 |
| tool、batch | ToolUse | 按最终顺序整批送审，尚未授权执行 |

表中原因由固定样本给出。单凭 `Protocol` 无法反推出具体故障。hold、cut、damaged、cancel 只在契约测试运行。示例每一组都是独立请求。例如断流前已看见 a、b 对应说明.md、Cargo.toml。下一组 tool 使用相同 ID，普通回复应给出完整.md、Cargo.lock，流式回复应给出流式.md、GUIDE.md。不能沿用断流前的候选。

## 交错预览与回填

- **按索引关联预览。** 单次流内用 `ToolStarted.index` 关联 `ToolFragment`。batch 先出现索引 7 的 a，再出现索引 3 的 z。11 个事件中正文“核对！”与推理“比较”分别累积。最终按索引升序得到 z 对甲.md、a 对乙.md，完整回复与流式确认结果相同。样本未请求推理档位，仅验证合成推理片段的接收。
- **在首个冲突处停止。** [Responses](21-responses.md) 中位置 0、1 已分别登记 x、y。位置 0 的标注若写成 y，只允许看到此前的四个事件。misplaced 继续发送后续事件，hold 暂扣尾帧并保持连接，二者均须及时报错。已读预览无法撤回。
- **按调用 ID 回填。** 有了真实执行结果，沿用原回复构造 `Message::Assistant`，紧接着追加每条 `Message::Tool`。同一历史内 ID 必须唯一。测试在原端点核对反序到达的 a 对 result-a、z 对 result-z，均为合成数据。默认 `Pairing::Strict` 遇缺项、重复、陌生 ID 或中途插话即报 `InvalidInput`，零记录、零请求。
- **显式修复历史。** [配对规则](12-tools.md)允许调用方选择 `Pairing::DropUnpaired`。测试删除无结果的 z 与陌生结果，只保留 a 及其结果，接收端核对内容，回复的 `repairs` 为 2。删除不能证明工具已执行，勿用来掩盖失败。

## 运行边界

[驱动](../../../scripts/response-matrix/run.py)与[固定样本](../../../scripts/response-matrix/wire.py)只服务于串行回环。沿用 [AI30](30-wire-matrix.md) 的发送归属检查与 [AI32](32-loopback.md) 的限时和清理原则。每个子进程单独使用临时证书，只连接 127.0.0.1。服务核对路径、占位认证、工具和流开关。分块样本在首个汉字的首字节后切开，不保证网络读取边界与分块一一对应。

每次受监测的流在耗尽后仍待确认。即使允许两次尝试，断流样本也只有一次请求、同一调用号的一组起止记录。核对累计用量时，原断流样本中 Chat 和 Messages 已发布的计数仍可见，Responses 未收到带用量的终帧，用量未知，不能按零结算。丢弃流及取消遵循 [AI14](14-deadlines.md)。cancel 收到前三个事件后主动取消。该场景与 hold 均要求服务端在两秒内观测到断开，客户端三秒内结束，早于四秒空闲期限。这些是本机判据。

证书生成限十秒，普通套接字操作限四秒，每次服务循环限四十五秒，不含编译。失败时查最后一条场景、进程错误和本机 TLS 配置，排除原因后重启驱动。正常退出或断言失败会回收子进程、套接字和临时证书。强制杀死后请核查专用临时目录。此处未覆盖真实账号及其撤权、在线兼容、跨进程撤权、并发恢复、实际账单和工具执行。

早期断流用例见[原现状](../../baseline/ai/response-matrix.md)、[R1–R5a](../../proposals/response-matrix.md)和[原评审](../../reviews/ai/response-matrix.md)。
