# HAR-PLUG-ARD-001 · 停用缺少绑定的旧版恢复路径

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/decisions/accepted/HAR-PLUG-ARD-001-retire-unbound-legacy-restore.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/decisions/accepted/HAR-PLUG-ARD-001-retire-unbound-legacy-restore.md)（机器辅助翻译）

## 问题与方案

源码核查发现两类不同的旧版问题。尚未设置隔离标记的普通工作区仍使用原物化器和支持隔离标记的 Session 管理组件。只读检查过的三个本地开发目录也属于此类，均由 [ARD-008](../../../../decisions/accepted/ARD-008-workspace-upgrade-compatibility.md) 覆盖。全局本地数据清单还包含测试命名空间，不能用目录数量推算真实用户数或活跃工作区数。

另一类组件包括内部离线恢复协调器、POSIX 和 Windows 恢复物化器，以及 Linux 和 Windows 隔离的旧版运行时激活适配器。它们都未接入生产装配。只有测试会构造或导入其执行 API，Product、CLI、SDK、示例和脚本均未使用。快照发布和验证则*仍是*全新初始化、迁移审查、备份检查和设置隔离标记前登记的生产依赖。

| 方案 | 兼容性和可移除范围 |
| --- | --- |
| 立即移除普通的旧物化器 | 会破坏现有工作区和 Git、Python 源码相关行为，本阶段不采用 |
| 在全面迁移前保留所有旧代码 | 会保留一套尚未绑定且当前没有 Product 使用的执行组件 |
| 只移除未绑定的恢复执行组件 | 可完整移除一项未启用能力，同时保留现有启动与快照契约。采用此方案 |

## 已接受变更

删除 `PackageOfflineRestoreOwner`，其 request/materialization/activation / 结果记录和端口，两个恢复实现者以及沙箱的旧版运行时模块。删除它们的独家测试和两个对应的当前对抗清单行。暂停的 Windows 全路由失去其明确退役的测试文件和清单案例参数；触发器、任务和平台不变。

在 `snapshot_records.py` 中保留快照记录，在 `posix_snapshot_io.py` 和 `windows_snapshot_io.py` 中根植平台辅助函数，并更新其使用方。保留记录保留其现有名称，版本，字段集，指纹算法和规范字节。保留 I/O 操作保留现有的原生调用，标识检查，预算和异常行为。没有转发模块保留已删除的内部执行 APIs。

普通工作区选择，物化，设置兼容性，Plugin 选项，会话记录，划时代的栅栏，前隔离标记注册和现有的备份文件保留他们的负责方和行为。此交付无法转换、重写或删除真正的工作区。任意的工作区的一般自动转换仍然在被接受的实现之外。

## 后果与历史契约

旧 PLC9B 契约的 PLC9B4c3a/b/c 和 PLC9B4c5 执行部分由这个决策退役。其先前的实现和原生结果仍然是 Git 的历史证据；它们不再描述一个运出的 API 还原。这些部分的快照 evidence/publication 义务仍然有效。现有的 `offline_restore` 诊断 enum 值仍为传输兼容性，不发布可执行文件 Product 命令广告。

重新引入孤立的老运行时执行将需要一个实际的 Product 使用例，职责归属和一个单独的被接受的设计。一个通用的旧工作区迁移必须首先覆盖现有的来源，设置，中断的操作，并发和可回收性，然后才能替换 ARD-008 的普通的旧负责方。
