# 27 运行方式与部署拓扑

决定运行方式时，先回答两个问题。谁拥有应用进程？客户端离开以后，已受理的工作是否仍有人负责？同一个终端界面可以使用不同运行方式，不能由界面外观推断进程寿命。一个应用可托管多个 [Mux（具名会话集合）](28_apphost_appservice.md)。

| 运行方式 | 进程与连接 | 断开或退出 |
| --- | --- | --- |
| 嵌入式 CLI、TUI 或 SDK | 调用进程内装配所需能力，默认无需监听端口 | 运行资源随所属进程关闭，不承诺退出后继续执行 |
| 前台 stdio 托管 | 启动器拥有前台子进程，通过继承的管道交换消息 | 输入流结束触发关闭，主动脱离某个 Mux 与管道关闭不同 |
| 本机可分离托管 | 独立运行的应用通过认证的本机回环连接提供服务 | 终端断开释放其控制权，已受理的任务可继续运行 |
| lmux 受管部署 | 由部署管理组件启动或复用本机服务，客户端按名称连接 | 连接已有服务与新建服务分开处理，不能借重新连接隐式重启 |

## 关闭终端、关闭管道和重启服务的区别

假设复验仍在进行。用户关闭可分离终端后，只要宿主仍在运行，新客户端可以重新连接，先取得当前快照，再接收之后的事件。如果关闭的是前台 stdio 管道，原应用进入关闭流程。如果服务本身重启，持久化配置可以帮助恢复成员关系和历史，原进程中的执行无法据此接续。

这里引用的 lmux M0 契约限定于 Linux 本机受管部署，不承诺用户注销或机器重启后继续执行，也不涵盖跨平台系统服务。

## 集中部署还需要什么

本机回环连接限定在本机。若由一台服务器承载多个账号，还需确定身份认证、账号与工作区隔离、远程传输、资源配额和故障恢复范围。应分别验证这些条件，不能仅凭支持多个客户端就宣称已支持多租户部署。

**设计依据**　[前台托管](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/foreground-hosted-application-g12.md) · [lmux](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/lmux-contract-m0.md) · [可分离连接](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/detachable-local-workspace-g16.md) · [stdio](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/foreground-stdio-hosted-app-g14.md) · [服务重启](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/durable-hosted-application-continuity-g13.md) · [默认入口](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/architecture-overview.md)

---

[← 工作事实与证据留存](26_work_evidence.md)　·　[目录](00_index.md)　·　[AppHost 与 AppService →](28_apphost_appservice.md)
