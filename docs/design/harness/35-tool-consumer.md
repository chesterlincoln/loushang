# G02 · 在独立宿主里确认一次工具调用

[基线](../../baseline/harness/g02-tools.md) · [设计与取舍](../../proposals/g02-tools.md) · [D5 评审](../../reviews/system/launch.md) · [治理契约](02-governance.md) · [写权核验](23-authority-start.md)

收到操作请求后，收件箱只记录获准的调用。宿主可以把操作从 archive 换成 bookmark，同一份调用程序继续有效。重开时能区分谁提出了什么、是否获准、实际记录了哪次调用。这里用本机合成数据演示审批与重开，记录动作只修改进程内的收件箱。会话日志保存执行方报告的结果，不能代替外部副作用的证明。

## 运行与替换

在可信的 Linux x86_64 仓库根目录，用 Rust 2024 工具链、rustfmt、Clippy、Python 3.11 以上、系统 TLS 开发库及 Cargo.lock 对应的本地缓存运行。TMPDIR 应是工作区外无父级 Cargo 工程、无自定义构建配置的可信绝对目录。

```sh
sh scripts/check-harness.sh
```

[入口](../../../scripts/check-harness.sh)沿用[独立构建](../../../scripts/check-sdk.sh)。每次生成临时 SDK 与下游，退出时清理。SDK 只装入 AI、Agent、Foundation、Harness，裁剪直接依赖并核对锁，不启用 desktop。Tokio 显式选择 macros、rt、sync、time，rustix 选择 fs、process。实际传递特性可能更多。脚本还核对误引 AppHost 或 Production 时的两个编译诊断，示例写满时须以退出码 1 报告 OS 错误 28。

[独立工程清单](../../../scripts/tool-consumer/Cargo.toml)中的 `..` 指生成的 SDK，因而从脚本启动。自行使用时，把该目录复制到独立工程，依赖路径指向自己的同版 SDK。只需额外声明 async-trait、serde_json、tempfile 和 Tokio 的 rt、macros。切换配置仅需更换 [Inbox](../../../scripts/tool-consumer/src/lib.rs) 的单项工具名称。若改变参数或业务效果，应同步修改产品的签名、检查、执行及调用输入。

## 一个请求的生命周期

1. [示例](../../../scripts/tool-consumer/examples/tools.rs)为每个配置分别演示拒绝和批准。受信宿主建立全新私有目录并独占会话。begin 从 Product 的当前工具表取唯一无参工具，构造已知调用，用 call_key 绑定请求、修订和签名，按顺序提交 Begin、Assistant。真实模型用 Run::start 复用 Agent 循环，模型输入仍须校验。
2. handle 将请求交给 Run::handle。Product::inspect 只生成带版本的提案。Reply 模拟本地一次应答，实际托管桥须实现 Interaction::verify。Session 提交决定，只有新鲜批准能交给执行端。perform 在记录调用 ID 前再查取消、产品版本、名称与参数。工具可见性、历史记录和客户端展示均不授权。
3. 宿主将本次唯一调用的完整 Outcome 写入本轮 Finish 的 reason 和 success，释放写者，再做重开验证。这里的 Finish 是演示宿主选择的轮次摘要。多调用场景不能靠最后一条摘要推断每项结果。调用失败后遇到 Unresolved 须停止并交原执行方核实，不能自动重发。

[契约测试](../../../scripts/tool-consumer/tests/tools.rs)逐条对照原调用键、提案版本、摘要、决定指向和轮次结束内容。两种正常路径都检查重复提交被拒、重开为空闲、旧执行凭据不可重领和临时目录释放。

| 用户决定 | 立即结果与实际效果 | 重开后的完整日志 |
| --- | --- | --- |
| 拒绝 | “用户拒绝了本次操作”，failed 为真，零次记录 | Begin、Assistant、Propose、Decide(false)、Finish(false)。拒绝决定消费队首，零条执行 Result |
| 批准且执行成功 | “已记录”，failed 为假，只记录原 ID 一次 | Begin、Assistant、Propose、Decide(true)、唯一一条与原键、完整正文、失败标志一致的 Result、Finish(true) |

## 失效边界

撤下工具或恢复同名工具时显式推进修订，审批前的旧调用失败并关闭本轮。取消也不能产生记录。另向执行端注入错误名称、额外参数、过时版本和取消，核对四种情况均拒绝。未配置工具时示例拒绝建立请求。

**同名同修订恢复仍有缺口。** 在独立副本中去掉测试里的 `inbox.revision = 2;` 可复现旧调用仍能在新批准后执行。因而只对照当前工具表不够。R31 负责会话选择、策略上界、开关与复位、跨会话隔离和原子失效。这里沿用既有产品修订，不引入第二份选择或授权状态。仅核对同版 Rust SDK 和本地日志，不涉及插件装卸、持久选择、真实网络、跨端接管或历史协议兼容。
