# HM03 · 保存每次准备，只追加新内容

[任务与依据](../baseline/harness/input-archive.md) · [投影](../design/harness/18-model-input.md) · [评审](../reviews/harness/input-archive.md)

用户提交了一张截图。前两次尝试共用同一段历史和图片，第三次采样又有新工具结果。受信宿主要在另一个进程中，从已知来源和确认位置，分别核对三次准备。不能用今天的工具输出替换原来的输出。

## 公开接口

新增 harness::model_input::archive，使用现有 Projection。Archive 独占一条线性历史。调用方独立保存原来源 source 和可信检查点，不从待核实字节推断它们。source 为宿主分配的非零 [u8; 32]，每个来源和分支唯一。每次采样的 site 也是非零 [u8; 32]，由宿主绑定采样位置、路由和权限版本。两者均为私有引用，不自证权限。撤权后不得从旧记录重新打开能力。分支用新来源重新归档获准内容，没有隐式继承。

- Archive::new(source) -> Result<Self, Error> 建空路径。checkpoint(&self) -> Checkpoint 返回当前位置。Checkpoint 实现 Clone、Copy、Debug、PartialEq、Eq，公开字段 count: u32 和 seal: [u8; 32]。count 为已有批数，seal 同时约束来源、有序前缀及版本。空路径也按来源区分。
- append(&mut self, site, input: &Projection) -> Result<Checkpoint, Error> 在内存中追加一次准备，返回新位置。一个调用号只属于一个 site。首次尝试为 1，重试须紧接上一尝试、调用号和 site 不变、编号加一、逻辑输入字节相同。重试允许准备内容不同。新调用使用全新 site 和调用号。重复提交返回 Sequence，不猜测是否曾经发送。任何错误后原状态保持不变。
- batch(&self, at: Checkpoint) -> Result<&[u8], Error> 给出该位置最后一批的完整增量字节。取第一批至目标批逐一交给私有保管者。为便于重启后顺序访问，position(&self, count: u32) -> Option<Checkpoint> 可查询零到当前的前缀。不可把本地查询结果替代外部可信位置。
- Archive::restore(source, expected: Checkpoint, batches: impl IntoIterator<Item = &'a [u8]>) -> Result<Self, Error> 从空重建，恰好消费 expected.count 批并检查没有多余批。少一批、截断、篡改、乱序、重复、错来源、同源旁支混入或未知版本均失败。不返回部分结果。允许凭独立可信旧位置及其精确前缀核对旧历史，不自动判断它是否最新。宿主负责防止回滚。
- read(&self, at: Checkpoint) -> Result<Snapshot, Error> 独立取回该次准备。snapshot.site() -> [u8; 32]，snapshot.input() -> &Projection。两份字节、摘要、调用号和尝试编号都与原输入相同。batch 和 read 要求非空且完整位置匹配，不能用旁支同序号替换。
- Archive、Snapshot、Checkpoint 和错误的 Debug 不含来源、site、正文、调用号或摘要。Error 实现标准错误接口、Debug、Copy、PartialEq、Eq，非穷尽。零 source 或 site 为 Identity，活跃追加的顺序或重试不符为 Sequence，读取位置错误为 Position，重建证据不符为 Corrupt，容量超限为 Limit。多处错误不承诺顺序。失败不得自动重试发送或落盘。

## 资源与兼容性

每条路径上限 4096 批、累计编码 256 MiB、累计解码量 2 GiB（每次两份字节之和含重复）。单批最多 68 MiB，内部单条内容记录最多 64 KiB，根只保留两份固定大小引用及本次身份。空来源与任一空批均不可作为有效输入。单路字节仍受 HM02 的 32 MiB 约束。上限用于受信宿主控制资源，调用方仍要限制输入缓存、同时打开的路径和阻塞时间。同步操作不支持中途抢占。

同一路径内以有界块和固定扇出的索引复用稳定前缀。普通文本增长时允许重写末尾未满块。大字符串独立切分，完全相同的长字符串在逻辑和准备两侧复用，不能按每次尝试重复存整幅图片。编码后的字节不同可能需要重存，尤其是模板改写、重排和转义差异。拒绝对任意差异作线性保证。验收至少包括超过 1 MiB 的同一张图在两侧和连续 16 次追加后总存储小于首次原始编码图片长度的两倍，同输入重试批小于 1 KiB，完整重建及逆序读取。额外测量持续追加不同文本的实际增长。只核对同版 Rust 编解码。未知必需版本拒绝，不支持 Python 和旧版数据导入。

这里只交付进程内编码与重建。正式存储须在独占写者下把批次和可信确认分别持久化，逐次检查回读与位置再放行。写入或确认失败时弃用内存候选，按原可信存储核实，禁止连接新尾。缺终局只能保留未知。当前示例用受控内存模拟，不产生发送许可、审批、终局或权限。
