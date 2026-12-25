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

## 实现自评

Codex 先验收本机 HTTP。口令只在 fragment 绑定一次，Web 与 GUI 无原生特权命令，未知字段、错误 Host、Origin、令牌、旧答复、超限输入均已实测。单元验证绑定超时、会话过期和重复兑换，关闭由宿主等待。定向 Clippy 及 desktop 构建通过。最大日志的首次读取和同步快照可能占用工作线程，本机单用户范围需继续关注。页面实测另送，Web 首遍脚本把终端第二行拼入 URL，已改为仅读首行。

## U02-wire 送审清单（SHA-256）

```text
ea7c31fc71ee13f87a6d2b09ac05a64f36021d8e114b78815c3291d581365015  /tmp/ls-review-wire
```

## U02-access 送审清单（SHA-256）

```text
df2ce205f1e4779617588534e11b5a95f2f56004563545300fdbfaa65d5c6c56  /tmp/ls-review-access
```

access 的 DeepSeek 担心慢 RPC 拖延撤权，Kimi 同样建议分开。Codex 将 RPC 与令牌锁分离，移入阻塞线程池，重复并发拒绝排队，过期前后检查并拒绝交付过期结果。新增占用 RPC 时到期并停止待批任务的真实宿主测试。wire 的 DeepSeek 要求覆盖过期和互用，已有边界测试另送，补重复头、绑定与 RPC 凭据混用和所有拒绝体精确等于空对象。两项单测、真实 HTTP 脚本及 Clippy 通过。

桌面与应用映射自评。GTK 新建短期上下文，不开放原生桥，显式拒绝外部导航、下载和权限。Chrome 与桌面已走通实际任务。桌面 Xvfb 首次截图空白，独立显示改用软件渲染后显示正常。服务端仅向 本机界面提供明确绑定内的数据，无任意路径命令。

## U02-dto 送审清单（SHA-256）

```text
da96719315546823c3a5e073c20b823730b4ea2e33091faee7a7f584cf82365e  /tmp/ls-review-dto
```

## U02-lock 送审清单（SHA-256）

```text
944fec3fbec110682392b73a80a5b39b84d891d671958c208f3ef83282a7efdb  /tmp/ls-review-lock
```

wire 的 Kimi 确认外层约束，建议补重复头、时间和满载测试。已覆盖前两者，16 个慢连接的压力观察后续补。Codex 页面与验收自评。实测两端，修正预览重复、滚动跟随、回执不明残留输入。Chrome 在丢弃实际成功响应后只追读三条任务。桌面强退后无旧审批，复测成功。自动化结果还要对照关键截图，虚拟显示不代表物理显卡。复跑均通过。见[证据](../../acceptance/surfaces.md)。

## U02-render 送审清单（SHA-256）

```text
9491424f198dbb23d249e1a948012281fc52cf06f20ee8b66ca08ac432e01ea1  /tmp/ls-review-render
```

## U02-refresh 送审清单（SHA-256）

```text
15778a3053d1ce4b7a68bad3c875fabe6fd2f585ea599867d74da525292bab90  /tmp/ls-review-refresh
```

lock 的两方认为仅手工占用互斥锁不能证明慢请求回收。采纳。真实待批时在 spawn_blocking 读取真实投影，暂停交付，推进到期，等到 Idle 并通过宿主直接提交旧序号，收到 Stale。释放慢读取后确认返回 403 空对象，原始输入仍在，未产生执行结果。DeepSeek 建议重试取消，核对 cancel 只能因已关闭、写者失权或状态锁损坏失败，这些条件无法通过重试修复，改为显式提示重开，保持拒绝状态。两项单测、Clippy 和准入脚本复跑通过。

## U02-lock2 送审清单（SHA-256）

```text
6aff25593a9a782ccf6a913e2eebea0ac483678590ba4fd4e6dd0ef3ab03c7e8  /tmp/ls-review-lock2
```

dto 两方通过。保留对异常 DTO、拒绝重定向和故障数据的后续覆盖。当前桌面验证覆盖真实主窗口和正常导航，外部导航有代码限制，未逐一构造实机下载与跨站跳转。

## U02-website 送审清单（SHA-256）

```text
4f09898e6870231c49202d510dfff5dc7b37573fecaa1b0a7c4e4df447f648ee  /tmp/ls-review-website
```

## U02-journey 送审清单（SHA-256）

```text
20cd45d991caf06b4d88dae220e8e6b8e69b5d4c2897249141e73cb2b597bdd0  /tmp/ls-review-journey
```

refresh 和 render 的 Kimi 确认可进入下一阶段，DeepSeek 提出节选未含初始化、动作门禁，以及空预览、焦点、丢失核实回执覆盖。初始化和门禁实际存在，补发相应片段。采纳空预览禁用、窄屏收到提案时关闭详情、预览聚焦和读屏提示。Chrome 340px 主动打开详情后确认焦点转移，取消、双击和重开复跑通过。核实状态通过应用宿主测试补重启后重复说明拒绝与唯一记录；没有向图形端注入成功状态。

## U02-focus 送审清单（SHA-256）

```text
9cbb2f1457243266349028c4a4521e8c2c40b9f1344513535f4667ee0c75af00  /tmp/ls-review-focus
```

lock2 两方确认慢读在途授权失效、空响应且无副作用。focus 中 DeepSeek 已认可焦点和预览，询问 follow 来源、取消授权和核实重开。web/app.mjs 中有 let follow = true，controls 设置 cancel.disabled = !s.stop，tests/apphost.rs 第 17 行断言观察者取消被拒。启动和焦点实测无异常。丢失回执的实机故障注入用 send，resolve 的持久效果经主机测试独立确认，未声称实际丢弃 resolve 的网络包。

focus 的 Kimi 同样质疑 follow 未声明。该节选在 function info 前截断，未展示文件第 56 行已声明的 let follow = true。正式 Web 在页面异常时现会直接判定失败，复跑没有异常。journey 与 website 的 DeepSeek 认可使用流程。Kimi 要求逐图核实和更小窗口实操。采纳，见验收记录。桌面测试增加窗口几何断言与操作超时，Chrome 检查 340×650、320×520 与 130% 缩放下的焦点和批准。

## U02-screenproof 送审清单（SHA-256）

```text
0b752123b3635d07f55cce1d401167f35d33eecc619e2a119d55d3c5d82cd13f  /tmp/ls-review-screenproof
```

Codex 实际查看桌面 16 个状态与浏览器关键截图。首次缩放截图与原图相同，脚本由固定等待改为等待代表侧栏的像素变化及还原，再跑全程，确认缩放后 301 像素宽。两个桌面实例均在不同临时项目独立复跑通过，状态与截图见验收记录。

## U02-deskproof 送审清单（SHA-256）

```text
430ac066b2526913a268396a879f3a5bc37eda8fe59cb24fbec773d250eabe2d  /tmp/ls-review-deskproof
```

screenproof 和 deskproof 均由 DeepSeek、Kimi 独立复核，确认 follow 声明、取消失权、窄屏回归和桌面核图依据。Codex 对照两份报告与实际截图，关闭阻断。桌面截图来自本地 desktop 构建 44fa7b1a7b524273b8016dea1531c44ce354b08c5f66474cbf6ef10a32188734，清洁安装另见[汇总](../../acceptance/README.md)。视觉评审由 Codex 直接查看截图，两方取得代码、步骤和逐图核对结论，未直接查看二进制图片。自动化像素定位依赖环境，物理屏、读屏器及跨桌面主题适配留待后续。U02 两轮完成。
