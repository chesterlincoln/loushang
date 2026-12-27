# AP05 · 核对一项工作的交付依据

[现状](../../baseline/apphost/result-status.md) · [读取契约 D1–D5](../../proposals/result-status.md) · [公开接口](../../../src/result_status.rs) · [示例](../../../examples/result_status.rs) · [契约测试](../../../tests/result_status.rs)

一项分析已经完成。今天材料换了版本，还能沿用上次的交付确认吗？受信宿主可用 `loushang::result_status` 分别读取历史进展、当前材料和产品结论。入口仅供本地核对已受理的双步骤、单产物工作。

## I1　接入与试跑

下游 Rust 2024 工程声明 `loushang = { path = "../loushang-rust" }`，路径指向检出目录。无需另开 feature。宿主持有唯一账本、该工作当前末尾回执和启用控制时绑定的 `Evidence`。原读取器实现 [Reader](../../../src/harnesswork/attempts.rs) 以及查询端口 `result_status::Product`。后者只负责按完整工作身份回查确认，不发控制、不触发操作。

```rust
use loushang::result_status::{Delivery, activity, read};

let session = activity(&view);
let snapshot = read(&ledger, &head, &source)?;
let confirmed = snapshot.delivery == Delivery::Confirmed;
```

`view` 是当前会话的 [AppHost 视图](01-service.md)。没有会话可省略第一项读取。调用方保留会话身份，单看阶段与记录游标无法关联工作、解除未决冻结或续跑。没有权威工作回执时跳过工作查询。两项读数各有取样时间。模块单独导出，使只需要会话服务的[独立调用方](../02-layers.md)继续沿用原依赖集合。未扩展会话字段、传输协议和客户端。

在仓库根目录用已缓存的依赖运行以下命令。默认 `solo` 在一个会话交接两次。`split` 在两个会话各用位置 1。改变来源配置时查询代码不变。

```sh
cargo run --frozen --example result_status
ORIGINS=split cargo test --frozen --test result_status
```

示例先显示产品确认，随后在相同工作末尾重读，提示材料已变、需要重查。其[演示产品](../../../examples/result_status/desk.rs)用真实内存账本产生工作记录，用固定的本地数据模拟来源、产品门槛和确认。它只接受预设输入，单线程在两次查询之间换版，不能接收外部回执或充当生产核验器。

## I2　怎样看结果

1. 用 [View::replay](../../../src/harnesswork/view.rs) 对照从受理到当前末尾的完整历史。`execution` 记录末次意图或报告。`state` 保留控制阶段和派发信息。仅 `Terminal(Completed)` 表示工作历史完成。未封账的通过、取消后的迟到报告和被拒的检查各自保留原义。
2. [Ledger::inspect](../../../src/harnesswork/ledger/attempts.rs) 重查所有登记报告。若末次是产出或检查，再核对产物及环境代次。`Current` 允许检查结论为拒绝。`ReportsOnly` 表示末次失败或停止，`NoLatestReport` 表示没有末次报告，两者都未查当前产物。换代显示 `Outdated`。关联冲突或取证失败显示 `Unknown` 并保留原因。
3. 只在历史完成、末次独立检查通过、材料仍为当前版本时查询产品。其他情形均为 `Withheld`。原产品核对其保管的交付记录、受理绑定、目标与方法修订、全部门槛、适用性和授权，禁止按查询参数生成证明。返回的封账回执、检查报告回执和受检版本全部相符才显示 `Confirmed`，仅限本次取样。无有效确认显示 `Absent`，回执或产物不符显示 `Mismatch`，查不清显示 `Unclear(issue)`。任何读数都不能用于授权。

## I3　失败与释放

- 宿主先核实操作者有权查看产品、工作区、工作和全部来源，禁止外部请求选择账本或原库。保持稳定账本和同一不可变的原库、产品截点。读取器不可重入写者、改绑、复用版本标识、持锁等待 I/O 或 panic。接口无法强制这些条件，缺一项就应拒绝读取。未启用控制且尚无尝试时没有绑定可验，只能得到空进展，不能确认交付。
- 工作未知、历史不全、旧末尾、错库或错绑定时 `read` 整次返回原 SDK 错误。重新检查授权和来源，历史已推进则重取末尾。报告或确认无法核实时按 [D4](../../proposals/result-status.md) 区分缺失、拒绝、损坏、待核实、不支持、忙碌和超时。只对可恢复原因有限重查，不重放执行、不沿用缓存成功。操作者失去权限时停止展示全部结果。
- 同步只读，每次最多回放 16903 条记录、核对 128 份报告、查一次版本和一次确认。宿主另限并发、材料大小和时延。调用前可放弃，无内置中断。返回时重验权限、选择和时效，丢弃迟到样本。只借用账本和读取器，返回值随持有者释放，旧副本不能收回。内部标识、回执与 Debug 禁止外发或直接记日志。
- 只保证同一进程内原账本实例的身份。不承诺重建、跨库、多产物或切端后可沿用。真实产品的截点一致性、撤权、并发与超时恢复、会话运行中投影和各端脱敏显示由服务与客户端接入时另验。
