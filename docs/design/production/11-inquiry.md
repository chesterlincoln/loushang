# 11　从检索命中核实原文与位置

[基准](../../baseline/production/k35-study.md) · [D1–5 契约及预扣表](../../proposals/k35-study.md) · [受管装配](../harness/37-managed.md) · [外部调用](../../../examples/explain.rs) · [评审](../../reviews/system/launch.md)

用户只记得错误片段 `E_ZERO`。受信宿主先核准整个检索范围的扫描与推断，再按真实命中核准可读行段，最后从原件交付路径、行号和偏移。需要确认扫描范围包括未跟踪、忽略和新增的候选，详见[检索](10-search.md)。文件名、行号和遗漏信息也可能敏感。两阶段各自核准接收者、模型、历史、存储与展示，不把本地阅读许可沿用到下一步。

## 受信宿主如何调用

1. 用同一项目登记和停止信号调用 `Project::inquiry("src", &["rs"], &stop, 20 * 1024 * 1024)`。导入 `production::coding::project::{Project, Inquiry}`。最后一项限定本任务按最坏情况预扣的本地正文总字节。元数据、提示、会话、日志和外发另计。不要另开任务补足额度。
2. `task.locate()?` 返回只读 Product。宿主绑定产品 coding.inquiry.v1、当前 revision 和新会话，按表发布 ls、find、grep。Turn 传同一 stop，禁用未批准的历史和记录。核对工具调用、成功观察、报告号和可见页。等本轮结束，释放 Managed、核对 recovery 并归还装配。异常时先检查原记录。
3. `let report = task.accept(&id)?;` 取回这份原件，核对遗漏和分页。只在本次可见且已获准的原候选上调用 `task.preview(file, line..=line)?`。核对内容、整篇摘要与接收者后，按[行段契约](09-reading.md)构造 Window。额外披露须另批。
4. `task.select(&windows, None)?` 在检索表之后加入 read_lines。可用 `Some((&grants, registry))` 追加另批的整读和读别名。以新的绑定、会话与修订重新核整表，不沿用旧 View。单纯停用工具不会移除静态提示中的范围，数据许可收窄时须销毁旧装配，重新核准。禁止写入。
5. 交付前再核主体、根、停止信号、行段与位置，重读原候选并核对整篇摘要。只从原报告的 path 与 locations 渲染。行号按 LF 从 1 计，字节从文件头 0 起。不能以模型复述补足位置。取消时关闭准入，等待在途调用结束，停止转发并释放引用。已存观察仍按原授权管理，撤权不清除日志。

## 内部决策和故障

- I1　[Inquiry](../../../src/production/coding/search/inquiry.rs) 持有同一个 [Search](../../../src/production/coding/search.rs) 和预算。重新创建 Scope 会丢失原候选身份。最近一次成功接收的报告用弱引用关联，宿主持有 Arc，选窗按该报告内的候选对象比对。失去原件或换成新报告后旧对象返回 Conflict。未接收报告及游标在开始装配时作废，装配失败也不恢复。检索命中本身不会扩大行读许可。
- I2　每次独占借用生成只读装配，同时借用 Search 和同一 Scope 派生的 Study。为跨线程移动受管任务，Search 用互斥锁保护唯一页状态。同步检索及翻页串行，锁不跨异步等待，中毒停止使用并报 Io 或 unavailable。预算仍归独占任务。未增加第二个执行循环、文件缓存或后台写者。检索提示先生成固定说明，下一行原样输出范围。混合表另附行段说明和清单，读取须有已核准的工具结果。
- I3　按 D4 先限数量再计算预扣，余额不足时不扣，成功预扣后失败不退。工具返回 read_limit 或原搜索、行读错误，宿主余额可查 remaining。整读另含一个探测字节。混合表拒绝可写项、同路径整读、别名重名和超过 128 项，perform 一律拒绝。旧票、过期内容和越界行段分别按 version、stale、range 处理。重读失败则停止交付，按权限重新定位。
- I4　[合成宿主](../../../examples/explain/local.rs) 只接受固定任务的单次调用及对应成功观察，按调用键核对，额外验证可见页和两次故意错报的行号。真实宿主需独立维护绑定、每笔请求和披露凭据。此入口仅适用于同一受信主体控制的静态只读装配。旧入口和持久格式不变。

## 运行与边界

在 Linux 仓库根执行 `cargo run -p loushang --example explain`，输出如下。

```text
src/bill.rs 第 2 行，字节 8
字节偏移从 0 起算
```

加 `-- --no-store` 在打开第二个写者前拒绝存储，或加 `-- --revoke` 在行段入账后撤权。两者返回 1，标准输出为空。示例只读写自建合成项目和临时日志，不访问外部服务。

运行 [独立消费脚本](../../../scripts/check-coding-inquiry.sh) 使用 `sh scripts/check-coding-inquiry.sh`。需要 Linux、Rust 2024、离线 Cargo 缓存、Python 3.11 以上与 /dev/full。默认临时构建，指定绝对路径 CARGO_TARGET_DIR 时必须独占。KS-L1 见[组合契约](../../../tests/coding_inquiry.rs)及[实际发布、旧视图、取消和重开](../../../tests/coding_inquiry/managed.rs)。KS-L2 在 Hosting 改变文件读取上限或增加写入前由 Coding 重算。KS-L3 真实模型、持久恢复、四端披露及跨任务配额仍由应用宿主另验。
