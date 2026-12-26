# PL09 · 刷新失败时能否继续使用已核准的 Skill

[设计与实验](../../proposals/skill-walk.md) · [明示根](../../design/plugins/06-skills.md) · [推导根](../../design/plugins/07-skill-roots.md) · [质量复核 Q5](../../reviews/system/static-quality.md)

核对 zhnt/loushang 本地 lane/gui 的 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，与 R2 起点一致。只读公开资料。上游 docs/zh-CN/user-guide/README.md 第 373–389 行说明项目与用户根、默认六层、根为零、遇 SKILL.md 截止、额度不足时首次省略和刷新保旧。docs/internals/plans/2026-11-30-skills-discovery-improvement.md 第 94–103 行提出逐根广度优先、有序检查、忽略子集和策略内完整。计划是设计依据，未验证 Python 运行结果。Python 的配置继承、命令和报告格式不在本次互通范围。

P04.2 的直接消费者是替会话选择引文规则的受信宿主。Harness 持有选择、冻结正文和发布代次。主体、根、可用期限及逐次用途由宿主核准，读取规则不产生模型输入、执行或写入权。产品展示与跨端接管仍待上层实测。

Rust ba3f8833202fa0e2d9ce1a5871dc7eb02fd899ad 的 scan.rs 与 PL06-D1 记录的旧版文件相同。Q5 历史记录中第 267–363 行的 tree 在本版位于第 272–368 行，同时处理目录工作、计量、复核及覆盖状态。风险在于拆分后某个晚到的错误仍可能泄出计划，尤其当用户已选中旧版时。没有认定已存在该缺陷。已确认的 PL05 和 PL05-R1 保留原审批链及整次预算。

[PL06 S4](../../proposals/plugin-skill-scan.md) 已提出拆分，隔离原型也已存在。[PL07 T4](../../proposals/plugin-skill-selection.md) 关注同根选择及取用。两者仍待各自评审。本节点复用 PL06 原件，补查已有生效组时，完整路径各检查点、超额后的独立检查、整根最终回访和 Commit 拒绝后的原票据。超额分支和正常分支可以有相同的回调序号，须分别核查。只替换扫描器，选择和读取侧保持正式版本。没有第二份候选实现。树中可变文件的原子快照、真实宿主审批和并发写者仍不在受信同步 SDK 的保证内。
