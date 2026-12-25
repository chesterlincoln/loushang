# W01 工作区与命令

## 设计自评

Codex 用只读预期文件对照一次替换的前后结果，示例展示失败、变更与通过。Plan 持有原始操作，调用方只读预览。受信宿主选择操作、授权与命令，库不得自行扩大授权。测试验证超范围、不可写、取消和过期计划。2 项测试、示例及定向 Clippy 通过。原型指纹只适用于内存假数据。正式实现需用不可逆内容摘要、路径逐段检查，验证命令只在命名空间中运行，不能在隔离缺失时回退。

## W01-D 送审清单（SHA-256）

```text
625f3a85e5c9099ba618b4f5650a471acf9df65a34718e4c509c6313b3c5de93  docs/proposals/workspace.md
bfe64f3516999601d042c0885d2a00d3ee88adc1d96539621b3c8e15dba44a85  src/hosting/mod.rs
10ab8a060b1db069710888795e96f5c6407d8c3cbbad2d36f9af6d026751c22a  src/hosting/prototype.rs
1beddcec4c4c4935278bfda35dc7ef6f890dd1135f811331459d556aa1cdc0c3  tests/workspace.rs
550cf82076219ae8adc238d459f131bcff0b1fa31f09852f668c75d421f889c1  examples/workspace.rs
2d60947ba21b8528bcd152e745e1af32927a317e6895dc2e93c1823b409b6c06  /tmp/ls-w01-d.txt
```

DeepSeek 要求限额、失败验证、重复授权、预览及双路截断证明。Codex 采纳，增加统一差异、限制展示、拒绝全部超限与重复项的检查。明确启动前取消和启动后回收的区别，分别报告 stdout、stderr 是否截断。4 项与示例、Clippy 均通过。

## W01-D2 送审清单（SHA-256）

```text
11909d6565ea761186ea5fbdff52f0ccd0eb5d5c67b6d704bc61c359917f5228  docs/proposals/workspace.md
444aad44b08f8e3fa543681454c9b0fa2fa5307654a220f499a55bca1f8e3151  src/hosting/mod.rs
dc74f72bf2441a40fbd97156c19dd00848ffd309972f0b83439134f9cb17dc50  src/hosting/prototype.rs
05dade1762bcc29ec88966c7899c140fbd87c91f6efcb2eebf2d117b779cbb91  tests/workspace.rs
550cf82076219ae8adc238d459f131bcff0b1fa31f09852f668c75d421f889c1  examples/workspace.rs
4fc5026e182d71f815827a3f43e1819b68de48aa1097663199fb5a68d49a2099  /tmp/ls-w01-d2-evidence.txt
```

首份 Kimi 认为契约范围成立，建议限额与显示测试。D2 的 DeepSeek 指出构造其他命令时固定 cmp 两个文件会造成预览不实。Codex 采纳，限制内存替身只支持指定的两输入 cmp，改用实际参数，增加绑定会话、控制符转义与替换后总量反例。6 项通过。

## W01-D3 送审清单（SHA-256）

```text
13925d7367edc3dc5a8ed4c434e8a988f4d3a4544d2e241c85bc3783f7199c0e  src/hosting/mod.rs
70cf458ac5c8a0bd1e309cd08edd7c956fc2ad6e47f537d589370d6527ad6f8b  src/hosting/prototype.rs
5570c0ac6c63da2260bbeafa021a51a44ae919d88e1524cc8233ee1ea8fe7d86  tests/workspace.rs
550cf82076219ae8adc238d459f131bcff0b1fa31f09852f668c75d421f889c1  examples/workspace.rs
82c23cfd223cbee92613c6ac378684aec88b627704c93c994a37f3f38f5f985a  /tmp/ls-w01-d3.txt
```

D3 的 DeepSeek 提醒双向控制字符和检查后取消窗口。Codex 补充阿拉伯字母标记及方向标记，提交前让出调度并复查取消。七项、示例和 Clippy 通过。授权只绑定当前工作区，消费同步写入开始后仍按实际结果记录。磁盘和进程另验。

## W01-D4 送审清单（SHA-256）

```text
cd80b735bcfdbe75ea6b438cb3cee079d4164d07627ed5951386349d365322f8  src/hosting/mod.rs
eccb71baab2788d7c3f6e68561333daf0093dc4dc1eeedbdc93f6db39af41879  src/hosting/prototype.rs
7deaae93f6667c21506ee6352455b662db42ded61ec1fb7b2481596e8f198b17  tests/workspace.rs
550cf82076219ae8adc238d459f131bcff0b1fa31f09852f668c75d421f889c1  examples/workspace.rs
c621d96ee69d2ac4f6a822f3c72660c52c28a3e850d88a209fe5c5aab17523e5  /tmp/ls-w01-d4.txt
```

Kimi D3 确认预览、身份与过期限额，建议增加启动前取消边界。D4 DeepSeek 和 Kimi 分别复核了统一差异、转义和提交前取消，均无设计阻断。采纳长预览与交互提示建议，在客户端验证。进入真实工作区和隔离实现，内存示例替换为隔离目录。

## 实现自评

Codex 核查文件边界、差异和摘要、命令固定和双管道回收。初测中子进程权限位提示可写，增加私有目录和输入文件只读模式，并用 statvfs 与实际打开文件、创建新文件检查只读挂载。内核可能先返回权限拒绝再检查只读标志，分别覆盖两种拒绝。宿主 11 项、示例、Clippy 通过。受信用户应只授权可发送的文本，临时快照无宿主缓存，无法提供抗同用户恶意竞争或完整资源总额保证。客户端仍需展示全部差异并处理未知结果。

## W01-I 送审清单（SHA-256）

```text
c2039c698fcd093f7185b57a2167301d716a1c0966ef10fcf8feb0856e486ecf  docs/proposals/workspace.md
917d1a72add0565b8d12e0db78f8a848a274435310b863891db5f27529ac6cb2  src/hosting/mod.rs
5992007c92509418888fa5d7bacbdc48545eeaf120f865a18cb425e6673436ad  src/hosting/workspace.rs
6d47020fd9793fdbdd9823b1fb82e6a498c51ef70dffc05fa8ee59d9401ba6d3  src/hosting/isolation.rs
14c625812296d92e2fdf409bca14190f860311c83a7c9a8e36f5c7540509b6f4  tests/workspace.rs
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  examples/workspace.rs
0bbdb9835dd26be69937c5c34d5b94e048c4c66d17777950d2b966680ac62c67  /tmp/ls-w01-i.txt
```

I 轮 Kimi 超时。DeepSeek 指出差异完整性、零宽与 BOM、无效 UTF-8 解码后字节上限。Codex 检查 similar 源码，截止时间只降低最小性。为防遗漏仍重建两个版本并拒绝不一致，补格式字符转义与解码后按字符边界二次截断。实测 2 万行完整替换、0750 保留、异常字节截断和正常退出清理子进程，13 项及示例通过。替换后目录同步的真实故障难以无侵入注入，明确保留未实测限制。按文件与进程职责拆分复审。

## W01-I2a 送审清单（SHA-256）

```text
e24de108336e9c13cb251623fd0b10addf927cb0de3fb2b54051fa6b2aacd64e  src/hosting/mod.rs
313a17561b9446a243df3a0636142fb10260bf2dbb04646b896ab9c84a442122  src/hosting/workspace.rs
eb3d7926f322f83ae4156236d3773907f974be862e5816bf3b8f24731f9f29f0  /tmp/w01-fs-tests.rs
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  examples/workspace.rs
7ee6d57de0bf76488d5bc34b3ae6addf5c855516af18cb28a5efaccef1364929  /tmp/ls-w01-i2.txt
```

## W01-I2b 送审清单（SHA-256）

```text
c2039c698fcd093f7185b57a2167301d716a1c0966ef10fcf8feb0856e486ecf  docs/proposals/workspace.md
95dbe04b6fc05e53a3fd1afa8e918c4c5d12f739a077e3e7cabe0bc7347d6e9d  src/hosting/isolation.rs
bd98513f70492f3a596afae585c7e65298d478a9ce553eee38d2c3a0b5a0f5a9  /tmp/w01-proc-tests.rs
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  examples/workspace.rs
7ee6d57de0bf76488d5bc34b3ae6addf5c855516af18cb28a5efaccef1364929  /tmp/ls-w01-i2.txt
```

I2a DeepSeek 指出遗漏格式及变体控制符，I2b DeepSeek 认可隔离和回收。Codex 改用 Rust 标准库字符调试转义分类，补标签、变体选择及格式控制，并实测中文和文件原文保留。14 项、示例、Clippy 通过，定向复查此项变化。

## W01-I3 送审清单（SHA-256）

```text
5d1b2868a3416febe7d3134b841961474e589477dbd7bea5744e3a5f96d49086  src/hosting/mod.rs
b3ddf58994bb10f338d0388903792480fb50d8b1f9f8bdb6bbe8145216b2540a  /tmp/ls-w01-visible.rs
676476670a20d82fe3e5005b81c7c306b6b6d45721f6fb54d7485fd0c2ba5e33  /tmp/ls-w01-i3.txt
```

I2a、I2b 的 Kimi 均超时。I3 双方确认转义修改完整，正式实现轮仍需补齐文件和隔离复核。

## 正式实现拆分复核

Codex 对照提交 c602b21e9 的 hosting、e82402e17 的 harness 与 plugins 复查职责。针对超时，将同一实现按职责拆分，源码、测试与示例节选移除空行与行首缩进，附各模块真实日志要点。每份按实际内容记录摘要。原型与正式实现范围仍分开。额外复核未改变用户交付条件。

## W01-R-fs1 送审清单（SHA-256）

```text
550a340e6a8fd8627735351bc9ad320fa4f3766c33568a7471db8a26f57b9e8f  /tmp/ls-review-fs1
```

## W01-R-fs2 送审清单（SHA-256）

```text
bf6ebf2b8fdfc317ce8e57c4bf1af7eab4603557ed7bf32dc0394d9e7f77e482  /tmp/ls-review-fs2
```

fs1 的 Kimi 要求解释同样命令为何产生不同验证结果。上一份节选只有 Failed 和 Passed，缺失中间的编辑输出。Codex 补充实测：同输入连续两个相同版本的计划均失败，指纹不变；批准替换后指纹变化，旧计划 Conflict，新计划成功。附完整示例输出。

## W01-replay 送审清单（SHA-256）

```text
11ca6402a8a291198075b6b2dcef702172eb1f820445a440083dd70004ee6db8  /tmp/ls-w01-proof.rs
72eddfdf27eea91efffa8839d8133d09202e8e54ab7cf3793133f0d5de9b07ce  /tmp/w01-run.txt
9ac32dd98e230274ea7f31a433bf645f0d10df5845f68da88e83008ecce918e8  examples/workspace.rs
676476670a20d82fe3e5005b81c7c306b6b6d45721f6fb54d7485fd0c2ba5e33  /tmp/ls-w01-i3.txt
```

## W01-R-proc 送审清单（SHA-256）

```text
11df02bc47da7ec8fa96b2f30dd42dd81df18ffe7fa9ef66e99f4ee376bb2a73  /tmp/ls-review-proc
```

fs1、fs2、proc 分段 DeepSeek 确认通过。fs1 输入变更证据在 replay 节点由三方确认。proc 的 Kimi 重试确认隔离与管道关闭，fs2 两次超时，单独核查剩余计划和写入实现。writable 为授予标志的只读查询，无授权更改。控制字符预览与示例已有单独复核结论。

## W01-write 送审清单（SHA-256）

```text
5c171e4027aac70f3d4a2adc4fe6be22634b9276b5ebe8c15964e0a94619dfb6  /tmp/w01-actions.rs
72eddfdf27eea91efffa8839d8133d09202e8e54ab7cf3793133f0d5de9b07ce  /tmp/w01-run.txt
```

write 轮两方根据节选认为缺少 256 KiB 限制。实际 plan 和 execute 共用 version 校验，此函数在 fs1 已审。补针对边界的多字节测试、仅测试可构造的内部损坏 Plan 及 16 项完整工作区回归，全部通过。DeepSeek 提醒特殊位和扩展属性。保留只复制普通权限位的定义并写清元数据限制。最后一个取消检查和同步提交之间没有可等待点，不能承诺已开始提交后撤销。

## W01-limits 送审清单（SHA-256）

```text
cb3db5d9280ec00748a3817e3a5db90bf76c7e7a6cc2c4d98ea7dcde8c898ce0  /tmp/ls-review-limits
```

## 验收结论

limits 复核中 DeepSeek 和 Kimi 都确认共用限制、多字节边界、损坏计划的拒绝与原文件不变。三方实现评审完成，16 项集成和内部损坏单测，真实工作区示例与 Clippy 通过。实际回归另加路径、权限和命令指纹验证。保留目录同步失败未在工作区单独注入、同 UID 恶意竞争不防御、无资源总额承诺。见[正式设计](../../design/hosting/01-workspace.md)。
