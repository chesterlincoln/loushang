# HOST11 · 两份批准遇到同一文件

[提案](../../proposals/write-lock.md) · [评审](../../reviews/hosting/write-lock.md) · W-02 · P03.2、P06.1、J08、J22–24、J27、任务 A

## 使用者与上游

同一项目由两个会话分别打开。甲获准改价格，乙从子目录打开也获准改价格，两人看到同一原文。两份授权文件清单可以不同。若二者都得到成功，至少有一项成果会静默丢失。另一种场景是人用编辑器保存，忽略协作锁。两种风险要分别验证。

2026-12-26 核对指定 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，与 R2 起点相同，docs/internals 无工作树差异。只用其公开设计，未读实现、测试或示例。以下相对 docs/internals。

- strategy/strategy.md、glossary/loushang-product.md 的 Code-Enabled Product 与 Coding Product、architecture/architecture-overview.md 的 Truth And Authority Model、architecture/subsystem.md 的 Hosting 和 Harness 段落分开可验证交付、产品策略、执行及授权。上游 Hosting 侧重本地子进程。Rust 沿用 W01 的落点，Hosting 负责本地文件机制，Harness 核对主体与当次意图，Coding 认定工作产物。成功写入本身不证明交付。
- architecture/harness/workspace-path-mutation-boundary.md 把规范路径与变更队列放在通用层，按同一绝对路径协调，独立文件允许并行。workspace-operation-boundary.md 区分操作和产品范围、审批。文档不能证明普通文件队列提供跨进程锁、提交后持久化或与外部编辑器互斥。Rust 为本机重开与跨进程另验，不承诺两版排队、错误、身份或数据互通。

## 已知证据及缺口

1. F01 在 e4df584e1 的公开探针 two_writers 得到两份 Written，磁盘只留 one。该次只有同进程两个 Workspace，不能把它套到当前版本。见 probes.md L198–251、evidence/probes.log L52。
2. 本次从 rust/main@b0d323872e526eaed15c08011b171eb8609a06b0 导出干净底稿。[HOST02](../../design/hosting/03-identity.md) 已对目标加排他锁，其他授权输入加共享锁，替换前后同时持有两代锁，目录同步失败返回 Unknown。src/hosting/workspace.rs 的 write 和 tests.rs 的 process_boundaries 已覆盖部分持锁、异常退出和同步前场景。还需同步放行不同计划，核实磁盘、两份回执、旧计划和最后核对后的真实竞争。
3. **新反例 WL-F1**。在现有 read_faults 测试读入口只加断言。两个输入 config 与 reference。第三遍读取 reference 前，另一线程写入同目录新文件并改名为 config，独立确认内容 edited。尚未返回的最后一遍全量核对继续读取 reference 并完成。旧路径返回 Written，磁盘为 approved。仅本次 rename 已实测，失败断言令同轮第二种方式未执行。该次编辑发生在目标采样之后，属于旧版披露的窗口，未推翻协作锁。默认逐名排序使窗口还包含对剩余输入的全部读取和摘要计算。
4. 本节点仅在没有产品私有状态的受信合成目录检验现有 Write。硬前置 [W-01](../../proposals/private-state.md) 尚未通过，产品不可据此直接装配。W-03 的 [HOST08](../../proposals/write-proof.md) 另核准预期输出。src/production/coding.rs L272–292 仍写后重采现场，不能填补该缺口。批准撤销、持久意图与跨端交接须由 Harness/AppHost 独立联调。未证明真实两个产品会话互斥、撤销原有工作或解决普通仓库的全部编辑竞争。
