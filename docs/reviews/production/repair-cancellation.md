# CP07 · 取消与最后一次签收

[现状](../../baseline/production/repair-cancellation.md) · [候选 RC1–5](../../proposals/repair-cancellation.md) · [写后证据归属](repair-binding.md)

2026-12-26 UTC。**D1、D2 整轮均未通过**。作者 repair_binding。DeepSeek 和 Kimi 两轮均因外送审批限制未送。未开始正式实施，C-04、正式路径的 F08 和真实接管继续开放。

## D1　两个关键时点缺证

主卷 161 项及附卷 50 项。CP06-D2 旧桥接实测在开始前取消仍发一次许可，写出后取消仍发第三次许可，审批后取消仍移交，异常退出 2 后仍有写入。受限原型在两种配置各 15 项及 3 项补验通过，另测一次批准落盘后发生漂移。在此范围作者初评通过。独立 Codex design_a79 和 design_b79 均否决，采纳两项阻断。第 12 条批准后取消不能证明第 13 条成功复测已记录、第 14 条尚未签收时会停止。等待中断和已收到执行证据但结果落账失败时，保管责任也缺少直接验证。原样本不足以支持完整结论。

## D2　复验收尾、放弃等待和拒写

主卷 152 项及附卷 103 项，含 D1 原件对应表。作者与新委派的 design_a82、design_b82 在单一受信宿主、同进程保管、固定小文件和固定比较器的条件下通过。复用未变桥接代码，两配置各七个增量用例。两次退出为 1、0，实际发布事实与检查结果保留。

- 第 13 条复测结果之后取消，任务中断，重开 Idle 且 Incomplete。第 14 条成功结束后才取消则仍为 Verified。定向删除最后一次取样会导致前者误签，断言已检出。不能推断取消和写入形成原子操作。
- 丢弃等待中的任务后保留 Waiting，经原句柄取回原结果。写出中断但无证据时仍冻结。私有目录 0500 在发布前拒写，保留 Published 与 Checked，非空职责拒绝复用。保管对象以外的重开不能认领旧执行权。
- 共三个定向变异被检出。合并行号命中为 304/316 和 78/97，最高 CRAP 9.0109。等待变异在断言处提前结束，未证明该负例资源回收。复跑前核实隔离与清理。未见真实远端失联、已发布但同步不明、进程死亡后的凭据保管或强制撤权证据。

采用两方限定。开放用户脚本或插件前，须在复制内容前约束大小，核实检查器身份及退出码来源。普通解释器退出 1 不能直接证明业务断言失败。原型只包含消费程序输出，无正式 UI、发行制品或真实任务验收。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
b042a53a3e8c42556776419190a8ce0e3c22fd3b1008c5345aa214a9dfb08f69 CP07-D1/request.txt
fb63fd7869f67c9fd79afb1d3f8238cf86b91001622c5b0141fc371076d6f703 CP07-D1/ranges.txt
d6641f390c7fe3ccaebf8c05394ef6225128e590e028ed075368b9712d815dbc CP07-D1/dependencies.txt
ac0f72da3157a2c0ac1e9bca6480c5e5283582ab448932c75007c9ff0b77be91 CP07-D1/self.md
9c8c9b572b27e96d63eb2af265d92f78ffe122727048264987dd2be0fc300eff CP07-D1/design-a.md
5eb661105c04de676e95daf27e931dcbbf3bf18c16f66dee743ffed98a73c6c3 CP07-D1/design-b.md
e1deb130a1509d77278afad771adb24f470e44b91cd25f3d43d936b842b97def CP07-D2/request.txt
573e85a706e43288e845b205bc56b6c0d9734bd90e999b0cb460e25f9e20ff3f CP07-D2/ranges.txt
14b31bb55dcd7fff798a1630d18efe58c8a9ce09b1411d96e177bb91b9541580 CP07-D2/dependencies.txt
3e9ef2014b5755fe06a546af61c4c5a4a1a8f12616af770f0b4b6ca1f02aca16 CP07-D2/self.md
1a4324ead6b4ebe308c29c0479b940d7241b74f43ef8e321729623658fdac11d CP07-D2/design-a.md
8e1fd961f9f2211401c0755a06a87f05f7e5394aefb86dcf83af69e03bbe9e47 CP07-D2/design-b.md
```
