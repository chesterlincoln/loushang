# 29 Hosting 进程管理

Hosting 统一管理本地子进程及其通信端点。这里的子会话指一个进程和一条通信通道的组合。它与用户的对话会话、子 Agent 的业务任务有不同的生命周期。

## 进程和通信端点都就绪后再交付

假设进程创建成功，但父进程没有取得可用的通信端点。若把进程句柄提前交给调用方，调用方可能一直等待一条无法到达的就绪消息。

为此，宿主通过 `ChildSessionHostingPort` 把进程和端点作为一项操作管理。启动成功只公开一个 `ChildSessionLease`，代表对这组资源的管理责任。启动失败时，创建方清理已取得的资源，不向调用方返回租约。进程和继承端点必须来自匹配的平台适配器，不能擅自切换到 stdio 或 TCP。

| 环节 | Hosting 负责 | 上层仍需处理 |
| --- | --- | --- |
| 启动准备 | 核对平台资源、端点和进程创建条件 | 是否允许执行、采用哪种策略 |
| 创建 | 选择匹配的进程与端点后端，限制继承的资源 | 应用握手、协议分帧和就绪判断 |
| 运行与关闭 | 观察进程退出，协调端点关闭和资源回收 | Worker 健康判断、重启策略和业务结果 |

正常关闭时先回收进程，再关闭端点。尚未清理的资源继续占用容量，发生清理故障的宿主停止接纳新请求，不能把清理失败计作释放成功。

## 与 Harness 的关系

Harness 可以显式装配 Worker 适配器。是否启用由装配方决定，基础 Hosting 不接管沙箱审批和 Worker 协议。选定后端启动失败时不能在本次尝试中悄悄改走另一条路径。

Linux 与 Windows 可采用不同的原生进程和端点实现。对外都要区分启动失败、进程已退出和清理未完成。应用已启动只说明资源可用，仍需等待上层协议握手才能接受业务请求。

**设计依据**　[Hosting](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/README.md) · [职责边界](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-002-hosting-top-level-placement.md) · [子会话](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/atomic-child-session-h4.md) · [继承端点](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/inherited-peer-endpoint-h3.md) · [Worker 适配](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/harness-worker-adapter-h5.md) · [平台实现](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/hosting/process-platform-h2.md)

---

[← AppHost 与 AppService](28_apphost_appservice.md)　·　[目录](00_index.md)　·　[AppServer 与客户端协议 →](30_appserver.md)
