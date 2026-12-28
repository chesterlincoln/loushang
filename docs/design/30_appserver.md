# 30 AppServer 与客户端协议

AppServer 定义客户端可以发出哪些请求、如何封装消息以及怎样报告协议错误。AppService 实现托管操作，具体产品决定领域行为。连接可用时，仍要分别核对当前操作、会话和控制权限。

## 一个最小请求

下面的示例只展示请求外层格式。服务端还会检查操作载荷、连接类型和可用权限。

```json
{
  "protocolVersion": "loushang.app/v1",
  "requestId": "cli.0042",
  "operation": "mux/list",
  "payload": {}
}
```

四个字段均必填，顶层不接受其他字段。`requestId` 长度为 1 到 512 个字符，首字符为英文字母或数字，其后还允许点、下划线、波浪号和连字符。`requestId` 用于匹配请求和响应。重复使用同一标识不保证服务端自动去重。

## 请求如何被接受

| 检查 | 例子 | 失败后怎样处理 |
| --- | --- | --- |
| 消息格式 | 版本、字段、操作名及该操作的载荷 | 报告 `invalid_request`，修正请求 |
| 连接能力 | `sessions/list` 需要发现能力，`workspace/models` 需要受管配置和显式工作区端口 | 区分操作不可用和当前主体无权访问 |
| 状态有效性 | 客户端持有的附着关系或视图已过期 | 根据 `stale_attachment` 或 `snapshot_required` 重新附着或读取快照 |

JSON Schema 定义请求外层字段和可用操作名，具体载荷由对应操作的编解码器严格校验。服务实例和操作端口由装配方提供，协议组件不创建 AppService。基准保留旧名称 `AppClientV1`，其共享服务协议的规范名为 `AppServicePortV1`。可选执行与发现接口要单独判断。

收到响应前连接中断时，优先查询原操作结果。带副作用的请求不能在未知状态下直接重发。

**设计依据**　[Python 编解码器](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/src/loushang/appserver/protocol/codec.py) · [AppServer](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/README.md) · [Schema](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/app-protocol-v1.schema.json) · [托管协议](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/hosted-application-g11.md) · [服务语义](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appservice/README.md) · [可分离连接](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/detachable-local-workspace-g16.md)

---

[← Hosting 进程管理](29_hosting.md)　·　[目录](00_index.md)　·　[命令、RPC 与 Channel →](31_commands_channel.md)
