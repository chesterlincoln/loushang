# C01 · 修复方法与工作证据

## 设计自评

Codex 以受信宿主运行一次读、失败、改写、复测，核对事件引用、拒绝、恢复与别名。三项测试、离线示例、Clippy 通过。原型用内存源文本代表完整指纹，预期值固定，不证明外部漂移或正式插件代次。正式版须冻结方法和能力，验证前后重取真实指纹，拒绝把隔离失败当作基线测试失败。受信执行端是唯一事实生产者，内容字段中包裹的模型文字和命令输出无写入权。应用层须提供证据定位和授权前的实际预览。

## C01-D1 送审清单（SHA-256）

```text
57001c12ab634744c69dbd2f5ae93242bda44a692bb52ceaa7aeb92ac1802b99  docs/proposals/coding.md
b98a5bc0e76a9aa6d9fe46c53d67ae2f9e9411ef25e526ba436077030e6ba031  src/harness/work.rs
414b065e6ea729c5926123c252210c4bc6d22829ce2b4a9b204317c3f9388d9e  /tmp/ls-c01-prototype.rs
e048cf2955b985cc2243f3f3e31d158f77f074dccd9bffdd7904a576ee3b4f0b  /tmp/ls-c01-d.txt
```

## C01-D2 送审清单（SHA-256）

```text
007a07a3231d6661fab1c5401dbfbad968d00d4882a75a5a87775f8ae4c9385d  /tmp/ls-c01-consumer.rs
e048cf2955b985cc2243f3f3e31d158f77f074dccd9bffdd7904a576ee3b4f0b  /tmp/ls-c01-d.txt
```

D2 两方一致认可测试、示例和原型范围。D1 DeepSeek 质疑同形 stdout 或只读结果能成为证据，以及读取导致基线失效。Codex 复核，只有受信执行器封装的 Result 可以写入事实，读取走 Observe。新增同形 JSON、基线后读取和复测后读取反例。4 项通过，无需放宽验证条件。

## C01-D3 送审清单（SHA-256）

```text
4f1b1f9f580e3c2fdbfa6b7189c96365c733db6583a65b2c373f3319c9ff9202  /tmp/c01-origin.md
b5399ca7a024ce140862c65608246270dee30dbf33fd3f6b4600faa1945b7a3e  /tmp/c01-proof.rs
7054170008bd6e248734bd47a7bc309ce53d8752d63df1f1ddb30db644faaf0c  /tmp/c01-proofs.txt
```

D1 Kimi 超时，分开复核投影和受信工具原型。内存版默认不模拟执行中切换插件，正式版按会话注册代次绑定。

## C01-D4 送审清单（SHA-256）

```text
18c3ee57f2c5311f5b326d1aa3119a7e0b8c5856bd158e9e307c1ac931be67f7  /tmp/c01-tools.rs
4f1b1f9f580e3c2fdbfa6b7189c96365c733db6583a65b2c373f3319c9ff9202  /tmp/c01-origin.md
e048cf2955b985cc2243f3f3e31d158f77f074dccd9bffdd7904a576ee3b4f0b  /tmp/ls-c01-d.txt
```

D3 两方确认同形只读输出不影响投影，D4 两方确认工具和证据构造。Codex 采纳执行时重取版本、冻结插件代次和真实差异验收。原型设计轮完成。

## 实现自评

Codex 核对真实工作区配置、代次、输入漂移、拒绝、失败及重开。6 项真实隔离测试、示例与 Clippy 通过。方法以验收命令的真实退出为依据，是否充足仍由用户选择命令决定。权限、命令、审批与日志各自独立。CLI 等客户端须将工作验证状态与模型回答分开展示。按职责拆分送审，工作区权限查询新增只读 writable。

## C01-Ia 送审清单（SHA-256）

```text
08a1ee4037b418f7015714d27796260abcf7a41d67d4ff9940e733fe7a562c46  /tmp/ls-review-coding-tool
```

## C01-Ib 送审清单（SHA-256）

```text
d501a4aee9650e23b008cf122caa14acdf04ccef0bf70f9990f6dde3fa930ba7  /tmp/ls-review-coding-work
```

## C01-Ic 送审清单（SHA-256）

```text
a9fcfd5b4e5efff427b24e560759742e218d3204603023c9f571c0d75d70bdf5  /tmp/ls-review-coding-user
```

Ia 的 DeepSeek 判断 writable 为自由函数，Kimi 建议说明。实际位于 impl Workspace 内，为只读访问器。受信证据通过 Result.call 对应 Propose.call，后者保存授权计划版本，前后指纹包含工作区、命令与授权，不需要另存一份易漂移的授权副本。Ib 的 Kimi 担心再次写入后仍沿用通过。Codex 核对任一 Result 均先将 passed 置 false，补验证通过后再写不同非原文、结束和重开反例。7 项通过。Ic 两方认可示例及权限、旧授权验证。

## C01-again 送审清单（SHA-256）

```text
c30c4c0afb6e1d37ed2f5051198ee245bc44e4c1ec3b667d43e7847a5be89b25  /tmp/ls-c01-stale.rs
d69d177b80bbbdbd858d8a2d2e9d8ebea90d75b4b0980df7d4ea997e6a87b847  /tmp/ls-c01-stale.txt
```

## C01-binding 送审清单（SHA-256）

```text
ff99f00990dec2fac60ef962d451061799f98714b5b871e03c70de75580bb6a9  /tmp/c01-binding.txt
d69d177b80bbbdbd858d8a2d2e9d8ebea90d75b4b0980df7d4ea997e6a87b847  /tmp/ls-c01-stale.txt
```

binding 轮 Kimi 确认关联，DeepSeek 要求补 plan.version 的完整构造。已复查 0e158c202 中同一版本计算路径及按 call 关联的日志。Ib DeepSeek 担心 Finish 之后仍能追加 Result，经核对会话状态机 Idle 只接受 Begin，回放同样校验。不存在可复现的违规路径。

## C01-audit 送审清单（SHA-256）

```text
52c710e095bcfd5509099d8841e8ac4dbc9283fc9886a5d07296064195adfd4b  /tmp/ls-review-audit
```

audit 中 DeepSeek 确认结束后不能追加结果，但未见 binding 到 identity 的赋值。节选止于构造前。完整 src/hosting/workspace.rs 中 identity 使用 binding.finalize()，snapshot 首先纳入 self.identity，版本继续纳入 snapshot.version。补测试相同路径和授权重开身份不变，换路径、权限、参数或时限均改变身份与指纹。

Kimi 同样希望看到版本与执行前指纹的精确关联。采纳改进，Plan 冻结完整输入指纹。Coding 直接用获批且执行前再验证的 Plan 中的指纹作为证据输入，避免单独查询。补审批后验收文件漂移、终态后提交结果拒绝测试。工作区和 Coding 联测 17+8 通过。

## C01-snapshot 送审清单（SHA-256）

```text
60812719375f1ecbbb69e595d7ecd01bd70ffae5fc23de411944161a39001d22  /tmp/ls-review-snapshot
```

snapshot 复核后 DeepSeek 与 Kimi 均认可冻结输入、验证前漂移与日志失败处理。Codex 复核后以真实失败、实际变更、同一文件状态上的复测及正常结束为交付依据。宿主 cargo test --frozen --test coding --test workspace 共 25 项及工作区内部测试 1 项通过，coding 示例实跑通过。两轮完成，线上与各端验收另列。
