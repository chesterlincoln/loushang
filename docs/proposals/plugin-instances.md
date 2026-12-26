# PL03 · 受信宿主如何换代一组有状态的工具

[依据与待联调项](../baseline/plugins/instances.md) · [PL02](../design/plugins/02-assembly.md) · [评审](../reviews/plugins/instances.md)

以资料阅读室为例。用户选定本地检索声明和它依赖的内置词表。宿主核准两份原件，构造词表后用它生成本地索引。原文件随后消失也不改变活动实例。更新失败时可以继续查询旧索引。管理员撤权时必须先封住新调用，直到旧索引和词表都已释放。

## 谁能做什么

新增 `loushang::harness::plugins::instances`。受信嵌入者独占单个会话、目标与写者的 `Runtime<I>`，I 由产品编入。它持有实际资源，借用现行 PL01 候选、PL02 计划、逐包许可和 Handle 协议。继续接受原 v1 具名字段及宿主公布的操作。宿主为每种操作固定语义、输入输出、实现版本和资源上限。只处理可有界同步完成的本地查询。声明、描述文字、模型和客户端没有工厂选择权、宿主引用或授权回调。不能按清单路径加载代码、调用命令或凭工具名重绑旧请求。

1. 以 `Runtime::<I>::new(&["lookup", "lexicon"])` 明确可供声明请求的操作。无初始实例。`composition()` 借阅当前候选，初始与清空时均为空。用 `Directory::inspect` 或 `Candidate::builtin` 取得全部候选，`prepare(Vec<Candidate>)` 返回原 Plan，沿用 manifest::Error、输入下标、64 包限制与依赖检查。保留输入对应表，检查 selected、replaced 和当前完整来源。每个包仅按外部独立核准的精确来源、修订及去重操作调用 `plan.grant`。授权必须关联整份原计划、当前会话和所用工厂版本，不能从候选字段生成同意。外层负责工厂版本、主体与原回答的关联。Plan 自身不记录这些事实。
2. `replace(plan, grants, check, activate)` 消费计划和许可。先按 PL02 检查归属、基准和完整许可，再由宿主 `check(Phase::Start, ordered)` 检查整组，失败时零构造。ordered 是按 PL01 拓扑排序的 `&[&Candidate]`。检查须覆盖主体、配置、来源信任、操作适配、依赖版本、撤销、取消、截止时间和新旧并存预算。只做无副作用的同步核查，拒绝使用 assembly::Reject。
3. 逐包 `activate(&Candidate, &[Dependency<I::Data>])` 返回 `Result<I, Fault>`。每个包恰好一次，直接依赖按声明顺序提供已构造的新代 candidate 与 data。`Instance::data(&self) -> &Self::Data` 暴露生命周期内稳定的只读数据，不能导出执行权、宿主引用或可变授权。无依赖可用 ()。工厂须自行释放尚未交出的局部资源，不能提前公布实例、改写旧组或产生不可逆副作用。
4. 构造全部成功后 `check(Phase::Commit, ordered)` 再验一次。成功后一次切换注册与实例，按构造逆序释放旧组，返回前完成。每次成功均整组换代，同名同内容也不复用。空计划同样需要管理员批准和两次核查，空许可集，成功卸载全部。任何前置拒绝、构造失败或最终取消均保旧组与旧句柄，只逆序释放本次取得的实例。提交后取消不回滚。重试须重新准备并授权。
5. 原请求生成时 `bind(name)` 得到 Handle，找不到返回 plugins::Error::Inactive。`invoke(&handle, input, allow)` 重验原句柄，调用 `allow(&Candidate, Request)` 一次。Request 含实际 name、operation 和原 input。只在允许时调用同一实例的 `Instance::invoke(&mut self, Request)` 一次，返回 `Result<String, Fault>`。执行者没有准入回调。宿主检查实际对象、输入长度和当前授权，限制结果并按不可信内容处理。拒绝不执行。句柄可复用，每次重新批准。关联原始请求、限制并发计划数、识别重放和决定是否可再试由上层负责。
6. 撤权直接 `revoke()`，无需取得旧计划或再次批准。立即使旧计划和句柄失效，逆序释放全部实例，可重复。重新启用须重新准备、核准和构造。丢弃 Runtime 也逆序释放。新宿主不继承任何计划或权限。外层撤销先停接收，再执行 revoke 或关闭，不能用可能拒绝的计划更新替代撤权。

## 故障和边界

- new 与 bind 延续 plugins::Error，prepare 和 grant 沿用原分类。replace 的 Error::Assembly 保留原 Stale、Denied、Rejected(原因)。`Error::Activation { index, fault }` 使用从零开始的**原候选下标**。调用的 Error::Stale、Rejected(原因)、Execution(Fault) 区分未找到原代、宿主拒绝及已进入执行。Fault 限 Unsupported、Unavailable、InvalidInput、Failed、Unknown，分别表示不支持、不可用、参数错误、确定失败和结果待核实。错误不携带私有正文或凭证。执行失败不回滚实例内部状态，不自动重试，未知结果交原执行方核实。
- 外层认证并将写者、策略、操作和换代串行化至整个调用返回。同步方法不能中止卡住的回调。取消与到期按两次核查时的状态判定，构造期间到达的取消在提交前生效，未接入可抢占式截止。撤权前已受理的调用按原授权收尾。受信实现须无 panic、有界，不能逃逸资源、在析构中重新准入或留下异步工作。仅适合能通过 Drop 完整释放的资源。没有崩溃兜底、动态第三方代码隔离、持久幂等回执或跨语言兼容承诺。
- 先发布声明再构造会留下无实例的路由。逐项切换还会让依赖跨代。本节点只接收整个目标组并承担双份峰值，拒绝超预算操作。共享长寿命资源与可失败清理需独立租约及回执，留在 PL02-G 继续验证。

## 原型验收

在 PL03-D1 独立工程运行 `bash validate.sh`。`tests/plugin_instances.rs` 独立断言完整许可、跨表与跨代、依赖内容与顺序、失败和取消保旧、同组更新、空组、撤权、关闭与实际资源释放。`examples/plugin_instances.rs` 从本地声明和内置词表生成索引，执行公开查询、拒绝内部查询并撤权。原型不写入正式工程。
