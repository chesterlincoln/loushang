# Coding · 查阅命中行并扩展上下文

[用户任务](../../baseline/production/k36.md) · [D1–D5 契约及错误](../../proposals/k36.md) · [调用示例](../../../examples/read_lines.rs) · [测试](../../../tests/coding_study.rs)

## I1　选择可披露的原文

用户问为什么金额一直为零。受信宿主先确认主体、登记和[整个本地检索范围](../hosting/05-discovery.md)，包括未跟踪、忽略及新增文件。打开 [Project](07-project.md)，用 `production::coding::study` 的 Scope 保留原检索实例。查找资格与披露资格分别核准。以下假设宿主只接受一处命中。

```rust
let scope = Scope::open(&project, "src", &["rs"])?;
let search = scope.discovery();
let report = search.inspect(Query::Literal("amount("), &stop)?;
if report.has_omissions() { return Err("检索不完整".into()); }
let [file] = report.files() else { return Err("请核对候选".into()); };
let [hit] = file.locations() else { return Err("请核对命中行".into()); };
let lines = hit.line.saturating_sub(1).max(1)..=hit.line;
let part = search.read_lines(file, lines.clone(), &stop)?;
// 在此核准接收者、路径、行号、part.text()、重复披露和存储。
let permit = Window { file, lines, digest: part.digest() };
let mut study = scope.select(&[permit], &stop)?;
```

[Study](../../../src/production/coding/study.rs)借用范围和报告中的候选。每次选择一至八个不同路径，每个路径一个闭区间。行号按 LF 从 1 起，保留原始行尾。不得合并两个区间而顺带披露中间的行。空文件仅可探查 1..=1。选择和每次续读都重核对象及整文版本。模型看到的是本次装配给该路径分配的随机版本号，真实摘要只留本地。

## I2　只发布一次装配

只读片段无需整文工具。若还要看另一份完整文件，绑定前调用一次 `study.with_files(mode, approved, selected, plugins)?`，用返回值替换原装配。沿用[整文任务](08-file-task.md)的许可和审批，禁止选择行段清单里的路径。版本随追加操作更新。表中先列 read_lines，后列实际整文工具及别名，别名不可占用 read_lines。宿主持有完整来源映射，逐项核准，整体限制 128 个名字。

用最终 study.revision()、产品 coding.study.v1、当前会话与已核准模型绑定[受管会话](../harness/37-managed.md)。revision 只标记装配实例，不能替代原始根登记、存储和接收者核验。宿主独立保管执行恢复凭据。发布完整工具表，用同一个取消信号启动，不默认附带历史。只要工具许可变化，重发完整表并废弃旧视图。复位操作不能恢复已被禁止的工具。固定提示仍含相对路径和行段范围。披露资格改变须停止旧绑定、核实在途状态、重选并新建装配。

## I3　解释结果并处理失败

模型复制提示末行 JSON 清单中的 path、version，用 start 和 end 请求闭区间。每次最多 64 行，整份行段回执编码后至多 8192 字节。回执中的 source 为 worktree，range 是实际范围，allowed 是授权上限。空文件的 range 为 null。按[错误表](../../proposals/k36.md)处理 path、range 和 budget。遇到 stale 时停止引用，重新检索、核密和选择。不能猜测路径、由旧坐标推导新位置或退回整文读取。纯观察不能证明发生了修改或检查。批准整文写入后按 files.v1 的实际证据显示 Changed，后续漂移为 Stale，不产生 Verified。

在有限的阻塞工作线程上运行。失权先阻止新操作和披露，在 Interaction::verify 拒绝交付，取消并等待工作返回。释放绑定、报告、范围及项目后核对登记释放。已交付的材料不可撤回。失答先查原会话和原执行事实。审批写入未决时使用原凭据核实，不自行重发。

## I4　复验与成本

仓库根运行 `cargo run --frozen -p loushang --example read_lines`。示例在私有临时目录查找调用，使用本机模型替身纠正路径、读取第 3 行、扩至第 2–3 行再核对 unit.rs。传 `-- --decline` 模拟拒绝发布，返回非零。实际用户内容须另核密、转义和限量。

示例的 bill.rs 为 245810 字节。字面量扫描、宿主核密、选择复核、单行、扩段各整读一次，合计 1229050 字节。后两次交付的正文仅 13 和 32 字节。已知路径与行号时可先用 Query::Path 定位候选，核密和后续步骤不变，实测四次共 983240 字节。若需未知位置，首轮文字扫描仍必需。缓存片段不足以察觉其他行的改动，不能由此省去续读时的整文核验。应分别限制本地调用次数、外发请求和记录预算。

[独立下游](../../../scripts/check-coding-study.sh)用 `sh scripts/check-coding-study.sh` 运行十三项契约及示例。[受管测试](../../../tests/coding_study/managed.rs)核对审批、收窄、工作投影和交付前撤权。[内部测试](../../../src/production/coding/study/tests.rs)用 `cargo test --frozen -p loushang --lib production::coding::study::` 验证摘要和在途取消。K35 的动态查找、真实网络、跨端恢复和各端呈现另验。
