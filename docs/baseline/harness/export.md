# H07 · 不披露正文的会话导出

[P03.1g 与 J19](../../proposals/session-export.md) · [查找历史](discovery.md) · [评审](../../reviews/harness/export.md)

核对 zhnt/loushang lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture。仅使用以下文档。

- harness/conversation-persistence-refactor.md 的 Store invariants、提交约束和派生信息说明导出是非权威制品，有限长度的文本同样可能含敏感代码或提示。
- harness/session-command-pack-boundary.md 的职责表和命令参数将操作路由交给通用命令层，产品装配 HTML 或 JSONL 格式、路径选择及文件策略。
- hosted-session-commands.md 的命令表列有导入和导出。Hosted 仍依赖明确的资源交接与生命周期路由。命令存在不证明远程下载和发布安全。

Rust 43a05bd1c 的 SessionSnapshot 提供经过重演的历史，原始 Entry 可序列化，但含操作号、标题、文件、调用、回复、审批版本、提示、备注等敏感信息。即使删除令牌样式的片段，残余仍可能暴露源码和用户资料。AppHost 行文本也已经混入正文，不能当作安全导出。现有宿主没有供人核实中断、批准、拒绝与原执行方结论的脱敏成品。

本节点选择受信产品层消费公开只读快照，保留可核实的时序与批准链，默认省略全部自由文本和标识。输出不等同完整聊天存档、交付证明或可恢复数据。在 Harness 目录建档以追踪 P03，格式由 Production 拥有。P07–08 另验选择、脱敏预览、收件人、保存权限、传输、冲突和失败恢复。J19 的分支及浏览、含正文的授权摘选分别跟踪。未经用户授权不对外发送。
