# 领域产品、本地扩展和履约

按 [lane/gui 0ab5bc1c26d9 的上游文档](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 确定语义。相对 a52b07cee197，新增的 harness/plugin/future-architecture-v3.md 是未来提案，生命周期以已确认决策为准。

| 依据 | 已有职责或问题 | V1 的取舍 |
| --- | --- | --- |
| coding/README.md | Coding 维护历史意图、当前准入与兼容性。旧 ARD-001 已被替代 | 用 Production 定义同级领域包。Coding 提供模板、文件授权需求、方法和验收方式。已保存会话中的指令与权限分开 |
| harness/plugin/README.md | 上游包含数据插件、独立工作进程、升级和迁移等不同成熟度的路径 | 内置能力和本地声明采用同一注册契约。选定本地声明才读取，执行前逐次检查；不加载二进制、远程包或任意脚本 |
| harness/key-designs/plugin-session-lifecycle-convergence.md | 会话负责成员关系和释放。注册、能力生效、版本退役与记录各有权威 | 一个会话一份活动集合。冲突无部分激活。摘要标识具体版本，停用使旧句柄失效，不能用日志恢复历史执行权 |
| coding/method-facts-contract.md | 方法、计划、步骤身份可追投影，避免事后重读易变方法文件 | 方法定义任务次序与证据要求，开始时冻结版本。记录结构化验证事实，投影不依赖模型声称的完成状态 |
| work/README.md、harnesswork/README.md | 通用 Work 核心逐步归入 HarnessWork，后续迁移目标不能当作已有能力 | 用独立的工作阶段与证据判定验证成功，无需复制整个编排系统。会话负责消息与授权事实，工作记录只保留与验收相关的引用 |

V1 用 Coding 实际接入验证。以独立的笔记或资料阅读示例检验接口是否泄漏产品依赖，不新增交付领域。未来的产品包可按相同声明提供领域 Agent、工具和方法。独立分发及 Market 不在此次开发中。
