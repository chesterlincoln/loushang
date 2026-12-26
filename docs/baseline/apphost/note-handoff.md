# APP-02 · 连接交接后核对一条备注

[服务现状](README.md) · [会话原件](../harness/note-target.md) · [候选](../../proposals/note-handoff.md)

复查 zhnt/loushang lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的公共文档 docs/internals/architecture。gui-session-capabilities.md 第 12、26–34 行中，Harness 持有审批规则，AppHost 发布会话内编号。控制代际切换丢弃旧答复，编号失效和查询失败有不同反馈。按编号查询权限变更只覆盖最近一次、当前实例。结合 appservice/README.md 的客户端与恢复职责、apphost/contract-model-a0.md 的产品绑定，保留原编号、显式控制权和只读核实，不能据此推定上游提供持久备注收据。

Rust 8c71d766a [共享服务](../../design/apphost/01-service.md)区分控制与观察。[Client::resolve](../../../src/apphost/service.rs) 第 350–381 行在写入时才给文字分配 UUID，失败提示重开。相同内容不能说明对应哪次中断、哪个请求或哪一代控制。既有写者检查也无法区分同一主体先后打开的两份表单。HR10 已在隔离的受信 Session 复现旧文字写到后一个目标。低层原件能拒绝换目标，但没有连接、换人或撤权概念。

AP02 只研究受信宿主持有同一根会话的连接交接。须演示不接管也能核对、接管后同一主体的旧消息无法写入、断连和取消不代表执行结果、撤权后已命中也不披露。相同绑定的其他目录不能代收。H-02、H-03、输入与审批的身份、正式 Client、托管路由和四端演练仍需独立确认。未使用 Python 测试或示例。
