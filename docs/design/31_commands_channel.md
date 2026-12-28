# 31 命令、RPC 与 Channel

用户在终端中输入的命令、外部程序控制会话的 RPC，以及订阅工作事件的 Channel，可能都以文本传输。选择接口时先看要操作的对象和期望得到的结果。

| 需求 | 对应接口 | 谁解释请求 |
| --- | --- | --- |
| 在当前会话执行命令 | 会话命令及产品提供的命令集合 | 产品定义含义，Harness 负责共用的注册与调度 |
| 程序化操作产品会话 | Product RPC | Harness 的 RPC 宿主处理逐行消息，产品提供操作 |
| 提交工作或接收事件 | Channel JSONL | Channel 校验消息外层格式，注入的操作端口处理请求 |
| 连接托管应用并控制会话 | AppServer 协议 | AppService 依据当前连接及控制权协调 |

## Channel 的六种消息

客户端以 `operation_request` 发起请求。宿主接受后发出 `operation_accepted`，其中包含请求标识、操作标识及可选的运行标识。后续事实通过 `event` 传递。

客户端请求取消时发送 `operation_cancel_request`。返回 `operation_cancelled` 只说明取消请求已受理。要判断工作最终是取消、完成还是失败，仍需查看工作事件。双向的 `error` 用于传输或受理错误，不能替代 Work 的终态。

## 断开后怎样确认工作状态

例如，客户端已收到操作受理回执，但在收到完成事件前退出。再次连接时，调用方应利用已有操作或运行标识，通过已授权的 Work 查询端口查明状态。六种 Channel 消息本身不提供持久订阅、自动补发或跨进程执行去重保证。若直接把传输失败映射为工作失败，重试就可能重复执行。

Channel 的逐行 JSON 适配器与 Product RPC 分别维护自己的格式和操作表。普通会话无需为了发送一条消息经过 Channel。

**设计依据**　[Channel](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/channel/README.md) · [JSONL](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/channel/rpc-jsonl-boundary.md) · [命令](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-command-pack-boundary.md) · [RPC](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-rpc-operation-boundary.md) · [Channel 宿主](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/channel/channel-host-boundary.md) · [工作事实](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md)

---

[← AppServer 与客户端协议](30_appserver.md)　·　[目录](00_index.md)　·　[事件、追踪与诊断 →](32_events_diagnostics.md)
