# 36 接口、配置与数据兼容

> Rust 实现建议 · 尚未验证，供工程设计评审。

兼容性需要按方向和版本说明。Rust 客户端能向 Python 服务端发送一个请求，只能证明这一类请求在指定条件下可用。配置能否复用、会话能否续写、数据能否迁移，需要各自的证据。

## 首批验证清单

| 对象 | 固定的输入或版本 | 要比较的可观察结果 |
| --- | --- | --- |
| 模型目录 | 同一提供商、两个端点、同名模型 | 完整三元组唯一命中，省略端点导致歧义时报告错误，核对认证声明选择 |
| 应用协议 | `loushang.app/v1`，指定连接类型 | 正常请求、未知顶层字段、无权操作、过期附着的响应 |
| 工作区配置 | A 组保留旧设置且没有新标记，B 组已发布新标记 | 两版选择相同的存储位置和写入方，不重新初始化已有数据 |
| 会话历史 | 指定会话、分支和首条续写输入 | 只读不改变状态，恢复后首条消息只提交一次 |
| 工作记录 | 同一组受理、失败、取消与终态事件 | 状态、事件位置、结果和证据引用一致 |
| 本体存储 | `loushang.ontology.sqlite` v3，指定布局 | 正确恢复来源信息，拒绝未知版本、布局及不完整的输入 |

## 读写分开验证

先用副本核对只读行为。验证读取过程没有启动工具、刷新插件、写入会话或更新格式。需要写入时，再使用隔离副本分别验证新增、重复提交、写入中断和再次打开。若承诺双向互读，还要由原版本读取新版本产生的数据。

考虑一个具体失败场景。首条消息实际已写入，但响应丢失。重试方应按原标识查到同一条记录，不能再追加一条，也不能据此推断模型调用或外部命令是否已经执行。

## 对外声明的条件

每项结论记录基准提交、Rust 版本、平台、读写方向、样本范围和已知限制。未经验证的写入路径保持关闭。确需改变格式时，先确定旧版读取范围、迁移前检查、失败恢复和最终切换条件。一旦发布工作区的新存储隔离标记，即使标记损坏或新存储暂时不可用，也不得回退到旧写入方。

本表是验证计划。当前没有据此宣布两版已经互通，也没有执行迁移。

**设计依据**　[协议 Schema](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/app-protocol-v1.schema.json) · [工作区兼容](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-008-workspace-upgrade-compatibility.md) · [消息提交](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-005-resume-continuation-commit.md) · [SQLite v3](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ontology/ARD-005-source-aware-sqlite-v3.md) · [模型接口](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/ai/loushang-ai-public-api-design.md)

---

[← Rust 执行与资源管理](35_rust_runtime.md)　·　[目录](00_index.md)
