# SYS.1 · 独立消费与依赖方向

[依据](../baseline/system/continuation.md)。要在无桌面环境时验证 SDK，也要检查通用宿主是否偷偷引用 Coding。只 grep 导入路径会漏掉别名和宏。依次追加模块能发现下层依赖上层，却掩盖相邻产品的相互依赖。因此在临时工程按每位调用者允许的依赖集合分别编译并执行原版示例。临时库不修改模块实现，使用独立于工作区的目标目录，可复用当次构建的第三方库。不得把测试专用代码编入正式调用方。

| 调用者 | 允许的模块 | 必须实际观察 |
| --- | --- | --- |
| stream | ai | 完整流与结构化识别 |
| agent | ai、agent | 工具返回开门时间，两轮一次调用 |
| governance | ai、agent、harness | 只读者拒绝，便签未清空 |
| workspace | hosting | cmp 先失败、修改后通过 |
| coding | ai、agent、harness、hosting、production | 有基线、变更、复核记录并进入 Verified |
| 宿主独立调用方 | ai、agent、harness、apphost | 无 Coding、无工作区执行器仍能从公开入口预览和交接，原持有者失去控制 |
| apphost | 以上全部后端模块 | Coding 被装配，拒绝后正常结束 |

各例须限时，结果不符、目标缺失和误引不可见模块都应失败。先用旧内存修复旅程验证拒绝和未知结果，另测错配的成功输出。独立工程只验证公开依赖方向，不证明每包最小依赖、进程与沙箱隔离、模拟模型的真实性或各端恢复。这些分别交给后续 P02–P09。新包或示例行为变化必须复核矩阵。

每个调用者只认可对应的最终结果，不能因为曾经出现过成功字样就通过。治理须最终报告拒绝并保留原文，修复只有一条最终 Work，应用示例还应断言已回到 Idle 并读回未变的文件。所有输出另加失败末行再验，均应被判错。原型 example.rs 对应 examples/reading_room.rs。运行环境需 Linux x86_64、bubblewrap、非特权用户命名空间、GNU timeout、cmp 和预取的 Cargo 依赖。

从仓库根目录运行 `sh scripts/check-layers.sh`。观察者不能写会话，独立宿主示例中的 Session 写入只用于受信调用方预置历史。流输出必须依次是问候、唯一 Complete 和独立的语言判定。
