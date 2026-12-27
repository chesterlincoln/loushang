# H05 · 重命名会话

[上游与差距](../../baseline/harness/naming.md) · [公开契约](../../proposals/session-naming.md) · [评审](../../reviews/harness/naming.md) · [会话选择](07-discovery.md)

从 `cargo run --example session_name` 开始。先经获准的宿主核对本次绑定和控制权。对已有的空闲写者调用 `Session::rename(op, revision, name)`。revision 来自所选摘要或同版快照。op 在该会话内跨所有动作唯一，按 UTF-8 计 1–256 字节，应由宿主分配并保存。使用者可重复标题，标题不参与定位。名称去除首尾空白后限定 1–256 个 Unicode 标量，不得含控制字符或行、段分隔符。

1. 先核对写权，失效时按[提交保护](05-writer.md)停止。合法参数先查旧操作，原修订和规范标题完全相同时返回旧序号，不覆盖后续名称。不同内容为 Conflict。合法重取在会话运行时也可用，绝不发出执行许可。
2. 对新操作，已知容量耗尽优先报 Capacity。非空闲报 State，空闲但修订变化报 Stale，重新展示后再决定新操作。实际编码达到字节限额也报 Capacity。不能为改名使用执行收尾的预留。
3. 新记录与其他动作一同持久化。无法确认的保存需重新打开已核实来源，按原编号比对完整操作，示例给出了核对方法。原名和新名保存在同一历史，访问、导出及删除时均须按敏感内容处理。摘要按同一重演版本投影最后一次标题，旧摘要不能继续预览新版本。
4. 只要有 Rename 就写格式 3，允许 Note 与 Settled，拒绝混入旧 Resolve。没有改名仍使用[原格式](06-settlement.md)。旧程序拒绝格式 3。公开 Action 增加变体，穷尽匹配的宿主须添加独立处理。AppHost 历史行使用 title 类型，终端和 Web 转义显示，不作用户输入。治理层模型历史仅取成对的成功问答。

运行 `cargo test --test session_name --test session --test apphost`。改名没有新增跨端写入口。P07 仍须检验控制权和提交编号，P08 仍须从界面提交并回读。

## R20 · 断线后查询一次改名

[设计与边界](../../proposals/r20.md) · [公开用例](../../../tests/rename_lookup.rs) · [独立程序](../../../examples/rename_lookup.rs) · [评审](../../reviews/system/launch.md)

运行 `cargo run --frozen --example rename_lookup`，或从仓库根执行 `sh scripts/check-rename.sh` 验证独立使用。示例创建私有临时来源，模拟第一次改名后断开，第二个写者又改了标题。只在程序本地显示原序号和现名。

1. 受信宿主按[查找会话](38-discovery.md)核对原登记、租约、选择与权限。先确认有权检查完整历史。展示标题的权限不足以查询原动作。保留原请求的完整绑定、操作号、原选修订和名称。不同来源可能连绑定也相同。
2. 从重新核过的 `SessionDirectory` 选取摘要并 `preview`。在同一快照上查 `snapshot.rename_sequence(&original, op, expected, name)?` 和 `snapshot.title()`。前者只查本会话的操作，后者是该版最后一个名称。借用已验证条目比较动作与参数，不新建索引、不取写锁、不包含分支祖先。Binding、Invalid、Conflict 各表示身份不匹配、参数无效、同号不同动作。
3. 查到原序号只说明该版可见。未查到也不能断言操作失败。同步出错时保留原号核实写者和持久状态，不能换号重发。交付前串行复核原来源、会话版本、目标、代次与披露许可，只传获准字段，转义名称，不向客户端发送内部序号。

文件同步的反例可在隔离测试库用 `cargo test --lib failed_sync_of_title` 核对。此处验证目录同步失败时旧写者仍保留旧标题，新开快照却能查到新动作。实际跨端断线、撤权与恢复仍由 U07、U28 及 J06 验收。
