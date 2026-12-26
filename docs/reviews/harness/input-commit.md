# HR09 · 已排队的补充何时进入会话

[基线](../../baseline/harness/input-commit.md) · [契约与取舍](../../proposals/input-commit.md) · [Agent 取件](../agent/continuous-delivery.md)

**D4 待外评。** 作者与两名新建独立 Codex 均仅确认 Linux 受信宿主独占根会话的隔离设计。D1–4 均未取得 DeepSeek 与 Kimi 的回执，原因见[恢复位置](../../STATUS.md#r2-恢复位置)。原型没有获准合入。下文的 D1–4 是送审版本，提案中的 D1–6 为设计决策。

## 三次否决及修订

1. D1 使用主日志一次追加保存已受理记录的引用，重演联合核对原轮、队列、身份、优先级和工具批。保留格式 5 的既有用途，为隔离实验暂用 8。错误清理和缺失队列反例已修。最终该版定向 25 项。作者初判遗漏了未被引用的后缀。A、B 共同否决。受理并提交 A 得 Q1，再受理 B 得 Q2，撤回 B 得 Q3。宿主已知 Q3，文件退至 Q1 时仍能恢复并先写中断。用原库复现主日志从 593 增至 673 字节。
2. D2 将独立可信队列进度交给选择后的写者，持锁核对再中断。Q1、Q2 保持原件，Q3 可以恢复。20 项及示例包含三个子进程退出，去掉已知前缀检查后断言失败。A、B 仍否决。作者遗漏旧 open 会在拒绝前创建缺失标记或填充空标记。D3 第一次反例编译缺依赖不计，补足后在 D2 同一库两种标记都变成字符 1 并可再选。
3. D3 拆开标记取得、是否可新建和读取。既有日志或队列不得借旧入口自动补全空标记或缺失标记。13、4、9 项外部检查及示例通过，两处定向变异分别在孤立队列和空标记失败。作者只核对外部测试，遗漏发布失败后的库内锁释放断言。A、B 分别定位第 36 件第 123 行，否决成立。按 D3 的 36 件最终输入另建目标，限定库内 storage，17 项成功，1 项在该行因 Stale 失败。
4. D4 保留释放前 Busy 及被动文件描述符副本。仅换第 36 件测试为第 151 件，独立描述可再次取锁，持有时排他，放手后旧入口返回 Stale，拒绝后又能取锁，空标记和日志原字节均保留。新目标同样筛选 18 项通过，另 19 项未选。A、B 各核对 158 件原文和 11 份构建清单，限定设计通过。各版实跑分别记录，不相加为一次完整验收。

## 实施前的限制

- 迁移与消费者。宿主保存独立的最新可信进度和绑定，已启用队列的旧格式也必须用新入口。存量调用方的枚举匹配、已损坏目录的明确修复与 HR02 格式演进都需重验。仅有空标记不证明可新建，产品使用受控创建。要保护共同回滚、换源与掉电仍需额外的权威依据。
- 工程。D3 初次 load、writer_marker 超过 10，拆分后的相关函数最高 9。覆盖副本失配时停止，未用该次前缀日志推定原因或计算指标。最终 storage 的 DA 命中 246/289，工具汇总 LH/LF 为 249/292。创建竞争未命中，save、parse_log、transition 等仍需治理。八次定向变异包括手工修改，未遍历全部候选点。
- 真实工作。仍要核实授权、队列来源、配置与预算，按序恢复被引用的原文，确认真正的模型交接。示例只证明固定合成文本的本地收录。分支封存、清理、异步投递、插件、四端输入显示及恢复不能用这次实验签收。

下列路径相对 R2 评审归档。各卷清单给出每项的 SHA-256 及完整行区间，回执中记录独立身份、实际时间、各视角意见和适用限制。

```text
46a2fd707e8c870bf998fab8601ad0f3eb479f462e07d874b61d6bec1efb31f2 HR09-D1/request.txt
d5f60d7a3cf22239347416927a8bf36c7391f61cc989c704d7eb855f296f8ba9 HR09-D1/inputs.txt
542535e88e509265363bdb07ca23b2400a2af9eacf07a5f88514cf863a11e7fd HR09-D1/self.md
ca4fdee4e0b71faaf9785ef8d43c336af5e2265dac03e785188436b147ae9ea9 HR09-D1/design-a.md
c3857068cd1e2f43117ae9b5445d1875bcd884942f5a3d9fe94efa4c103cbeb6 HR09-D1/design-b.md
870232757edce7f5eeb4ea35756162280026508fb6675f342b75043b03625864 HR09-D2/request.txt
7d8ef17c0562e875156f59e0a88995ec61258cf700ce0be6aed909223d65fc7b HR09-D2/inputs.txt
0f486d90d07b07a5627ca2932819600c86bdf11dfe7a442d0012d225fc0d7967 HR09-D2/self.md
cd718fdc74c0291b4678644e94e588f70a700ece94d05491457ef5743fb18e4e HR09-D2/design-a.md
e6061dc7fb3dc7622b64b08cb0e042bdda6c6ae1fb605b85cd47259103791b83 HR09-D2/design-b.md
3bdbfe7091db282723a09a916e36f923db0433c6a60d1dfa53fbecda576ddf1d HR09-D3/request.txt
72f8a10b9e3130680e83e47a8c2d1eb913142fa2a06c3b390815ea9e09e44f7f HR09-D3/inputs.txt
4aa6c28b275d3ba1ea08ba1b11962f8fa3b8d0bab1527bbcf0026f67d4936da3 HR09-D3/self.md
6663a8b31418ccb9f959a2d61d7a248eb044d7dcb14e151eb0380e392d1a747f HR09-D3/design-a.md
e6e06ad07d2019263bcf5491bc7babd2bb81d0093897eaebf2f1fd7909c9fac9 HR09-D3/design-b.md
1d389048b0778d985446618a4d32bf2b980cc4c2d44fa784c05c883b1cf4bd47 HR09-D4/request.txt
22d171881ec846d000f313b5354971b278dd9b7494b2cc510a05752fe9310981 HR09-D4/inputs.txt
4c2263d3001968c6a94779288494f698c749c4ef7d45a2c01104e9fc439b80d4 HR09-D4/self.md
cd31a138031edef33c46d22c94daaf87bc6eca8671dc3bee05c94092248dbdc4 HR09-D4/design-a.md
36ed147f995abbe17effc6fb2cacf47c94328b6c885c012ff5589f73d4492458 HR09-D4/design-b.md
```
