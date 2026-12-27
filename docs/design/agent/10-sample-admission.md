# Agent · 快照准备好后重新核实调用权

[上游与差距](../../baseline/agent/sample-admission.md) · [S1–S5](../../proposals/agent-sample-admission.md) · [馆藏示例](../../../examples/agent_admission.rs) · [契约测试](../../../tests/agent_admission.rs) · [评审](../../reviews/agent/sample-admission.md)

## 运行两个独立查询

在项目根目录按 [SDK 说明](05-package.md)缓存依赖，执行以下离线命令。

```sh
cargo run --frozen --example agent_admission
cargo run --frozen --example agent_admission -- --lease
cargo test --frozen --test agent_admission
```

馆员要查询开馆时间。示例在第一次驱动前使原资格失效，准备只用本地合成数据。复核拒绝后，确认旧任务为零轮且未保存回复。在新授权下打开另一个独立任务，得到一轮并在内存保存“九点开馆”。默认用一次性开关，`--lease` 改用原对象的弱引用。两个程序路径均在受信终端显示核对结果。正常返回 0，回执不符返回 1，参数错误返回 2。示例不读取真实历史、凭证或网络，不承担持久恢复。

要在单独的 Rust 2024 工程复跑，保留 tests、examples 与 data/lab.json 的相对位置。直接依赖为只导出 agent 与 ai 的 loushang、async-trait 0.1、serde_json 1 和 tokio 1（本次按 1.55.0 复验），启用 macros、rt-multi-thread、sync、time。项目自带的 `sh scripts/check-agent.sh --isolated` 会核对裁剪后的依赖和全部 Agent 消费目标。

## I1　宿主和包装器

实现 [Host](../../../src/agent/mod.rs) 时，prepare 为当前任务绑定一次快照。只有合法取得的历史才能进入准备。运行期间独占同一宿主。支持动态授权的宿主须覆盖 `fn admit_sample(&mut self) -> Result<(), Failure>`，按原任务和固定装配重新查询当前资格。包装器也必须显式转发，如测试中的 Quiet。方法不接收历史、正文或额外授权，不得启动工作、写入、重入或阻塞。只使用有界本地检查。确认失败返回分类错误，禁止披露原始输入。默认成功保留旧式用法，无新增依赖、必填字段或持久化格式。同名扩展发生歧义时以 Host 限定调用。

## I2　将一次准入交给 SDK

三个公开入口共用 [drive](../../../src/agent/drive.rs)。空闲续接、预算耗尽及准备前失败不会调用准入方法。sample_and_commit 发出 Preparing 并等待宿主准备。admit 先查运行取消，扫描历史调用 ID，再查运行信号，创建并检查本次调用的私有子令牌。此后只向宿主请求一次复核。已见取消跳过复核，复核返回的具体错误优先于同期取消。成功后再依次查运行和私有信号。只有全部通过才计轮、发布 Sampling 并调用同一快照的流式或完整入口。

复核、计数和首次轮询 SDK 在同一次驱动轮询内完成。锁定的 Tokio 1.55.0 在协作预算耗尽时可能让 `select!` 先挂起，即使分支有优先级。这里固定取消和模型两个 future，直接用 `poll_fn` 先查运行取消，再轮询同一模型调用。一次轮询内各至多一次。取消只触发私有子信号，之后继续等待模型回收，保留 SDK 的协作调度。升级运行时或修改 SDK 启动时复跑测试名含 `budget_yield` 的五项测试和 `cancellation_alone_wakes_a_stalled_driver`。

准入前拒绝不产生本次 SDK 预检、适配器准备、记录、终局通知、发送、显示、提交或工具交付。快照和子令牌随作用域释放。prepare 可能已绑定记录器，宿主须能处理零次尝试。复核与外部撤权无法完全原子。准入后的预检失败照计一轮，未发送的尝试和已发送的请求也不能单凭计数区分。AI 的同一逻辑调用重试不增加采样轮次。重试和每次实际委托仍需在相应层分别核权。

## I3　错误、预算和收尾

model_exit 保留截断、取消与模型错误的区分。validate 先查两种取消信号，再查整批工具预算和调用身份，开始提交前复查信号。提交成功后按实际停因由 advance 决定结束或进入下一次边界。dispatch 按原顺序逐项计数，等待执行者返回，实际错误优先于同期取消。已有回复、输入及工具结果不会因下一轮复核失败被撤回。

[取消](02-cancellation.md)后仍要驱动至结束。原宿主按[未结命令协议](06-wait.md)完成收尾，保留拟报告和未决归属，收尾失败会覆盖报告中的退出原因。Finished 只结束本次观察。丢弃驱动不保证回收。重开前核实原操作，不能凭采样失败重放效果。

## I4　独立 SDK 的边界

独立 Agent 不持有受管资格、写权或锁。受管服务接入另须遵守 [G1–3](../../proposals/local-binding.md) 和 [T1–3](../../proposals/guarded-turn.md)。受信 Driver 必须覆盖并转发给原任务桥，核实原写主代次、任务、关闭、取消及原绑定。锁故障对服务是 Unavailable，桥无法核权时按 Failure::Policy 拒绝，已确认的存储和未决错误保持各自归属。失效后禁止继续业务、诊断交付和会话追加，仍须完成资源清理。不得把权限下放给插件。旧入口、默认成功和独立示例均不能证明受管装配正确。包装、逐尝试检查、关停及恢复须在真实服务另验，验证之前不得放行受管入口。
