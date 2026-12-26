# H09 · 从指定位置另开会话

[分支协议](../../proposals/session-branches.md) · [评审](../../reviews/harness/branches.md) · [J19](../system/practice.md)

基准为 zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，以下均为 docs/internals/architecture 下的文档。未读取 Python 源码、Tests 或 Examples。

- hosted-session-commands.md 把 fork、clone、branch 和 tree 归为已有嵌入式能力，Hosted 仍需对应路由。harness/session-command-pack-boundary.md 定义当前点、显式记录的 before 与 at。产品决定哪些记录适用，生命周期与导航负责选取和创建。
- harness/agent-transcript-lifecycle-boundary.md 只复制选择的祖先路径。新副本有独立头部和身份，保留旧记录身份。harness/conversation-persistence-refactor.md 提议新键下的头部和初始历史一起可见。harness/session-inspection-boundary.md 把候选位置与统计列为检视能力。这里区分实际产品入口和设计依据。
- Rust 097d757ee 加 H08 可重新核对选择并排他创建空会话。src/production/coding.rs 从本地 Result、Finish 推导工作与验证结论，src/apphost/service.rs 从本地 Begin 推导已提交请求，src/harness/runtime.rs 从本地成功问答推导模型历史。照搬父日志会让旧工作在新身份下冒认，简单追加中断也不能消除这些推断。只有父 ID 的引用又不能保证父会话移除后仍可读。
- 选择复制私有、只读的祖先前缀，保留原会话、序号和操作身份。活跃记录从零另计。父审批、输入队列、运行状态及履约均不转交。模型采样前如何选用历史、用户看见哪些片段、不同产品允许的分支点、工作区重新授权、保存与清理政策仍由后续消费者落地。
