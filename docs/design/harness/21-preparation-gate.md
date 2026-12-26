# HM05 · 模型发送前的持久确认

[基线](../../baseline/harness/preparation-gate.md) · [公开契约](../../proposals/preparation-gate.md) · [记录器](../../../src/harness/model_input/gate.rs) · [评审](../../reviews/harness/preparation-gate.md)

## 给受信宿主的一次调用

运行 `cargo run --frozen --example preparation_gate`。[标题示例](../../../examples/preparation_gate.rs)使用一个专用线程、临时双根、内存授权端口和离线模型。第一次尝试返回暂不可用。AI 准备第二次请求，宿主回读并核对两批和各自的回执。示例的固定 SITE 只适用于这次新会话的一次采样。工具后续另分配身份，参见[库存查询](../../../tests/preparation_gate.rs)。同一次采样内重试沿用调用号，但准备值可能不同。

1. 受信宿主核实原会话、主体和装配，调用 `Source::pair(approved)`。把原 Source 固定在自己的 Authority 中，监督者保管 Permission。取得 `permission.lease()` 返回的单次准入后，才能把任务交给专用线程。没有租约就停止。不要接受客户端、插件或适配器提供的授权端口、租约、目录或记录器。
2. 专用线程同步调用 `Worker::run`。在该作用域内打开原会话和 [Journal](20-input-journal.md)，用 `Gate::new(&worker, lease, journal, authority)` 交出本次写者和租约。以可变借用传给 `Run::start_recorded`，保持 Turn 的 options.recorder 为空。受理重放返回原位置，不绑定或发送。失败后不能改用无记录入口。
3. 在每次 Sampling 处由 Authority 从可信会话读出当前证据并核实位置、主体、完整模型、策略和产品修订。按 Site 保留通过核验的采样及证据。intent 先核权，独立持久保存来源、原位置、采样依据、调用号和尝试号。追加成功后才由 confirm 登记对应回执，核实原意图并决定能否发送。两个回调即使拒绝也应保留已发生的事实。禁止把原始输入写入公开日志、错误、界面或工作事件。
4. 等运行返回后无条件等待 `gate.retire().await`。移交等待被取消时保留门并重新等待。只会有一次取得 Retired。分别检查运行结果、记录故障、原意图和新位置。确认失败仍须核实新批次。没有记录故障也无法推断远端送达。失联时不得重发或重新包装未核实的状态。

## HG1 · 签出、关闭和撤权

[准入模块](../../../src/harness/model_input/gate/admission.rs)把每代读写锁对象作为身份。Source 持有原装配和锁引用，没有准入入口。Permission 另持同一把锁和永久关闭标志。单独配一套相同配置得到另一个域。每次 bind 先核对租约读守卫与原 Source 的锁对象，错域不得读取当前事实。受信宿主须独占选择实际 Authority、写者与传输能力的权力，不对恶意同进程代码提供隔离。

签出先尝试取读锁，再检查关闭标志。撤权首次轮询先永久关闭准入，再等待写锁。已准入作业仍可继续，租约跟随写者直到移交，覆盖 confirm 返回至 AI 选择发送之间的窗口。撤权等待被取消也不会重新开放。需要中止在途工作时另发取消。示例用外部运行时监督单一工作线程，等待 30 秒后请求取消，并继续等撤权和线程退出。同步阻塞或遗忘租约可能使回收一直等待，不能答复已生效或把资源交给下一任。生产宿主还须监测积压、停止接纳、隔离挂起资源和核查原件。

## HG2 · 逐次交叉核验

[采样入口](17-sampling.md)保证当前任务和已提交位置。observe 独立取得实际用途、当前 Profile、创建 Mount 时的 Profile、Mount 及注册。两个 Profile 分开比对，允许已获准的时间差。Mount 和注册必须具有相同的图、运行时和代次。首轮只接收主请求，后续仅允许工具后续。用途须来自原任务，轮次仅用于交叉核对。授权源、观察和 bind 均为有界内存操作。变更已获准的装配要先结束原运行再核权。新用途需要另行定义时序与依据。

首次尝试从 1 开始，重试须保持完整模型和调用号，尝试号连续，归档另核逻辑输入一致性。独立令牌淘汰旧记录器，记录器只弱引用状态。忙时拒绝额外调用，不排队。旧票和并发误用不污染当前操作。受理后的记录错误使本门停止后续绑定。

## HG3 · 等待者消失时

[工作线程](../../../src/harness/model_input/gate/worker.rs)独建 current_thread 运行时，拒绝嵌套已有 Tokio 上下文。绑定和捕获检查线程、运行时和作用域存活，防止同一 Handle 被带到别处或复用旧身份。借用的请求和准备值直接按 [HM02](18-model-input.md) 的限额冻结，避免先复制未检验的大树。扫描和编码不能被抢占。必须限制并发线程与总内存，不能用该线程同时驱动界面和监督者。

门在捕获前预置 Interrupted。阻塞任务独占状态，按 intent、append、confirm 顺序提交，有界投影和守卫随任务移动。只有原等待者收到决定才清除中断或写入具体故障。回调已开始后，取消等待可能仍然留下完整批次。AI 在发送前复查取消和截止。移交等待守卫释放，应用仍要等待运行、工具和外部操作收尾。

## 复验范围

运行 `cargo test --frozen --test preparation_gate --test preparation_interrupt --example preparation_gate`。检查[拒绝、取消与收尾](../../../tests/preparation_interrupt.rs)、[撤权竞争](../../../tests/preparation_interrupt/revocation.rs)、[跨执行器与大准备值](../../../tests/preparation_interrupt/isolation.rs)、[会话排他和不同重试正文](../../../tests/preparation_interrupt/approval.rs)及[跨运行时重开](../../../tests/preparation_interrupt/replay.rs)。24 MiB 用例测离线适配器的实际准备值和独立宿主的并发进展，不承诺延迟上限。

本轮不改变 AI 预检、会话日志、归档或双根的持久格式。示例只保存内存授权，普通失败时在本机受信终端提示临时目录。进程崩溃时临时材料可能丢失。生产授权、持久关联、逻辑终局、重启核实、队列和分支仍须在实际装配中验收。
