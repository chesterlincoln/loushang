# Coding · 按片段查找错误位置

[任务和基准](../../baseline/production/k35.md) · [D1–D5 契约及限制](../../proposals/k35.md) · [调用示例](../../../examples/find_error.rs) · [契约测试](../../../tests/coding_search.rs) · [受管负例](../../../tests/coding_search/managed.rs)

## I1　准备受管检索

只知道 E_ZERO 时，先问清可以查的项目、子树、后缀和接收者。宿主须核准遍历和读取范围，包括未跟踪、被忽略和新出现的文件。还要核准披露路径、结果、记录、检索词、历史和反复试探可能推断出的内容。缺少这种许可时停用内容检索，只有少数已知文件获准时使用[文件任务](08-file-task.md)。

以下使用 `production::coding::project::{Project, Search}`。受信宿主保管原根登记和停止信号，先创建检索，再用它的 revision 绑定会话。

```rust
let project = Project::open(&roots, "定位 E_ZERO")?;
let stop = Cancellation::new();
let mut search = project.search("src", &["rs"], &stop)?;
let binding = Binding {
    session: session_id,
    product: "coding.search.v1".into(),
    workspace: search.revision(),
    model: model.id().to_string(),
};
let writer = Session::open(state, binding.clone())?;
// host 已核对 binding、主体、路由、存储、工具和外发许可
let (mut managed, mut recovery) =
    Managed::bind(writer, &mut search, &mut host, model, &["ls", "find", "grep"])?;
```

按[受管契约](../harness/37-managed.md)发布有序全表并使用最新视图。宿主在每次交付和采样前复核权限。Turn 的停止信号必须克隆自 stop。同步读取应放在有容量的独立工作线程，取消从别的线程发出。已在途的单文件读取可能完成。撤权时先阻止新工作，取消并等运行结束。隐藏工具不会移除静态指令和历史。改变主体、接收者或历史许可要换会话并重建装配。

[项目模块](../../../src/production/coding/project.rs)只处理本地任务及根核验。[Coding](../../../src/production/coding.rs)保留原有公开路径，在产品装配处加入平级的[检索模块](../../../src/production/coding/search.rs)。因此仅依赖 Hosting 的[本地消费工程](../../../scripts/check-project.sh)无需引入模型与治理代码。受管检索不增加旧修复流程和已选文件任务的权限。

## I2　定位与分页

先用 ls 的 `{"term":"src","cursor":""}` 列直接候选，再用 find 的路径子串或 grep 的内容字面量。检索词非空、单行、至多 256 字节，区分大小写。每次新查询都针对整项批准范围，目录参数只筛选展示，不会缩小后面的读取。没有合格文件的目录不会显示。只在内容查询时读正文，返回位置，不附源码。line 按 LF 从 1 计，byte 是从文件头算起的零基字节偏移。

每次扫描仅保留最后一份 [Hosting 报告](../hosting/05-discovery.md)。ls 对文件路径投影出的直接子项排序去重。find 与 grep 共享报告中的路径，逐页跳过已展示项，至多投影 13 项，额外一项只判断有无后页。这样不用为同一长路径的 4096 处匹配各留一份 JSON。每页至多 12 项，受限 ASCII 路径最长 512 字节，行号和偏移各不超过六位。加上固定字段、遗漏种类及两项标识，编码后小于 8192 字节。此限不含历史和下一次模型请求。

- truncated 为真时，保持工具和 term 不变，把 next 原样填入 cursor。只可用一次。续页来自原报告，不代表当前工作树。新扫描开始即清除旧页，失败也不回退。
- incomplete 为真时说明 omissions 中的排除原因。它与截断无关。空表只表示当前观察未命中。越界或登记失效为 denied，子树冲突为 changed，扫描超限为 scan_limit，均无部分结果。其他错误及恢复按 D3。
- 单写者在同步观察内更新分页状态，不跨异步调用持有可变借用。每次调用及返回前核登记与取消。每次新查另核子树，续页不重新读取。重开后报告号和游标失效。

## I3　用受管记录核对原报告

[完整示例](../../../examples/find_error.rs)使用真实的临时文件、受管会话和[本机适配器](../../../examples/find_error/local.rs)。宿主在 committed 回调只保存本次只读任务最后一次成功 Observe 中的 id，模型也引用该 id。收窄视图关闭 grep 后，旧视图和重置均不能恢复它。此处历史和两处本地行读仍有单独授权。

释放 Managed 并确认 recovery 后，用 `search.take_report(id)?` 一次取走原报告，包含还未投递的候选。宿主核对是否遗漏、所选路径及权限，再用 `search.discovery().read_lines(file, n..=n, &stop)?` 重核原候选。示例最后把已提交的 id 与模型引用对照，避免信任模型复述。两次定位核对均不向模型增加行读权限。取报告不等于授权，不能把未投递的候选直接转发。

[内部测试](../../../src/production/coding/search/tests.rs)以同一 [K36](09-reading.md) Scope 的原 Found、已核行段和整篇摘要构造 Window，实际经 select 与 read_lines 工具得到已核准文本。另开同名 Scope 会拒绝原候选。单独使用 Search 的宿主可用原 Discovery 重读，无法据此把 Search 直接装成 Study。若需要从受管检索接入受管行读，从任务开始即用 [Inquiry](11-inquiry.md)，共享来源与读取额度。K35-L2 保留物理目录和大仓边界。

## I4　复验

在有离线缓存的 Linux 仓库根执行 `sh scripts/check-coding-search.sh`。需要 Rust 2024、Python 3.11 以上和 /dev/full。默认在临时目录构建。若指定绝对路径 CARGO_TARGET_DIR，应使用本工程独占缓存，尤其不要与变异工程共享。也可运行 `cargo run -p loushang --example find_error`。正常输出如下。

```text
src/bill.rs 第 2 行
src/unit.rs 第 1 行
内容检索已停用。
已核对原报告。
```

加 `-- --decline` 模拟拒绝发布，退出 1 并提示核对披露许可。示例不接收用户路径，不访问线上服务。真实网络、应用四端和持久恢复须另验。
