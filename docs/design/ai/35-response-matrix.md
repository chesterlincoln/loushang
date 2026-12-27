# AI35 · 断流后只交付本次确认的提案

[现状](../../baseline/ai/response-matrix.md) · [R1–R5a](../../proposals/response-matrix.md) · [契约测试](../../../scripts/response-matrix/tests/matrix.rs) · [示例](../../../scripts/response-matrix/examples/read.rs) · [评审记录](../../reviews/ai/response-matrix.md)

## 先启动本机驱动

在 Linux x86_64 安装 [SDK 构建依赖](26-package.md)、Python 3.11 以上版本和支持 req -addext 的 OpenSSL。使用已缓存锁定依赖的可信工程，在仓库根运行下列命令。只需要本机 IPv4 回环和可写的临时目录，无需账号、项目文件或外网。

```sh
sh scripts/check-ai.sh --responses
```

驱动在临时目录只导出 AI，在独立的 receive-lab 工程离线解析依赖。主锁之外仅允许新增该下游包。冻结构建后分别在定长 one 和分块 two 两条路径启动 HTTPS 服务，再启动契约测试和流式示例。每条路径应看到 30 次契约、18 次示例请求核对通过，进程退出 0。只运行测试或示例二进制会缺少服务、临时端口和信任配置。

已有独立 AI SDK 源码包时，也可把 [下游工程](../../../scripts/response-matrix/Cargo.toml) 所在的 response-matrix 目录放到该包根下，命名为 client。父目录需有 loushang 的 Cargo.toml、锁文件、源码和目录数据，路径依赖为 `..`。使用新的可写副本，在 client 中执行以下命令。这种方式由接收方自行核对 SDK 来源和裁剪后的锁文件。

```sh
cp ../Cargo.lock .
cargo metadata --offline --filter-platform x86_64-unknown-linux-gnu --format-version 1 >/dev/null
python3 -IBu run.py
```

## 读懂结果

[下游装配](../../../scripts/response-matrix/src/lib.rs)用同一组 read 声明逐一选择 Chat、Responses 和 Messages。普通调用等待 complete。流式调用用 next 接收预览，按本次流中的索引关联工具身份和参数，再用 finish 取得结果。示例直接用 finish 排空并确认。即使已收到两份完整参数，预览也没有审批效力。

| 场景 | 本次结果 | 调用方操作 |
| --- | --- | --- |
| text | Complete | 核验正文，未提出工具 |
| wrong 或 eof | Protocol | 丢弃整批，核对参数或协议。错误类别不能区分错型与缺终帧 |
| length | Length | 调用列表为空，丢弃候选并调整预算 |
| broken | OutcomeUnknown | HTTP 实体传输未完成，核实原请求，勿自动重发 |
| tool | ToolUse | 将本次未经修改的 Reply.calls 整批交给宿主重新核权 |

工具 ID 只在本次配对。同为 a、b，断流前是 说明.md、Cargo.toml，下一次独立请求中普通回复应为 完整.md、Cargo.lock，流式回复应为 流式.md、GUIDE.md。测试分别核对预览原文、最终参数和准备送审的参数。示例只建议下一步，不读取文件，不发起审批或执行工具。后续 tool 是预先安排的新样本，不能视为对 broken 重发。

每次调用只允许一组起止记录，通知不能代替结果。流式调用另核对累计用量、耗尽后的未确认状态和最终快照。两种断流的响应体前缀相同，Chat 和 Messages 已发布的计数仍可见。Responses 未收到带用量的终帧，用量未知，不能按零结算。

## 运行边界

[驱动](../../../scripts/response-matrix/run.py)与[固定样本](../../../scripts/response-matrix/wire.py)仅面向受控串行回环。沿用 [AI30](30-wire-matrix.md) 的发送归属检查思路和 [AI32](32-loopback.md) 的限时与清理原则。私有明文接收器不能提供下游所需的 HTTPS 路径。每个子进程单独使用临时证书，只连接 127.0.0.1。服务逐次核对路径、占位认证、工具和流开关。允许 SDK 尝试两次，但任何多发都要判错。

证书生成限十秒，套接字操作限四秒，每次服务循环限四十五秒，不含编译。校验失败时查最后一条场景、进程错误和本机 TLS 配置，排除原因后重新启动驱动。正常退出或断言失败会回收子进程、套接字和临时证书。强制杀死后请核查专用临时目录。此处未覆盖真实账号、在线兼容、主动取消、撤权、并发恢复、计费和工具执行。
