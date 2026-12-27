# HR15 · 先核对排队输入，再决定是否恢复

[上游与差距](../../baseline/harness/input-resume.md) · [决策和验收](../../proposals/input-resume.md) · [接管指南](../../design/harness/11-queue.md#核对队列再接管) · [测试](../../../tests/harness_input_resume.rs) · [使用示例](../../../examples/harness_queue.rs)

## 设计与实测

2026-12-27 UTC，在 rust/main 的 186ba9619 上复现。原写者在另一端选定会话后收到一项追加，主日志没有改变。原来的接管成功，旧前缀仍然匹配，任务却先从 Running 变成了 Idle。发现后缀未经核实时，中断已写入。

HR15-D1（51 件）作者先自评，再委派 hr15_d1_a172、hr15_d1_b172、hr15_d1_c172、hr15_d1_d172。五份均通过限定设计。A–D 均为新建且未继承对话的独立评审者，各自静态核对全部原件和全部角色。首次产物检查误将同一文件的两个硬链接当作不同版本，核对文件身份和摘要后执行。首版预览和接管圈复杂度分别为 12、13。共用原文件检查后均降至 9，另用全新目录实测四项、一个示例及退役回归。三次变异被对应断言发现。

## 实施与验证

1. 采纳设计 A-1、B1、C1。宿主在队列外核对账号、控制权、真实来源、已确认主历史和队列进度。预览允许后缀但不允许新增操作。精确接管先锁原标记，再核对原历史与批准的完整队列，随后才进入恢复。校验点没有授权能力。保留普通入口和既有格式，不允许失败时自动退回普通入口。真正的宿主分流、异常时保留草稿和跨端恢复仍待验收。
2. 采纳 A-2、B2、C2、D1–2。正式用例补同请求返回原位置且不新增、异意图冲突、另一段历史的有效队列、只读时可预览而写入被拒。普通和严格路径均注入恢复发布后丢失确认，重选只见一次中断，队列原字节不变。主工程 20 个内部用例和 44 个外部用例通过。实际运行 session_resume、harness_queue。独立四模块 SDK 下游复验相同六个接管用例及 harness_queue，不重复计入总数。
3. 采纳 A-3、B3–4、C3。两个目标的示例均在标准输出写满时报告错误并退出 1。原脚本对已解码的文本做字节串断言，两次均报错。保留原件和错误，另核对全部输入、原可执行产物、退出码，重验该故障。计量脚本首次误报 DA 为零，修正正则后重新读取相同样本，LCOV 摘要相同。只计修正结果。
4. 定向 rustfmt 和 Clippy 通过。对两个库文件运行 Dryer、Crapper、Mutator 0.1.0。0.8 阈值未报重复。按 DA 实测 inputs.rs 159/160、resume.rs 162/164。变动函数 CRAP 最高 9。三个定向错误均被指定断言检出，其中一个使用工具生成的比较反转，另两个手工去掉接管或预览校验。未测所有变异。旧 inputs 和 change_inputs 仍为 10 和 12，Harness 在队列演进时复核。未覆盖原创建拒绝的一支、标记读取错误与只读挂载的特定错误码，不将普通权限拒绝等同于挂载测试。
5. 采纳设计 D3 与实施 A1–2、B1–3、C1–3。另按完整库记录逐项核实主工程和独立 SDK 的测试与示例使用同一路径、同摘要的库，三次变异的实际失败都在 harness_input_resume.rs，分别为第 68、68、109 行，实际为 None，预期为 Some(Stale)。构建输入用 Bash 执行 capture.sh 和 downstream.sh。实测有效 UID 1000，复核时为 Bash 5.3.9、Python 3.14.8、rustc 和 Cargo 1.100.1。换环境须重验，权限用例不能用 root 代替。既有 handoff 等覆盖普通入口的回归，已启用队列的宿主以新示例为准，另验重启、换账号、授权变化和原执行者责任。完整视图含原文，应用接入时限制权限、存活期和读取频率。

HR15-I1（59 件）作者先自评，再委派 hr15_i1_a173、hr15_i1_b173、hr15_i1_c173、hr15_i1_d173。新建的四名评审者均未继承对话、未参与本轮开发，分别静态核对相同原件及全部角色。五份均通过本轮实施。采纳 D1、D3、D4，按上面第 1、4、5 项处置。D2 关于同一 inode 上原地修改的建议保留在 Harness 预览复核项。当前用例以更换日志检测过期，原地改动由普通接管用例覆盖。预览复用相同的摘要检查，下次改变检查次序前应单验在原文件追加空白而队列不变时拒绝预览，复核不写入且能释放锁。

结论仅及既有格式和协作写者。这里没有改变低层 open 的标记处理。HR09 的收录、HR14 的正式驱动、异宿主进度持久化与四端验收仍未完成。不能将受理、预览或接管作为模型已收到输入的依据。

## 原件索引

以下相对于 R2 评审归档。manifest.txt 逐件列位置、完整行区间与摘要。request.txt 附同版全文，回执列各自身份、时间、角色判断与范围。对应 tree/src、tree/tests 和 tree/examples 去除 tree 前缀即工程路径。

```text
0c56b24cd86673c97e92934493465d50a224c60554d95d01ee4b98d551f05863  HR15-D1/request.txt
3a07070b1d8d582cfa497c33ff1ba39a5849d2c87f5036ea25d7d1e1c69e1754  HR15-D1/manifest.txt
4aa33d8195be92a78a59a931d6bb44ead40d88c5fcff3cf840f65e58056863f0  HR15-D1/self.md
f73c36176783097aa1fde50c8b7ea300b8ace62e1d37f9369120023578f25c9b  HR15-D1/design-a.md
635f1c17009176d7e0f5f71222e3778742adc7ede8d1d58c65e2de2c3be9242e  HR15-D1/design-b.md
0f82869b90aa703a29dc969e33f39e27208183ef6bbc795c11451ef4afa298e6  HR15-D1/design-c.md
5051d1353d7ba29cc21b53c9164509a7c5e70ae59753a378fc2f6c37a16dcbbc  HR15-D1/design-d.md
ea0dd9bb9679d907a6e0ed8c4bc5350f94d01c7f9b57b9d359b5ebdea21a277e  HR15-I1/request.txt
92dc2a5845019df332efe7b4207cf8db2350ab69df8bd5714015c9b072d5d596  HR15-I1/manifest.txt
2d365f9d408cfe4a0b7b1ec63e97e9b4b533d622d84bc86cb614185834c219ad  HR15-I1/self.md
e14c2dfe3bfe51d181ab5e415413ff16a67640d8173caf07422d9649f5770a21  HR15-I1/implementation-a.md
9031bc9c5789176d5cd7f5acb70583dc673a9ced70f4ee23a89e5bf86020becc  HR15-I1/implementation-b.md
a952afb085566306c3ed87c338d1e2c19ae715b81c8f2f87f4a0a669c06c5e38  HR15-I1/implementation-c.md
5a466597ace63bb14850f26d1f3f494a8674e5a68d4182f1994d8ad66a7ebcf5  HR15-I1/implementation-d.md
```
