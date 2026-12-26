# HR10 · 迟到的表单应该记到哪里

[现状](../../baseline/harness/note-target.md) · [N1–N5](../../proposals/note-target.md) · [关联的结案核实](settlement-recheck.md)

设计未通过。作者 Codex 先自评，D1 由 design_a51、design_b51，D2 由 design_a53、design_b53 各自核对整卷。两版均缺 DeepSeek、Kimi，[外送限制](../hosting/private-state.md)仍在。尚未修改正式服务。

## 证据与处置

- 原入口只携带正文。旧路径实测 A 的迟到备注写给 B，虽未结案却占用了 B 的唯一备注位置。D1 固定原批准、中断、物理来源、请求号和原文。宿主重开后可读回，授权回调决定本次能否查或写。两种策略各八测和示例，误引上层报 E0432，四个变异被检出。
- 撤回 D1 作者通过。接受 A1、B1，签发时限制根会话仍不足够。重开时标记和本地记录完全相同，换入含祖先的合法分支，D1 库返回 Available 并实际写到第 6 条。接受 B2，当前有待核实项不能证明原操作仍未决。D2 的 N5 在核权后排除分支，示例只报告原决策和备注位置。
- D2 的 124 项包含 D1 原始 99 项及修订的 25 项。原场景查询与写入均返回 Stale，日志未变，恢复原件后仍可用。两套各九测和示例，反转新判断命中断言，误引上层仍拒绝。采纳 A2，分别记 LLVM LF/LH 116/113、DA 115 个位置命中 113，未覆盖两个异常返回。新文件最高 CRAP 约 7.1。作者和 A、B 均限受信进程内根会话设计通过。

## 交接

- L1 采纳 A3。APP-02 必须区分查证与接管、同绑定换人和撤权。不能让只读者打开写者或从备注推断结果。旧表单占用句柄，服务须限量并负责释放。重启、失联、写入中断及端侧体验未验。
- L2 两位 D2 评审均指出异祖先时执行凭据可能误用。转 HR11 独立复现，汇合 HR04 前核对根和分支上合法签发、重查和结案。备注与结案各有权威，不能互代。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
0d22ae7f6e61853180dad3cf47b9e8a7885c5fa6bf436d63ebe5da96c7ddbbb9 HR10-D1/request.txt
f442e9b8578e40d04d81ff3105ec8550a41be2ed756640b0eee8287905448395 HR10-D1/self.md
1c408c3b31ce27ceb63ce31e39f0d16fa91a6f0f919c80c500f0007418c68438 HR10-D1/design-a.md
21996fc4846777c192c4b693c06e8249444c07431d47df00f0ffdd1c64460ebf HR10-D1/design-b.md
56f5ef9fe731b2003f4a9943049d2e9de39c56d462a9f32f7d513ccd6289c54a HR10-D2/request.txt
79ac3497aa1239145bd06dfa89e55264fea810e1afe48cddb4c17a82fd54a420 HR10-D2/inputs.txt
f58d55ab053bd28cd725ce6270899af3e6cfc40e5da7ed0bb805c5bcf3c192ab HR10-D2/self.md
ebd6b11abb6e3010aac65b3f6819155a55819d9687eaeb168d8344df6f87bf58 HR10-D2/design-a.md
96a9f9a7e1773a82dff2669e1c24ad278bedfd8289949cf44ca7862baaf17842 HR10-D2/design-b.md
```
