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
