# 会话工具选择

[上游依据](../../baseline/harness/r31.md) · [契约 A1–A3 与后续接线](../../proposals/r31.md) · [D8 评审](../../reviews/system/launch.md) · [实现](../../../src/harness/tools.rs)

R31-A 让受信宿主在一个进程内为每个会话选择候选工具。用户可以保留对某个工具的请求，即使它暂未登记或策略暂时禁止。查询结果能解释哪些工具可用、用户想用哪些、两者相交后实际选中了哪些。

## 在只读资料库中选择工具

每个会话持有一个 `Selection`。产品给出静态默认顺序，宿主核实来源和策略后完整发布登记表。初始登记表为空，所有工具都关闭。

```rust
use loushang::harness::tools::{Change, Error, Registration, Selection};

fn choose() -> Result<(), Error> {
    let mut session = Selection::new(&["read", "write"])?;
    let rows = ["read", "list", "write"].map(|name| Registration {
        name: name.into(),
        source: "library".into(),
        allowed: name != "write",
    });
    let first = session.publish(&session.view(), &rows)?;
    let view = session.edit(&first, Change::Only(&["list", "write"]))?;
    assert_eq!(view.allowed(), ["read", "list"]);
    assert_eq!(view.requested(), ["list", "write"]);
    assert_eq!(view.active(), ["list"]);
    Ok(())
}
```

从**同一个 View** 读三项结果。`registered()` 保留全部登记行，`allowed()` 按登记顺序取策略允许项。`requested()` 通常先取未被手动关闭的默认名，再追加显式开启项，重名保留首次位置。仅选模式只取显式开启项。`active()` 按请求顺序筛出已获准的名字。

展示当前候选时用 `active()`。解释差异时查登记行和 `defaults()`、`only()`、`enabled()`、`disabled()`。例如 write 已请求且有登记，策略拒绝是它未入选的原因。宿主须按查看者权限过滤名称、来源和其他元数据。

## 修改与恢复

宿主确认主体、会话、写权和可修改范围，串行调用 `edit`。工具贡献者、模型和客户端均不持有写者。

| 命令 | 对意图的影响 |
| --- | --- |
| `Enable(name)` | 清除该名的抑制，首次显式开启时追加到末尾 |
| `Disable(name)` | 移除显式开启并记住抑制，撤下工具或同名换来源后仍保留 |
| `Reset(name)` | 清除该名的开关，继承模式下回到默认规则，仅选模式下移出清单 |
| `Only(names)` | 进入仅选模式，按给定顺序替换显式开启项，清除所列名称的抑制，其他抑制保留。空列表关闭全部 |
| `ResetAll` | 清除全部开关，退出仅选模式并恢复本会话的默认档 |

单名操作保持原模式。全量操作要求有权修改完整意图，切勿用过滤过的清单覆盖全部选择。允许预选或抑制尚未登记的名字，重新登记或策略变动时自动重算候选。产品更换默认档须重新绑定。

写者从 `view()` 取快照，提交时传回作决定的那份。每次成功 `publish` 都推进修订，即使表面完全相同也可能更换了实际绑定。重复相同意图不推进修订。显式状态或顺序改变即推进修订，即使候选名未变。

| 错误 | 处理 |
| --- | --- |
| `Stale` | 最先核对快照。旧版本、另一会话和重开的写者都不能覆盖当前选择。重读并让用户重新确认范围 |
| `Invalid` | 名称与受信来源代号须为 1–64 字节 ASCII 字母、数字、下划线或连字符，区分大小写，不修剪 |
| `Duplicate` | 登记名称冲突，核对来源后重新发布完整表 |
| `Limit` | 默认输入、仅选输入、登记表各限 128 项，去重前计数。显式开关合计限 128 项。减量重试，若修订已达 `u64::MAX` 则停止写入 |

失败不会部分提交。校正输入后，原快照仍属当前版本时可直接重试。失答先读现状，不盲目重发。操作同步完成，无外部回调，提交前可以放弃，提交后撤回应发新命令。

## 状态与边界

写者只维护一个不可变状态的当前引用，先验证再整体替换。快照共享该状态，写入按引用身份检查，旧快照仍可读取。修订号从 0 开始，仅供本写者内解释变化。同号无法证明同一快照。释放写者后旧快照无处提交，最后一份引用释放时回收对应数据。宿主须限制保留的快照数。

有序短表按名称线性查找，去重与求交最坏为二次复杂度。请求至多 256 个不同名字，候选至多 128 个，避免维护第二份查询索引。若装配规模增大，应重评容量和查找方式，不能截断全局插件目录。

缺少策略时发布空表或明确拒绝。策略收紧发布失败且旧表已不安全时，宿主须停止新请求并处理撤权。候选不赋予调用权。此模块只保存本地选择，未接入 [Product 与治理执行链](35-tool-consumer.md)，也不写会话日志。实际调用、审批、旧调用失效、在线撤权和持久恢复仍待 R31-B 单独评审。

## 复验

[可运行示例](../../../examples/tool_selection.rs)演示旧视图复位失败后重新确认，最终只启用 read。[契约测试](../../../tests/tool_selection.rs)覆盖两种配置、策略变化、并发冲突、容量和失败重试。内部测试另查修订耗尽与旧快照释放。

```sh
cargo test --frozen --test tool_selection
cargo test --frozen --lib harness::tools::tests
cargo run --frozen --example tool_selection
```

独立验证这个逻辑包时，可在仓库外创建名为 `loushang` 的 Rust 2024 库，无第三方依赖。原路径复制 `src/harness/tools.rs`、`tests/tool_selection.rs` 和 `examples/tool_selection.rs`。在 `src/lib.rs` 写入 `pub mod harness;`，在 `src/harness/mod.rs` 写入 `pub mod tools;`。运行 `cargo generate-lockfile --offline` 后使用相同命令。
