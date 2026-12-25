# U02 · Web 与桌面评审

## 设计自评

Codex 从用户核对审批与重新连接推导动作，原型的纯函数避免两个窗口有不同的授权条件。原型拒绝空输入、陈旧决定和忙时重入，示例用公开投影拒绝修改，实跑通过。真正准入和过期必须由宿主执行。预览需和序号一起更新，不让新操作复用双击，长差异、焦点、断线后的可发现性要实机核实。

## U02-D 送审清单（SHA-256）

```text
bea85bd339de315ee954e132f8eeecbc56a7ce63d227d8ad1901b27a7f7fc0f2  docs/proposals/web.md
907872f55668d5d5336540a4bbdf001d4ccf705cd5d14211bbbdae5ca6420edc  web/actions.mjs
e91728e462509dd24e29e1044dd96e468d85ac8326c1aa67c84ea253dc7b1ce0  prototypes/surface/fake.mjs
48822c2bd1d40a42dfff522745637a4f5188c9cadf4f7de93ec179df3b905c7b  prototypes/surface/test.mjs
efaaa3f464d94d815d500499e53d97b662ea1c070d0c5ad5b1f7235963eb3183  prototypes/surface/example.mjs
e0ac4e505d1f74322a2ce72edd460d0433013cc51d9e9ba0605028999124f222  /tmp/u02-d.log
```

DeepSeek 提醒原型未实际跑取消、连续点击和窄屏，质疑待审批时可否停止。Codex 对照服务契约明确停止整轮与拒绝单次的区别，保留两项操作。补交互网页，Chrome 隔离上下文 340px 实测断线、重连、双击拒绝与取消。补充停止中、故障、过期序号的投影测试。HTTP 和正式布局仍须另验。

## U02-D2 送审清单（SHA-256）

```text
fba7e747644d6e67f6a48bab65249a951308b2ba5038f86b350736b7c04833b3  /tmp/ls-review-u2mock
```

D 的 Kimi 找到假服务编号复用，旧答复可命中新提案。D2 的 DeepSeek 要求明确操作身份与收尾时序。Codex 修正原型使用递增编号，验证第 7 项应答无法批准第 8 项。加入独立运行、决定、执行结果和停止阶段，演示 UUID、重连追读、只读历史、Ctrl+Enter 与 Esc，复跑浏览器及断言通过。演示中的 tick 与 fault 只驱动替身，不属于正式协议。

## U02-D3 送审清单（SHA-256）

```text
ef2684101db897d507c8550515056be7f42546cfea31fc0b03b0149826671208  prototypes/surface/fake.mjs
3a9b51a13c5146fafb10e593c195285b84d3dafa3e4442c884d9353940bec7df  prototypes/surface/test.mjs
9c3a116ca832da427f8888aee9644ebb9b8809bcb1e13743dbd1b947473ac0f6  prototypes/surface/example.mjs
907872f55668d5d5336540a4bbdf001d4ccf705cd5d14211bbbdae5ca6420edc  web/actions.mjs
be7940f69c35d465c60f87172d01e858944db3419f972ff0dcb6e3adf459f886  /tmp/u02-d3.log
```

D2 的 Kimi 另指出待核实动作和响应丢失的端到端缺口。采纳并复核。原型补发出后响应丢失、finally 解锁、重连仅 view 追读、核实后恢复及重复 ID 拒绝。实跑第三次重连看到三次生成，未多发。D3 的 DeepSeek 认可所复核的编号、收尾、游标。假服务只模拟尚未写入时取消，实际是否已写以持久结果为准。

## U02-D4 送审清单（SHA-256）

```text
af33d012febe929edb042d56840a258f24e674b21ea784a403b8f6ed94575ee6  /tmp/ls-review-d4
```

D3 的 Kimi 确认编号、收尾与追读通过，D4 两方确认响应丢失后只读恢复和键盘、核实闭环。真实 HTTP、准入、空核实、丢失响应和实际两端另验。Codex 复核浏览器实测记录，设计轮通过。
