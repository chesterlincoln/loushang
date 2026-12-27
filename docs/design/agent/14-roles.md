# Agent · 把公告退回原编写者

[上游与差距](../../baseline/agent/r16.md) · [交接规则 D1–4](../../proposals/r16.md) · [宿主](../../../scripts/agent-consumer/src/roles.rs) · [角色工作](../../../scripts/agent-consumer/src/roles/work.rs) · [评审索引](../../reviews/system/launch.md)

## 先试一次退回

按[独立接入](11-host.md)准备依赖，在 Linux 仓库根执行 `sh scripts/check-agent.sh --consumer`。脚本使用隔离的 AI、Agent 和 desk 临时工程，不需要账号或真实模型。若已复制完整的 desk 到该工程的 client 并生成离线锁，可在 client 单独运行以下命令。

```sh
cargo test --frozen --test roles
cargo test --frozen --lib roles::tests
cargo run --frozen --example roles
```

[示例](../../../scripts/agent-consumer/examples/roles.rs)中，编写者暂定周一 9 点，检查者核对只读值班表后退回，原编写者改为 10 点。输出“第1版经只读检查退回，第2版周一10点开馆，待复核”。输出成功退出 0，写满设备退出 1，显示失败不能授权重放。检查脚本还应拒绝误引 Harness 的临时程序。

## 调用者按什么决定交接

1. 建立一个 `roles::Desk`，传入整份公告的 Limits 和 [Reviewer::Normal](../../../scripts/agent-consumer/src/roles/offline.rs)。本地值班表固定为周一 10 点。TryWrite 和 TextOnly 用来验证越权写入和只答文字时都不会退回。
2. 用 `submit` 提交 Draft，公开整点须为 0–23。私信只给编写者，必须含非空白内容且总长不超过 1024 个 UTF-8 字节。这是短公告任务限制，避免复制无界历史。超限或全空白返回 PrivateInput，不截断，不接受空指令。传入的 String 已由调用者分配，外部入口还须在读取时限制大小。
3. 检查 Result。拒交时原步骤、记录、计数和余额保留，可以纠正版本后重试。接收后检查 Report 的 exit 和 `next_step()`。只有 Complete 和对应工具记录同时成立才继续。Check 时从 `saved()` 取版号提交 Check，Revise 时按原版号请求修订。Finished 表示本次操作结束，原本相符就保留原版，修订稿仍待独立复核。
4. 如要取消，触发令牌并继续驱动到报告。Blocked 时保留已保存稿和查表记录供核对，禁止再驱动。没有报告时 `remaining()` 为 None，不向新角色重发额度。六轮、三次工具刚好覆盖一次退回，已查表但欠最终答复时也按实扣账。

## 如何避免串用记录

一份工单只借出一侧 Session。Task::Save 绑定获准版本与时间，Task::Compare 只携带原稿副本。角色工具均不收参数，模型无法指定另一份公告。两个角色在各自完整历史上使用同一 [Agent 循环](../../../src/agent/drive.rs)。过版时重新生成消息，原编写者只收到版号与应改时间，不接收查表内部记录。授权给角色的历史不裁剪，调用号检查覆盖本侧每项提案。若将来压缩历史，宿主还须独立保存用过的 ID。

[外部契约](../../../scripts/agent-consumer/tests/roles.rs)只读 activity 的两组准备与发送次数，不读取任一角色的私信。常规构建不采集额外的上下文快照。[内部测试](../../../scripts/agent-consumer/src/roles/tests.rs)在测试构建中核对两侧系统指令、全部可见工具及检查端两次采样的消息，验证编写者的 op1、op5 与检查者的 op1 各自匹配本侧收据。另在准备后发出一次信号并挂起，确认尚未发送时丢弃驱动，核实没有余额或后继可用。

限制在受信、单进程、一次修订的离线示例。检查者不持有写入原稿的引用。宿主负责确定可公开字段，不能靠整点限制阻止有权者主动泄露信息。内存工具同步完成，无后台命令、租约和持久化。接长工具前须由原执行者按[停止与回收](13-audit.md)核清责任。R40–44 另验真实身份、根和历史截点、批准与撤权、资源释放和重启，当前版本号不承担跨会话鉴权。
