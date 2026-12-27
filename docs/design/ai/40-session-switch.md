# AI40 · 在旧请求返回前切换模型目录或账号

[SDK 入门](26-package.md) · [上游依据与缺口](../../baseline/ai/session-switch.md) · [消费契约](../../proposals/session-switch.md) · [离线示例](../../../examples/session_switch.rs) · [契约测试](../../../tests/session_switch.rs)

要核对一份发布清单，个人账号 Blue 已提交一个问题，还有一个获准的问题在排队。这时项目目录覆盖了同名模型。新任务可以单独确认后在项目地址完成。旧调用仍由原发起者收尾。即使移除项目配置、恢复原地址和账号，也不能直接放行旧队列。最后换到 Gold 时，只转交刚选中的一段助手正文和新问题。

## 在本地运行

按 [AI26](26-package.md) 安装构建依赖，然后在仓库根目录运行。无需账号或网络。两个命令组只改变合成目录声明，使用同一个内存适配器。这里检验 SDK 的使用方式，线上协议映射另见[传输矩阵](30-wire-matrix.md)。

```sh
PROTOCOL=openai-completions cargo run --frozen --example session_switch
PROTOCOL=openai-completions cargo test --frozen --test session_switch
PROTOCOL=openai-responses cargo run --frozen --example session_switch
PROTOCOL=openai-responses cargo test --frozen --test session_switch
```

四次预览都应显示 `lab:west:writer` 和所选协议。首次、移除覆盖后及换号后的来源均为用户，中间一次为项目。地址只展示两条已知的模拟 URL。前三次是 Blue，最后一次是 Gold。检查回切后出现“旧请求被拒，未进入准备”，最后只收到选中摘录和新问题。这个非交互示例用固定输入模拟确认，不打印正文或推理。`PROTOCOL` 只有取值 `openai-responses` 时选择 Responses，其他情况使用 Chat。这是样本开关。

## 宿主负责一次许可

1. **选择和刷新**　[私有宿主](../../../examples/session_switch/host.rs) 用 `CatalogLayers::build` 组装声明。首次通过完整 ID 选择，刷新时用 `get` 找回同一 ID。调用者须核实工作区、目的地、账号、来源和具体转交内容。地址、`Model` 相等或 `Reply::origin()` 都不能证明许可仍有效。
2. **确认和排队**　`approve` 把已获准的新问题和可选的 [AssistantText](11-excerpts.md) 固定为一次请求。`start` 按值消费请求并校验选择身份。每次刷新先暂停，再为成功的选择建立新身份。旧请求仍持有原来的 `Arc`，同值重建、回切或换成另一个宿主都不会恢复许可。失败时上一次选择只供查阅。修复目录后要重新刷新并确认。
3. **提交和收尾**　每次启动都用当前绑定创建适配器，调用 `stream` 后由原调用者 `finish` 并核对 `Stop`。返回流时可能尚未进入 `send`。此时刷新也不会收回这次调用。迟到的回复不能改写当前选择。丢弃流不能证明对端未收到，结果不明时先核对原请求，避免重复提交。
4. **迁移内容**　同一声明只换账号时，直接交出完整历史仍可能把旧用户输入和私有推理带到新账号的准备阶段。按[历史绑定规则](06-history.md)核对后，只用新获准的正文重建上下文。示例按分隔符选取固定合成片段。真实使用时须由用户核对范围，不能自动截取或复制旧回复。

| 发生阶段 | 本例返回 | 恢复方式 |
| --- | --- | --- |
| 刷新 | 缺少 bindings 为 InvalidData，空列表为 InvalidCatalog，原 ID 消失为 NotFound | 纠正来源，重建成功后重新确认 |
| 暂停时确认或启动、消费过期请求 | Authentication | 查明当前选择并重新授权。该错误在此处只表示本地拒绝 |
| 目标不支持摘录 | Unsupported | 停在准备前。另行批准独立问题后才可继续 |
| 已经开始调用 | 原调用独立完成或报告错误 | 切换仅影响后续准入，另行治理强制撤销和重试 |

## 独立使用和限制

可把 `examples/session_switch.rs`、同名目录中的两个文件及 `tests/session_switch.rs` 按相对路径放在新的 Rust 2024 工程。依赖仅需提供 `loushang::ai` 的本地库、`async-trait 0.1`、`serde_json 1` 和 `tokio 1` 的 `macros,rt,sync,time`。目录声明由消费方生成。不要将示例的 `Host`、`Approved` 或[收件器](../../../examples/session_switch/local.rs)当成库入口。

每份内存收件器只供一个小请求和一个等待者使用。只能在同步点读取准备、发送和收件次数。响应标记和收件内容都是合成数据。它们无法证明真实路由、账号、凭证、录制或远端交付。进程内身份仅适用于可信串行宿主。多写者、持久化或重启时须重新核验当前权限。实际准入、工作区隔离、历史迁移和四端提示仍由 Harness、AppHost 及各客户端分别验证。
