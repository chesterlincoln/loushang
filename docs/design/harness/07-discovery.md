# H04 · 找回一个本机来源中的会话

[调用契约](../../proposals/session-discovery.md) · [依据](../../baseline/harness/discovery.md) · [评审](../../reviews/harness/discovery.md) · [运行示例](../../../examples/session_picker.rs)

用 `cargo run --example session_picker` 在临时私有目录演练。只向受信宿主提供这个 API。选定整个目录前核对访问权限。按已授权工作区和产品过滤，对标题、模型和正文做转义再展示。SessionSummary 本身包含敏感绑定和原状态，不能直接当作应用服务响应。

- `SessionDirectory::scan(path)` 要求本机绝对私有目录。根路径及中间路径禁止链接和 ..。枚举上限 4096 个目录项，超限整次拒绝。为当前扫描保留一个目录句柄，按 ASCII 排序的候选标识通过 ids() 借用。并发增删时不保证原子目录快照。若已知完整绑定且不必列举，直接使用 [inspect](03-inspection.md)。
- 示例在第一批八个 ID 中选取，后续按 chunks(8) 翻页。过滤在逐项 summary 后执行，空页不表示没有其他结果。逐个释放摘要和预览，避免同时持有多份原文。summary 和 preview 都会读取并重演一份完整日志，一份最多 32 MiB 输入，解析内存另计。宿主应限制每页和总预算。
- 每次打开相对已固定的目录描述符进行，前后复核根路径指向同一个私有目录。只读取一次受限字节，按同一输入验证绑定、摘要、版本、身份和重演，并计算原文件指纹。标记只用于区分日志缺失时的初始化中、记录遗失和候选已消失。健康日志无标记仍可读。未使用 procfs。
- Preview 只认本次扫描发出的摘要。有效日志变更、扫描不符和目录更换为 Stale，应刷新并请用户重新选择。名称与绑定不符为 Binding。Busy 表示短暂竞争，可有限次重查。格式错误、损坏、拒绝访问和 I/O 错误应分别保留。内容相同的原子替换在只读操作中等价，不能以此证明仍有写权。含旧人工结案的历史即使 Idle 也只能查看。
- 验证使用 `cargo test --test discovery`。生产读者需要 Linux openat2。测试借助 procfs 短路径创建 socket，独立补验另以无 procfs 的只读挂载执行扫描。模型调用、接管与清理均不属于此入口。
