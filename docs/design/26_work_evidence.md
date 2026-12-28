# 26 工作事实与证据留存

一个工作项可能产生数百条流式更新。事后判断测试是否通过，主要依赖测试范围、结果和对应版本。保留每一帧界面刷新既增加成本，也无法替代这些依据。

## 最少要保留什么

以下规则适用于明确采用新留存契约的 Work。旧记录缺少策略声明时，标注为“未声明”，不能推断审计已关闭。

- 工作标识、操作、生命周期、已发布的实际结果及解释结果所必需的依据必须保留。
- 产品可以在约束内配置审计和诊断范围。HarnessWork 在受理时确定本次有效的留存规则，运行期间按该规则处理事实。
- 会话正文由 Transcript 或原内容存储管理。Work 可以引用已经确认提交的记录，避免从界面文本猜测出处。

## 如何查找工作对应的原始消息

复核者从 Work 取得来源标识，再通过产品提供的授权读取接口打开原会话，定位记录并验证分支。只有同时满足读取权限与来源检查，才能展示相应正文。若内容已不可用，应报告引用无法解析，不能从其他会话补一段相似内容。

该引用设计首先覆盖同一 Linux 用户、同机且已获授权的 Coding SDK 会话。在重新打开原会话的场景中，另一读取方等待原写入方关闭后再读取固定记录，并核对它与上级记录的关系。基准版本保留原有正文和流式记录，同时增加引用，部分内容仍会重复保存。

## 三种读取目的

| 目的 | 所需证据 |
| --- | --- |
| 查询当前状态 | 读取当前快照，区分运行中状态与已确认写入的状态 |
| 追溯某个事实 | 按固定引用读取相关记录，标出来源缺口 |
| 完整审计 | 按授权与实际留存范围核对事件、结果及原始材料 |

写入报错后，内存中可见的状态不能证明持久化成功。应以成功回执所确认的位置或受控重新读取的历史为准。多份日志之间不假设存在跨库事务。重放只还原已知事实，不再次执行命令。

**设计依据**　[共享边界](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md) · [留存与重放](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/key-designs/fact-retention-replay.md) · [引用](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/key-designs/transcript-references.md) · [工作状态](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/README.md) · [目标记录](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/goal/README.md)

---

[← 会话历史、上下文与恢复](25_continuity.md)　·　[目录](00_index.md)　·　[运行方式与部署拓扑 →](27_deployment.md)
