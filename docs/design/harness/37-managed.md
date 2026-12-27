# 把会话工具选择接入治理

[上游依据](../../baseline/harness/r31-binding.md) · [B1–B5 契约](../../proposals/r31-binding.md) · [D13 评审范围](../../reviews/system/launch.md) · [选择操作](36-tool-selection.md) · [完整示例](../../../scripts/tool-consumer/examples/managed.rs)

`loushang::harness::managed` 供本地受信宿主使用。用户关闭收件箱的归档工具后，下一轮模型看不到它。恢复默认后，模型可以重新提出归档请求，执行仍需本次审批。用户拒绝时，下一次采样收到与原调用配对的失败消息。

适用于单进程、单写者和固定执行者。产品须提供完整、有序的签名表和适用于所有允许子集的系统提示。宿主负责确认真实存储、原主体、控制代、可信来源、模型路由、历史披露及记录要求。不要把可写对象、恢复凭据、原始 Turn 或完整视图交给插件、模型或客户端。

## 运行与独立消费

在 Linux x86_64 的仓库根执行以下命令。需 Rust 2024、Python 3.11 以上、系统 TLS 开发库、锁文件对应的本地 Cargo 缓存，以及支持私有目录、文件锁和 /dev/full 的环境。模型在本地模拟，无需凭证。

```sh
sh scripts/check-harness.sh
```

[检查脚本](../../../scripts/check-harness.sh)先生成仅含 AI、Agent、Foundation、Harness 的独立 SDK，再运行 [G02 原消费者](35-tool-consumer.md)和受管消费者。两种示例均核对标准输出和写满失败，额外验证误引 AppHost、Production 的诊断。受管示例正常输出如下。

```text
关闭归档后，候选工具有 0 项
恢复后仍需批准。模型已收到拒绝，实际归档 0 项。
```

单独使用时将 [tool-consumer](../../../scripts/tool-consumer/Cargo.toml) 作为 SDK 下的独立工程，清单中的 `..` 指向同版 SDK。下游直接依赖 loushang、async-trait、serde_json、tempfile 和 Tokio 的 rt、macros。示例使用 [Inbox](../../../scripts/tool-consumer/src/lib.rs) 和 [离线适配器](../../../scripts/tool-consumer/offline.rs)。在该工程运行 `cargo run --offline --example managed`。运行 `cargo test --offline --test managed` 前，还须如检查脚本将 SDK 的 `data/route.json` 复制到 `tests/managed/route.json`，用于构造同 ID 不同能力的模型。

## 最短调用路径

1. 宿主实现 Control，在 `permits(binding, access)` 按具体操作授权，默认拒绝。Interaction 负责显示与审批。动态失权时 `verify` 必须锁定原控制权失效，各回调在实际交付前还须复核。示例只在固定本地身份下使用默认验证。
2. `Managed::bind(writer, product, host, model, defaults)` 消费空闲磁盘写者，独占借用 Product 和 Control。成功时将返回的 ExecutionRecovery 交原执行方单独保管。失败释放写者，先核实原存储。新绑定初始无发布，不能启动。
3. 以 `status()?.selection` 取得预期快照，用 `publish(&view, &rows)` 完整发布登记、来源和策略结果。未获许可的行保留为禁止。通过 `edit(&view, change)` 修改意图，后续操作传入返回的新视图。有权改一个名字不表示有权仅选或全部复位。
4. 在允许同步读写的工作线程调用 `start(&view, op, prompt, turn, recording).await`。记录策略从最后一个参数传入。禁止同时或单独使用 Turn 内置 recorder。Run 权限区分是否记录。每次新任务使用新操作号，保留原号查询失答。遇到 Replayed 只取得原 Begin 位置，Finished 还须检查报告和日志。正常结束可能包含用户拒绝。
5. 立即修改选择前，先取消原 Turn，等待执行和清理交还，再复核控制权和当前快照。不得直接丢弃 Future。释放 Managed 会关闭写者并交还产品。旧视图不能用于重新绑定。共享目录使用现有受控恢复流程，示例只在自建私有目录中直接重开。

## 发布与失败处理

**首次 Publish 获准就有权停用旧表。** 因此仅能授权给可以暂停整份装配的主体。若等到获得 Read 才停用，读取权限撤回后可能继续向模型披露旧策略下的工具。停用后先查 Read，再查快照和产品表。提交前重新验证写者、Publish 和 Read。

| 观察 | 后果和恢复 |
| --- | --- |
| 发布返回 Policy | 首次 Publish 被拒时旧表不变，首次获准后再被拒则停用。错误本身无法区分两者。恢复 Read 后查 status，核对 published 与 selection，禁止用启动试探权限 |
| Choice、Mismatch 或 Suspended | 按错误检查快照、输入、产品、模型及记录配置。授权换表失败保留原选择和修订，旧候选不能启动。重新确认整表并成功发布才解除停用，编辑意图不能恢复 |
| 会话写权或整体控制失效 | 停止当前绑定。路径或外部标志复原也不能复活失权写者。核对原存储和执行事实，再重新绑定 |
| 拒绝、取消或失联 | 拒绝写 Decide(false)，无执行 Result。审批前取消可无决定。批准落盘后失联须核实原执行，不得重发。Result 已存时以原结果为准，通知失败不能抹去结果 |

写者存活时 `ExecutionRecovery::take` 返回 Busy。释放后原执行方至多领取一次报告责任。槽为空不能证明未启动。确认未启动或已终止并清理后，才可在原历史上 reconcile。丢失恢复凭据会阻断交付或导致责任无法结清。遇到不确定状态要保留原始证据和执行资源，禁止用备注或新的工具选择覆盖。

## 实现边界与替换

[Managed](../../../src/harness/managed.rs) 把唯一 Session、[Selection](../../../src/harness/tools.rs) 和受信借用收在一起。控制检查复用 Interaction，各次 Run 验证失败后锁定当前绑定。没有对外提交助手消息、取回活写者或手工执行旧调用的入口。任务只经 [Run](../../../src/harness/governance.rs) 与 [Agent 驱动](../../../src/harness/runtime.rs)交付。已有裸 Run 保留独立用途，受管宿主不能失败后切回裸入口。

[产品投影](../../../src/harness/managed/product.rs) 冻结完整表、提示与产品修订，按请求顺序挑选已获准签名。每次绑定由 Harness 分配实例身份，叠加选择修订和产品修订。即使同名恢复或同表重发，实际调用键也随代次变化。授权与实际启动前仍须由原产品核定参数、版本、取消和权限。批准后检测到签名漂移且尚未交付时，记录失败 Result 并停用。保持同一签名和修订却偷偷更换执行者超出静态信任条件。

[消费测试](../../../scripts/tool-consumer/tests/managed/main.rs)核对原提案、决定、结果和模型回执。[权限](../../../scripts/tool-consumer/tests/managed/policy.rs)、[恢复](../../../scripts/tool-consumer/tests/managed/recovery.rs)、[模型及装配](../../../scripts/tool-consumer/tests/managed/model.rs)分别检查授权时序、恢复责任、同 ID 换路由、记录冲突、三项登记的投影顺序和同修订换签名。改变产品时须替换完整装配、宿主授权及相应业务检查，保持受管入口不变。

此处保留本地 15 秒审批窗口，长提案交 R32。在线强制撤权、跨重启执行证明、持久意图、动态插件代次、实际产品及四端仍按 B-01 至 B-04 单独验收。重开只恢复原会话已有事实，不能恢复原选择或许可。无法核定恢复意图时保持停用。
