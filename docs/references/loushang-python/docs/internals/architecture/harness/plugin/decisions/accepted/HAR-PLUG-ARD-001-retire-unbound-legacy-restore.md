# HAR-PLUG-ARD-001 · 停用缺少绑定的旧版恢复路径

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/decisions/accepted/HAR-PLUG-ARD-001-retire-unbound-legacy-restore.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/decisions/accepted/HAR-PLUG-ARD-001-retire-unbound-legacy-restore.md)（机器辅助翻译）

## 问题与方案

来源审计发现了两个不同的旧版问题。一般无栅栏的工作区仍然使用物化器和隔离标记感知的 Session 负责方，包括当前三个本地开发的目录检查的只读。其范围为 [ARD-008](../../../../decisions/accepted/ARD-008-workspace-upgrade-compatibility.md)。全球地方数据清册中还载有测试命名空间；其目录计数不是真实用户或活动工作区的计数。

另外，内部的离线还原协调器，POSIX/Windows 恢复实现器和 Linux/Windows 隔离的旧版运行时激活适配器没有生产装配。其执行 APIs 的所有 construction/import 使用方为测试；无为 Product，CLI，SDK，例或脚本路由。快照发布和核查*是新初始化的依赖生产，迁移评审，备份检查和隔离标记注册前。

| 选项 | 兼容性和减少量 |
| --- | --- |
| 立即删除普通的物化器 | 打破现有的工作区和 Git/Python 来源行为；拒绝此切片 |
| 在通用迁移之前保留所有遗留代码 | 保存一个没有当前 Product 使用方的未绑定的执行堆栈 |
| 仅保留未绑定的还原执行堆栈 | 在保留当前启动和快照契约的同时，删除一个完全不活动的能力；已选定 |

## 已接受变更

删除 `PackageOfflineRestoreOwner`，其 request/materialization/activation / 结果记录和端口，两个恢复实现者以及沙箱的旧版运行时模块。删除它们的独家测试和两个对应的当前对抗清单行。暂停的 Windows 全路由失去其明确退休的测试文件和清单案例参数；触发器、任务和平台不变。

在 `snapshot_records.py` 中保留快照记录，在 `posix_snapshot_io.py` 和 `windows_snapshot_io.py` 中根植平台辅助函数，并更新其使用方。保留记录保留其现有名称，版本，字段集，指纹算法和规范字节。保留 I/O 操作保留现有的原生调用，标识检查，预算和异常行为。没有转发模块保留已删除的内部执行 APIs。

普通工作区选择，物化，设置兼容性，Plugin 选项，会话记录，划时代的栅栏，前隔离标记注册和现有的备份文件保留他们的负责方和行为。此交付无法转换、重写或删除真正的工作区。任意的工作区的一般自动转换仍然在被接受的实现之外。

## 后果与历史契约

旧 PLC9B 契约的 PLC9B4c3a/b/c 和 PLC9B4c5 执行部分由这个决策退役。其先前的实现和原生结果仍然是 Git 的历史证据；它们不再描述一个运出的 API 还原。这些部分的快照 evidence/publication 义务仍然有效。现有的 `offline_restore` 诊断 enum 值仍为传输兼容性，不发布可执行文件 Product 命令广告。

重新引入孤立的老运行时执行将需要一个实际的 Product 使用例，职责归属和一个单独的被接受的设计。一个通用的旧工作区迁移必须首先覆盖现有的来源，设置，中断的操作，并发和可回收性，然后才能替换 ARD-008 的普通的旧负责方。
