# HM05 · 从主任务到每次传输前的确认

本次核对 zhnt/loushang 工作树 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。仅依据 docs/internals/architecture/harness 下的两份原始设计。

- session-model-call-closure-boundary.md 第 140–176、185–186、225–247、282–285 行。主任务和工具后续 MC-01、02 每次采样都重新捕获当前位置、用途和装配依据。模型适配器负责最终载荷。同一逻辑调用的内部尝试共用调用身份，模型传输前必须先有本次输入的持久记录。取消和截止在回调后再核。释放装配资源之前须等待受控提交和执行结束。
- model-input-persistence-capacity-recovery.md 第 322–363 行。每次准备只有一个含义。结果单独记录，不能回填或凭准备推定成功。未持久记录调用结果时，历史中的结果保持未知。

## 缺口和设计取舍

[HM01](../../design/harness/17-sampling.md) 对主任务提供可信 Sampling。当前 [HM02](../../design/harness/18-model-input.md) 和 [HM03](../../design/harness/19-input-archive.md) 可以还原每次输入，[HM04](../../design/harness/20-input-journal.md) 专门保管这些字节。还需要一个可直接交给 Run::start_recorded 的使用入口，保证记录后才放行。仅由调用者持有 Journal 并在事后写入既不能取得实际载荷，也无法阻止发送。不能把输入副本写入面向客户端的 Action。

AI27 以异步接口调用记录器，取消可能使等待者消失。同步磁盘操作不能绑住 Tokio 执行器。只 spawn_blocking 而没有收尾所有权会留下写入与下一轮采样竞争。阻塞工作须独占原记录器状态，发生中断不得默认从旧位置继续。对并存任务、分支、用途、Profile 与 Mount 的核验仍归受信装配方，不能从公共模型 ID 或产品修订推测其余事实。

本次检验真实 Agent 循环、AI 适配器边界、私有双根与调用者授权协作。宿主对当前来源、采样意图与独立回执的持久保管由显式端口表达，不能把演示内存端口作为产品交付。调用终局登记、生产会话装配、重启关联、队列、收缩、分支、旁问与子任务需在对应入口继续验收。
