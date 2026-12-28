# 28 AppHost 与 AppService

同一个宿主进程可以同时接受多个客户端连接。用户从另一台终端打开原会话时，系统要识别原来的工作实例，决定新连接能看什么、能控制什么，并保证最终只关闭一次。

## 职责划分

| 对象 | 管理方 | 负责的决定 |
| --- | --- | --- |
| 已准入产品目录、产品运行时 | AppHost | 按调用方指定的产品标识查找并绑定实例，确定最终释放方 |
| MuxSpace 和成员 | AppService | 哪些托管会话属于同一个具名集合 |
| 客户端附着与控制权 | AppService | 哪个连接当前可以观察或操作，旧控制请求是否仍有效 |
| 具体会话的执行就绪状态 | Product | 当前环境能否继续执行，哪些输入已经提交 |
| 消息编解码和连接 | AppServer | 请求格式是否有效，如何交给相应服务端口 |

MuxSpace 可以理解为一组有名字的托管会话。一个连接加入或离开这组会话，不会因此取得产品运行时的所有权。

## 两个客户端同时打开一个会话

1. AppHost 按同一个产品会话标识查找活动绑定。若正在创建，两个请求等待同一项创建工作。
2. 共享实例的创建过程不等于共享控制权。本机可分离模式（G16）下，一个 Mux 同时只允许一个控制方。第二个客户端尝试附着时收到 `already_attached`，不能直接接管或以只读方式旁观。
3. 原连接脱离后，旧连接尚未答复的审批失效。已受理的普通执行仍由原执行登记组件收尾。
4. 控制权释放后，新客户端重新附着并读取最新快照。会话历史可以先展示，执行须等产品报告就绪。

## 服务重启后的重建

启用连续性存储时，一个应用标识对应一份独占租约。应用保存具名集合及期望成员关系。重启后，新实例取得租约，通过当前目录逐个重新打开规范会话，重建 AppService。旧的连接、控制权和执行句柄不能直接复用。若无法取得租约，不应创建第二个写入方。恢复任一成员失败时，整次重建失败，不能把缺少成员的集合当作恢复成功。

**设计依据**　[G16 控制权](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/detachable-local-workspace-g16.md) · [AppHost](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/README.md) · [AppService](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appservice/README.md) · [连续性](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/durable-hosted-application-continuity-g13.md) · [绑定决策](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md) · [恢复准入](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-006-hosted-resume-readiness-and-admission.md) · [执行接口](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appservice/execution-contract.md)

---

[← 运行方式与部署拓扑](27_deployment.md)　·　[目录](00_index.md)　·　[Hosting 进程管理 →](29_hosting.md)
