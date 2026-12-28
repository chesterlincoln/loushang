# 25 会话历史、上下文与恢复

用户打开一段旧会话时，可能已更换模型、关闭插件或撤销文件访问权限。用户仍需要知道上次做了什么。系统应把查看历史、重建上下文和允许新操作分开处理。

## 恢复时的三个判断

| 用户动作 | 需要核对的内容 | 允许产生的影响 |
| --- | --- | --- |
| 查看历史 | 会话身份、可读范围、记录和分支是否可验证 | 读取与展示，不取得写权限、不加载第三方代码或启动 Worker |
| 准备继续 | 当前产品、运行配置、资源变化和可用能力 | 给出就绪状态或阻塞原因，保留尚未发送的输入 |
| 提交新消息 | 当前授权、实际目标、输入标识和资源证据 | 通过权限和资源检查后提交消息，按当前环境运行 |

历史预览不能直接充当可执行分支。恢复准备可能改变产品的持久状态，后台历史查询不得触发这一过程。托管恢复复用同一产品绑定。若已有活动会话，客户端应重新连接它，避免从磁盘再启动一份。

## 首条消息只提交一次

按可写恢复契约，首条用户消息、运行时绑定元数据与资源证据合并到一条 `agent.message` 记录中。提交与后续核对沿用同一个记录标识。记录保留本次恢复依据，不保存可继续使用的授权或凭据。

若消息已成功保存，随后发布运行时失败，应明确报告“消息已保存，响应未启动”。记录去重并不保证模型或工具恰好执行一次。

如果写入后没有收到回执，先查原始记录。涉及进程启动等外部影响时，还需核对执行方日志。记录不全时保留“结果未知”，不能把同一条消息当作新请求再次投递。

## 长会话怎样恢复模型输入

根据窗口比例和预留令牌分别计算压缩阈值，取两者中的较小值作为预算界限。产品决定压缩时机和摘要策略。摘要用于重建上下文，工作结论仍以原始证据为准。

对于需要记录的模型输入，先固定逻辑请求和提供商实际可见的内容，持久化足以重建请求的事实，再检查取消状态并允许传输。保存失败时不能静默丢掉材料继续发送。以上是恢复设计约束，具体入口的支持范围需逐项验证。

**设计依据**　[历史和权限](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-004-resume-history-and-current-authority.md) · [继续执行](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-005-resume-continuation-commit.md) · [压缩](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/context-compaction-journal-foundations.md) · [模型输入](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/model-input-persistence-capacity-recovery.md) · [托管恢复](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md) · [副作用核对](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-007-resume-native-effect-correlation.md) · [预算](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/context-budget-accounting-boundary.md)

---

[← 数据归属与存储布局](24_storage.md)　·　[目录](00_index.md)　·　[工作事实与证据留存 →](26_work_evidence.md)
