# PLC9A2 · 插件管理的产品路由

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9a2-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc9a2-contract.md)（机器辅助翻译）

## 基本原则

1. Product 策略选择并激活能力；Harness 供应能力贫穷的机制和有类型的扩展接口。
2. 分类在每一个旧版副作用之前。只有独立证明的 `non_plugin` 结果才能到达旧版软件包实现。
3. `plugin_bound` 和 `indeterminate` 从不掉下来。被拒绝的 Plugin 操作是处理的，无路径的结果。
4. 恢复在暴露之前，准确的时代准入在每路由之前再次检查。被获准的请求标识存储在 V2 生命周期请求的独立 `runtimeAdmissionRequestId` 字段，因此在不改变真解析环境指纹的情况下输入相同的原子 accept/request 指纹。在后继时代下不能恢复活动操作，不需要第二个写入方。原 V1 请求型，传输型，指纹型和日志型解码器保存完好；Product 路由器要求 V2，并拒绝其入侵绑定和准入回执之间的任何不匹配。
5. 所有运输都带有相同的版本意图。它们唯一的差异是来源信息(`operations`，`session`，`cli`，`rpc` 或 `startup`)和关联标识。
6. 一个理想的状态提交是通过 `PluginManagementService` 的窄命令端口制成。保留收尾和事务-pin 释放仍为单独的持久化负责方。
7. `remove` 和 `uninstall` 可以表示生命周期的意向，但 PLC9A2 不给予文件系统删除能力。理想的缺席不是实际删除。

## PLC9A2.0：契约、清单与保护措施

`src/loushang/harness/resources/packages/product_contract.py` 拥有 `PackageProductLifecycleIntentV1`，`PackageProductLifecycleOutcomeV1`，`PackageProductLifecycleRecordV1` 作为传输型中性边界。记录只暴露为规范来源标识和持久化生命周期证据；它的兼容性 `path` 总是空的。原始定位器，凭据，原生路径，存储对象和实时的句柄没有投影。

`PackageProductLifecycleMode` 冻结推出状态(`legacy`，`dark`，`enforced`)。`PackageProductLifecycleInventoryPort` 拥有更新目标并检查投影。每个目标参照器是其原始来源中的 SHA-256 标识；`PackageProductUpdateCheckRequestV1` 通过真实的存货调用. 保存操作关联，入口来源信息和规范作用域。检查名称来源于该参考文献和失败细节崩溃到一个稳定的通用代码。`PackageProductLifecycleExecutionBinding` 将生命周期负责方和事务负责方绑在装配上，每个调用。

传输和 Session 层导入只为契约。Product 激活模块可能依赖于被接受的 PLC9B 路由器和纪元准入负责方。它可能不是导入遗留的物化器，设置，配置，CLI/RPC 传输或具体 filesystem/process 负责方。公共 `loushang.plugin` 作者命名空间不使用导出 A2 应用程序或负责方类型。

准确迁移的调用关系图是：

```text
operations ─┐
Session ────┤
CLI ────────┼─> execute_package_lifecycle
RPC ────────┤      -> PackageOperationsRuntime
startup ────┘      -> PackageProductLifecycleActivation
                           -> PLC9B router -> injected transaction
```

没有新 UI 或管理 - SDK 协议的推断。后期的传输必须将现有的 A1 command/query 端口绑定用于管理操作，交付物操作的 A2 软件包意图端口，然后在启用前通过相同的符合性固定。

## PLC9A2.1：默认不启用的产品装配与恢复

`compose_package_product_lifecycle` 是唯一的装配辅助函数型机车。它将一个 `PackageLifecycleOwner`，一个注入 PLC9B 事务端口，一个由 Product 负责的入侵工厂，一个划时代准入 owner/request 以及一个有序的恢复端口的 Tiple。架构是惰性的。`activate()` 持有 Product 共享的时代保护机制横跨预检运行时准入，所有普通回收，第二次准入检查，并承认回收。两个准入回执在发布内部活跃的回执前必须达成一致；失败或过期准入或恢复离开路由不运行普通恢复在未获准的时代。

`PluginManagementPackageDesiredStateAdapter` 将后发布 PLC9B 所期望的移交转换为独管命令负责方。V1 涵盖被接受的安装移交，并安装被接受的修订版本的准确禁用；它不会重新解释来源可用性或者执行 remove/GC。适配器需要精确的负责方修订版本投影，并报告 CAS 与观测到的修订版本冲突，而不是猜测。

`PackageProductRetentionSettlementOwner` 持久拥有依赖 -pin acquisition/abort/settlement。在收尾上，它先是状态转换上准确的事务号针到 `released`，然后记录上依赖号针作为 `settled`。回放修复这两个附件之间的坠机窗口，而不创建第二个物理披针或释放一个无关的披针。腐败，外国或过期连锁失败时拒绝操作。`PackageRetentionHandoffRecovery` 在激活前恢复每个非定值移交；可重试和过期结果防止激活。

这些负责方保持暗色，直到一个 Product 创建所有策略特有输入，并将相同的激实时的生命周期注入初始化和 Session 构造中。Harness 不发明来源凭据，Product 策略，作用域，存储根目录或时代租约。

## PLC9A2.2：分层激活

`PackageOperationsRuntime` 是副作用的窒息点之一。对于每个来源操作，它都会在解决一个本地的路径之前提交有类型的 Product 的意向，称为遗留项化器，改变软件包来源设置或者引用可变 remove/forget 行为。当一个 Product 生命周期活动时，bulk 更新成为 per- 记录路由。其 Product -- -- 拥有的库存供应不透明、作用域 -- -- 目标；IDs 稳定的子项操作允许重启以跳过承诺的子项，只恢复中断的子项。更新可用性检查使用单独的无路径 Product 库存投影，在 Product 路由活动时不能调用遗留项化器。

`PackageProductUpdateManifestJournal` 持久地冻结了每架生命周期负责方绑定，批次操作标识，规范作用域，并在首架子项运行前排序了目标-ref。它返回一个有类型的，无路径 `PackageProductUpdateManifestReceiptV1`；操作负责方重算，并准确比较路由子项前的回执。它始终没有定位器或凭据。重新启动时，恢复只可能精确的与负责方绑定的清单；负责方变更或添加、删除、别名或重排失败时拒绝操作目标。拒绝现有的允许性、关联性、外国所有或非常规存储。清单使用常见的目录 - synced，锁定，部分尾部修复的 JSONL 契约在私家负责方目录内部。

`SessionPackageController.execute_package_lifecycle` 保留了传输的动作，来源信息，操作标识和作用域，并精确发送一次。公共可选 Session 外观接口只转发有类型的调用。CLI 每来源产生一个操作标识；RPC 定型绑定一个供应的命令 id，否则产生一个操作标识。两人都更喜欢有类型的执行器，而不是任何旧版兼容性方法。启动在同步物化之前使用确定性 per-session/source 标识和路由缺失的来源。

RPC 运行时 Product 执行器只有在当前 Session 证明相同的绑定时才能使用。Product 收集异常崩溃到稳定错误码；单列和散列 Plugin 生命周期行重建为精确的 `PackageProductLifecycleRecordV1` 投影，带有衍生名称，不透明来源，空路径，预期 action/correlation，并有固定的失败代码。名称从不透明来源标识，失败代码重算出，来自一个明确的由 Product 负责的允许列表，Product 失败细节从未跨越 RPC。明确的非 Plugin 回退行缩小为单独的不透明，无路径兼容性投影。更新检查行同样按照精确的模式重建，任何失败的批量子项使得 RPC 收藏失败而不返回部分记录。

推出模式是明确的：`legacy` 拒绝 Product 绑定，`dark` 允许一个缺失的绑定，但只要激活就使用，`enforced` 则需要启用生命周期。Product 存货必须携带准确的生命周期 `binding_id`。旧版兼容性只在 legacy/dark 回退中或分类返回明确 `non_plugin` 时才存在。由于一个激实时的 Product Session 会暴露有类型的单来源和集合执行器，所以 CLI/RPC 动态兼容性即使还有一个较老的运行时方法也无法绕过它的分类器。RPC 仅在当前 Session 证明相同负责方绑定时才接受运行时侧有类型的执行器；负责方不匹配和隐藏的有类型的辅助函数失败时拒绝操作。

运输验证但保留兼容性 `global`，直到任何明确 `non_plugin` 回退完成。Product 意图将其加成 `user`；唯一的旧版设置：`user` 回到 `global` 并拒绝每个未知的作用域而不是默写 Session 状态。Product 存货仅通过 `execute_guarded_query` 读取运行，它持有与路由的变更体相同的划时代保护机制，并在准入，查询或负责方绑定失败上失效。

## PLC9A2.3: Product Runtime 激活

`PackageProductRuntimeBindingV1` 是 Product 策略交付的单倍总和。它不可分离地搭载生命周期操作端口，其同负责方库存的端口，Product 标识以及非遗留的推出模式。`PackageProductRuntimeFactoryPort` 只接收到 Product id，Session id 和规范绝对 cwd，用于选择 Product 的持久化权限。它每建造尝试个总和；Harness 验证准确的绑定和 Product 标识，引用 recovery/admission 到 `activate()`，并验证生命周期在标准 Session 激活关系图解决软件包来源之前是活动的。

`AgentProductConstructionBinding` 拥有这个订单。其最后 Session 工厂接收的生命周期、库存和模式被激活；它不能重选或拆分负责方。Coding 在规范 `create_agent_session*` 入口上暴露了工厂，并将它绑在 `CODING_PRODUCT_ID` 上。与更古老的分裂型内部绑定一起供应一个工厂则被拒绝。关闭工厂是回滚开关，并保持 `legacy`；没有环境单例，自动文件系统策略，也没有推断的存储。

工厂仍然是 Product 负责，因为只有 Product 能够提供公认的 PLC9B 事务，入侵策略，划时代 lease/admission 请求，事务保护机制与它的离线切换协调决定权对齐。A2.3 使完整的装配能够到达并在生产初始化时被激活；它不合成 Harness 内部的安全输入。
