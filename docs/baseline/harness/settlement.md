# H03-R2 会话中断后谁能确认执行结果

[协议提案](../../proposals/session-settlement.md) · [共同约束](../../design/03-continuation.md) · [逐轮证据](../../reviews/harness/settlement.md)

P03.1c 与 P07、P08 交接。复核 zhnt/loushang lane/gui 0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f 的 docs/internals/architecture 文档，未引用实现、测试或示例。

- decisions/accepted/ARD-022-command-execution-lifetime.md 的需求和权责规定停止等待、执行结束和界面通知是不同事实。原执行方负责回收，最终事实唯一。收到文本、断连、重新附着均不足以证明已经退出。
- harness/session-model-call-closure-boundary.md 第 247、278 行附近要求通过原操作身份和权威重读取核实未知提交。harness/conversation-persistence-refactor.md 第 348–410 行区分修订、重试、冲突、身份不可复用和派生副本。日志已提交与仓库确实修改是两个问题。
- Rust 20d90ce05 中原 H01 和 AppHost 把控制者写下的核实说明当作足以继续的证据。按任务 C 修订断言后，原实现单测实际返回 Idle，期望 Unresolved。用户可能在命令仍运行时再次执行，亦可能把文件存在误认作自己的操作成功。旧测试和示例中的放行必须显式改掉。保留操作去重、历史只读检查和现有写者保护。

本节点验证受信宿主仍持有执行者时的会话关闭、重开与迟到回执。须验证跨目录相同会话和调用、审批重放、旧格式、备注、容量、写者丢失、重复提交和收尾失败。P03.2、Hosting、P06 与 P07 继续验证实际执行者的启动检查、持久执行身份、进程死亡后的权威查询与清理、撤权并发和四端接管。不得以此节点关闭这些义务。
