# AI30 · 账号与传输证据

[现状](../../baseline/ai/wire-matrix.md) · [设计 W1–4](../../proposals/ai-wire-matrix.md)

W1–4 的设计和[正式候选](../../design/ai/30-wire-matrix.md)实施均取得五份限定通过。仅覆盖本机回环矩阵和离线示例。每卷 request.txt 以编号、路径、完整行范围和 SHA-256 标记原件。作者 Codex 先写 self.md。独立 A、B 仅静态读同版原卷，不继承开发上下文。指定模型证据按各卷 mcp/index.md 对应正文和回执，失败不计通过。

## D1 退回

AI30-D1 的 32 项对应协议矩阵、受控接收器和独立使用者。分批运行 46 项和两例，合成换错账号能触发预期失败。作者最初认为足以证明正文隔离。design_a4 发现两条问题。第一，原断言仅检查己方问题出现，另一方问题可以混入。第二，观察到没有保管与传输，不能推断未进入适配器 prepare。design_b4 认可原限定方案，DeepSeek 同意范围并建议补多余连接、测试定位与上下文，其回执计数 31 与卷内 32 不一致，覆盖未确认。Kimi 连接失败。按反例退回，未把失败节点作为前置。

## D2 补证

- W1–2，清单 1–6、12–15、22–30。把另一方问题追加到 B 的正文，原断言放过，精确 input 断言检出，恢复原正文后通过。另查整份记录未混入另一问题。合成账密与关联号分开，使用两个选项及同一回环地址。实际发送顺序为 B、A。50 毫秒仅用于这一次额外连接观察，不能证明以后都没有请求。
- W3–4，清单 7–21、31–36。十条不支持的绑定只记录为拒绝，核对到记录与传输前。保留该能力缺口。补三种协议控制选项的离线对照、Responses 解码原文、路径和测试映射。原 46 项未重复跑，D2 只跑被改案例和一项目录控制验证。
- design_a6 与 design_b6 先后核对 36 项均限定通过。采纳加强回环监测的建议，实装时限定 Content-Length 及等待时间。完整离线包、真实授权、历史转移、在途撤销和线上服务仍待验。
- D2 两轮整卷超时或连接失败后，按原件切为 A、B、C 三片。逐件检查并集为 1–36，均失败。稍后以同版整卷重试也超时。逐次摘要、UTC 及失败正文见归档。外部评审不足，未进入正式开发。

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
c01a3a528f892505125c46a869850aa806fe8932ad67bb09128162b7c1625b0f  AI30-D1/design-a.md
766910c24286402376614f59e7fa215c77b86c8c15c663773f92436f96c68db4  AI30-D1/design-b.md
```

独立 Codex 设计评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
2a090636433bf83985035c0c38e35db29f9d01d4d7d3024d599c4947e041b44e  AI30-D2/design-a.md
cbfb7a6aa86f103f8ac34a343f397b35e8e3da50972bed4915d802627848f5b6  AI30-D2/design-b.md
```

## D2 同版补卷汇合

第四次整卷 Kimi 限定通过，DeepSeek 需要显式编号与缺少的消费依据。保留清单及原文，补 37–44 的锁、目录与消费示例，另用编号版覆盖 1–36、41 和核对结果。DeepSeek 分别通过。Kimi 对补卷所见 41 提出 null 会导致 optional 解包失败，暂不签发整卷。核实返回类型为 Option<T>，from_value 的目标也是 Option<T>，因此 null 得到 None。错型非空值在测试断言处仍会失败。按同版原件实际运行首项通过，补证后 Kimi 已在 numbered 回执确认原推断不成立，限定通过。A、B 两人对补卷分别核实 44 件与原件一致。保留目录级缺失、显式 null、错型诊断和 strictSchema 反向覆盖测试建议，单列在目录审计，不能把这个辅助函数视为公开解析接口。

## I1 实施候选

同版独立 SDK 通过 50 项定向测试、两个示例和相关 Clippy。含原回环矩阵、交错凭据、同名换址、历史、摘录、控制和 41 的三项目录审计。采用 Header 之后先限制 Content-Length 再分配，保留单次读写及任务截止。未修改产品 API 或传输实现。正式主仓和关联 SDK 的汇合、真实授权和服务仍待验证。
```text
bd2b270306a36084d199fe6d17169583a6d76353ca2e8df4adfce2cf0a97939a  AI30-D2/design-extra-a.md
bfcb750113044cf06ad565ed0e14bd1fc7915e6c7dabb728847763b9da27a2b0  AI30-D2/design-extra-b.md
```

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
3cafe4b542c2f0969a7ff5ec45dc7c5316695eb2ab8dcfdd9800851c4cf476f8 AI30-D1/request.txt
57a195a99a42878cc0043a9156d2c847cd8d91fd0ef65e36b1debaeee0486c0f AI30-D1/self.md
a006752293c1729cdc616e49b7335d466e5f3d414147efcba4f9d419aace1132 AI30-D1/mcp/request-01-deepseek.md
   2026-12-26 13:25:40 UTC -> 2026-12-26 13:26:36 UTC returned a52194c76c006d0732c16c8abb750f9901fdc055cb4c25e5d1b7ceeca225df4e
58e0d267091b81a137633c11384d25509e920480d869fe7aef5f54dd9a3e32eb AI30-D1/mcp/request-01-kimi.md
   2026-12-26 13:25:40 UTC -> 2026-12-26 13:31:04 UTC error a52194c76c006d0732c16c8abb750f9901fdc055cb4c25e5d1b7ceeca225df4e
6a24fc564b7601597e2806f216c1c1be5a48bbecd3a4b36ae27f57bac1b07eca AI30-D2/request.txt
fa1b156024b3832349ad3be6225049e8b94172ce95776c2b032049c3ddf86b9b AI30-D2/self.md
b0929d2926e73243cb4a448c507e037867f8c148b8f41d4f62c8985dc02394fc AI30-D2/mcp/A-01-deepseek.md
   2026-12-26 13:33:48 UTC -> 2026-12-26 13:34:06 UTC error 9b458730b202e318257582b97777e76525d38e233a7aa20377ec44c978721d70
3fba78eae771958b86f6bb38286837809ee6d5b3710e02846eeb3350eb5b0206 AI30-D2/mcp/A-01-kimi.md
   2026-12-26 13:33:48 UTC -> 2026-12-26 13:34:12 UTC error 9b458730b202e318257582b97777e76525d38e233a7aa20377ec44c978721d70
9bc291b571ee10ac66c4240d9752fd0cb644492a52347fe2d330d6598de92116 AI30-D2/mcp/B-01-deepseek.md
   2026-12-26 13:33:58 UTC -> 2026-12-26 13:34:11 UTC error ba0cb126d87c9b508cbdd4a9ca1a47cb3d03b0ef571e132ad67e2f8c1faaafea
b51ea3bd0c10e1332943ab90cb6f7582ae51376615b0053bf66161e5afafac9b AI30-D2/mcp/B-01-kimi.md
   2026-12-26 13:33:58 UTC -> 2026-12-26 13:34:18 UTC error ba0cb126d87c9b508cbdd4a9ca1a47cb3d03b0ef571e132ad67e2f8c1faaafea
86314a053de56dad37ce06e61a9d6a6967117ee42627fe70eb55ab646d7f6a93 AI30-D2/mcp/C-01-deepseek.md
   2026-12-26 13:33:58 UTC -> 2026-12-26 13:34:20 UTC error 1d47810ed43494552b7f260b6f34a4bd3a43fe5100aa14e87bdf4c150dd5afe0
2d9406ff062d666c9e6ac443e05a414c5f197e59f8aeb8c768f67cd591474e1d AI30-D2/mcp/C-01-kimi.md
   2026-12-26 13:33:58 UTC -> 2026-12-26 13:34:28 UTC error 1d47810ed43494552b7f260b6f34a4bd3a43fe5100aa14e87bdf4c150dd5afe0
91e6b1a5d2d8223abca850992540530bd37fad533f64abd7b52c3e12e749b032 AI30-D2/mcp/appendix-01-deepseek.md
   2026-12-26 13:51:59 UTC -> 2026-12-26 13:53:02 UTC returned 518ff8927623da15dc9482cec7d5deba730b0d1fad6427719ff6f118ad309cbb
59830250e342d72a28689f766968bd758f4e7d901714d2c3abc45aead589b57e AI30-D2/mcp/appendix-01-kimi.md
   2026-12-26 13:51:59 UTC -> 2026-12-26 13:57:20 UTC returned 518ff8927623da15dc9482cec7d5deba730b0d1fad6427719ff6f118ad309cbb
e1816210a41546eb64fbfa764838effb1bec1767dad5306594d4d870b0ee4012 AI30-D2/mcp/numbered-01-deepseek.md
   2026-12-26 13:58:35 UTC -> 2026-12-26 14:01:07 UTC returned f11561da20be70f021464c19cbf4466eb3334d2cd2f7a252e91d4d9054dccc25
396e5e987480bf99e87c8a2d13044f68dc5094c5d21309751f5792dcf6a52d57 AI30-D2/mcp/numbered-01-kimi.md
   2026-12-26 13:58:35 UTC -> 2026-12-26 14:01:07 UTC returned f11561da20be70f021464c19cbf4466eb3334d2cd2f7a252e91d4d9054dccc25
1e813652b461ae6e22807505a70445e42e0da4ed06e35409f550d0f64307ad01 AI30-D2/mcp/request-01-deepseek.md
   2026-12-26 13:31:43 UTC -> 2026-12-26 13:31:58 UTC error c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
9f9ee543a65659d2070a8022532d21e3164e65c0f20232b5c872ddb4c563f504 AI30-D2/mcp/request-01-kimi.md
   2026-12-26 13:31:43 UTC -> 2026-12-26 13:31:59 UTC error c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
947b419bc3f97be335632a411901711504fc0353274aa2cd52e7d970d8f6fd74 AI30-D2/mcp/request-02-deepseek.md
   2026-12-26 13:32:25 UTC -> 2026-12-26 13:32:42 UTC error c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
98f0fffb9d80d63ad1b88cf30137c8fa02094b92ed2eca96124aac891d801998 AI30-D2/mcp/request-02-kimi.md
   2026-12-26 13:32:25 UTC -> 2026-12-26 13:32:38 UTC error c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
6f57a64f62503cae2fb0fbf2ea9f056ab140547cb9b4f4ea133a09cbba21017e AI30-D2/mcp/request-03-deepseek.md
   2026-12-26 13:42:39 UTC -> 2026-12-26 13:42:52 UTC error c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
12a7e5a462925a5e7faf897a36335d35186c978db253c6d33bb5b36e6305fb78 AI30-D2/mcp/request-03-kimi.md
   2026-12-26 13:42:39 UTC -> 2026-12-26 13:43:15 UTC error c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
66044b20d6750c58e28da981491e1ccba2a7803c2579dec246fadf4a7b3ba23f AI30-D2/mcp/request-04-deepseek.md
   2026-12-26 13:49:51 UTC -> 2026-12-26 13:50:49 UTC returned c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
cdfa60de6217d318b335be7f1a04ac2ce1e902ab240c27cc9411b06f3e7470ba AI30-D2/mcp/request-04-kimi.md
   2026-12-26 13:49:51 UTC -> 2026-12-26 13:53:35 UTC returned c28efa41d7e7af4429fc006beaf85d624a52c75657772b4898807ea7e8af2b5e
```

## I1 的两份独立意见

作者和实施 A、B 对 1–45 项限定通过。三处建议均保留。旧接收器在连接前没有超时，实测 5 秒未退出，另在 AI32 隔离验证。控制样本只断言默认决策与显式档位，补逐个默认值的最终字段前不能推断线上一致。尚缺 D2 负控与当前完整依赖的汇合、质量工具及授权实证。四文件与主仓当前候选分别比对，内容相同。两份外评结果及后续变化见下。

下列路径相对评审证据归档。摘要按字节检验。

```text
23c13cee5954a02052ff65c45d7141140da147560f283e7a4e3cf14134fa6911 AI30-I1/request.txt
fdf7e03b6c57d00fa2a7435679711ed4ab912cebeebdf75b9926deb37f8775f9 AI30-I1/self.md
```

独立 Codex 实施评审回执（各自的身份、实际 UTC、原件摘要、覆盖和意见见原文）。

```text
11c820d5ace90b78290cd912c573f923994bf8ec00f9c8ea22c707cc35e115b4  AI30-I1/implementation-a.md
02f81ae466f92a310fe55a1a7dcd59eb32faeb51ca0192ec059a66149a8af865  AI30-I1/implementation-b.md
```


## I1 五份意见及重开原因

2026-12-27 01:04:16 UTC 第一次发送均被自动审批拒绝。用户明确授权本卷及同类脱敏评审后，01:06:04 向两方发送相同的 1–45 原件，DeepSeek、Kimi 均限定通过。归档 AI30-I1/mcp/index.md 逐次列出请求、正文摘要与回执。

- I1-1。DeepSeek 提出账号改变导致 Model 不等，回查第 7、16、34 件，该解释仅适用于模型定义发生变化。仅换账号时两次均使用同一模型，认证身份在适配器中，预览仍可相同。采用 Kimi 对适配器与公开预览边界的解释，下一版显式区分。模型本身不授予账号使用权。
- I1-2。两方关于供应商、宿主授权、额外连接和旧测试期限的限制都保留。采纳补齐目录、消费工程及负控依据的建议。原 50 项复用了历史目标目录，改用两个新绝对路径，在受控 SDK 单独复核 50 项、两例及严格 Clippy，包括测试目标。主仓取 c414f57e0 加四件旧候选，独立运行受影响两组十项和一例。版本、锁和构建条件见 I2 的 prior 与输入清单。
- I1-3。质量复核发现请求矩阵圈复杂度 16，示例为 11，两份请求头提取函数的结构相似度为 1。重新打开实施评审，原结论不沿用到新候选。

## I2 实施修订

版本按 AI30-I2/change.sha256 对照主仓。主卷 1–108，补卷 109–112。每件的完整行区间和 SHA-256 在 request.txt 和 extra.txt 的首表。主附卷依次直接拼接的 SHA-256 为 `fe7685dbb041ee1f480169ead1500546bd87849184ac140d21b7545aebf5322f`。按 W1–4 复验。

1. I2.1–3。第 16、32、35、36 件及第 100、105–107 件前后对照。头部提取共用一处，保留重复头和原值。按缓存选择、请求正文和传输核对拆分测试。示例按每次独立许可配置身份。无生产协议变更，账号字符串均为合成数据。
2. I2.4。第 62–71、88–92、95–108 件。独立 SDK 与主仓快照分别比较 51、421 件输入，前后差异仅四个候选文件。两处各十项和一例均通过。SDK 严格 Clippy 含测试。已知的全套 50 项只在 I1 取得。与其他在途修改的实际集成另验。
3. I2.5–6。第 72–87 件。修改后的请求矩阵 CC 4，示例 CC 9，修改函数的最高 CRAP 显示 9.0。Dryer 0.8 无候选。第一次变异构建找到两个 base64 版本即停止，按依赖声明选择 0.22.1 再直编。154 处候选，实改 3、86、92、153，各在匹配字段、缓存、beta 或预览处失败。
4. 独立评审 A90、B90 均发现缺少 W2 直接负控。采纳并在两个独立新目录实跑。仅改错账号后预期 Alice，实际 Bob。仅把另一人的问题附在本次问题后，精确 input 比较失败。两人分别完成 112 件、22,347 行的核查并明确通过，未代替外部审查。

### 遗留限制

- I2-L1（A2、B-02）。同步接收在连接前尚无总期限，重试测试另有旧接收器未设正文上限。仅受控本机回环和带超时的测试进程接受本轮证据。AI 测试维护者在 [AI32](loopback.md) 汇合时核对取消、异常长度、短读、慢连接及任务回收。
- I2-L2（A3、B-03）。第 82 件的旧测试未获得本次全部覆盖，两项旧函数 CC 为 11 和 10。AI 包汇合前重新归集全包实测与重复项，不能从本轮局部度量推断整包达标。
- I2-L3（B-04）。宿主在 H-04、APP-01 核对授权、撤销、历史迁移，真实厂商、TLS、用量和错误分类须按实际路线验证。50 毫秒只观察对应窗口，未验证更迟连接。

两版的回执相对 R2 根目录。

```text
d3f7d3091442a32f36d1eb24e807fca50f0d3fc81c31ae00f2ff5a0cbbc40062  AI30-I1/mcp/full-02-deepseek.md
3c78cb1abaacaa5a781655a39b7d0e275e28641fe456947a18b6128badf33699  AI30-I1/mcp/full-01-kimi.md
4f0d5d089d12298c9f61d2e084d0bffee2e4f9b947b0ea2f077aa4cc42041c20  AI30-I1/mcp/full-02-kimi.md
428190f58a61713fa14f446b8ae730ecbd57525ea9b2cc8822301e8d1335cfc8  AI30-I1/mcp/full-01-deepseek.md
4ddbac23122321ee7173d07f78504e9c48b43aa48ed62866101ffb8bf66b7a1f  AI30-I2/request.txt
d1c3de4bbba384a4927f78f18f7575a488444ee3bc7941cb07441e40769833ae  AI30-I2/extra.txt
5498d7bf12c9bed06b010a4dabaf5aff054a1734d5dd33f7350826b8d196eab1  AI30-I2/self.md
bdbe75da82515cf380cb1b6ca73da7cd7228e7898cbec1cf0286bf39f998a717  AI30-I2/self-extra.md
4c66654d6ccdec69a420e43b5ac713f2c41d871f8ccb6eb591f4a77c7dc513ab  AI30-I2/implementation-a.md
3ae569bc1215dd348bdd37177cdf497f8f04625f78f36484ce3263814d10cdd1  AI30-I2/implementation-b.md
aaa82506a98e8767f10f8999018279b803f11cf8a0da27aa511b41a5cf907bb5  AI30-I2/change.sha256
```

### I2 汇合

2026 年 12 月 27 日，主卷 full-01 和主附卷 full-02 均遇两方超时。随后按 slices.py 重建 A–E，编号沿用主附卷。A 为 1、7、16、32、35–36、64、86、90、100、105–107、109–112，B 为 11–15、17–26，C 为 27–31、33–34、37–43，D 为 44–61，E 为 3–5、8–10、63、65–85、87–89、91–99、101–104、108。每片另含 2、6、62。各方分别收到完整五片，逐片确认覆盖。fold.py 复算 112 件原始区间及逐片正文，核对 7 和 27 同源、原编号合计 22,347 行。

分别向同一模型回传其自身五份回执、全清单和 25 件交界原文。DeepSeek、Kimi 各自明确通过 W1–4 实施整轮。前述四件与实际工作树逐一同摘要。分片、汇合及四次超时的请求和回执详见 AI30-I2/mcp/index.md，卷前缀、时间和原件另按下表定位。

- I2-L4。第 61 件同名换址反例同时改变地址和来源。19、7、27 中模型比较涵盖地址，账号另由适配器绑定。两方认为静态依据与组合用例足够支持本轮判断。仅改地址、单独错令牌与错关联号留待 AI 包联验补强。记录部分提交后取消由 AI 与 Harness 汇合核对。
- I2-L5。第 30、53 件只支持当前目录的推理约束，不能外推任意新数据。按 35、36 核对协议与认证，按 64、86、90、110 分开看实际构建、变异与负控。旧稿 trial.py 和 initial.log 保留作失败尝试。接受增加工具日志断言与特性图的建议，留给 AI 模块合并时检查完整构建。原有 I2-L1–3 仍适用。

```text
c57bf6a914456ec70a35b05330a4c0e4e1c1d94384e4858775c4eb823be8b601  AI30-I2/slices.py
cff7f648eebf6144636f578a59581ff03c2ffb6f142faf7e83ddc8d49103f9f4  AI30-I2/fold.py
1c1db930e4d962c4eaaa812a65b268f7dbe2170c7ffdd0aa0f5dc062473cbccf  AI30-I2/part-A.txt
8b244dbeacdef37d646f4530d50b4775befa73438413f1100c6d9067fd59efbf  AI30-I2/part-B.txt
44d305925a68c98e5065eadb50e0d149d10a062d86ab5ba6c0f894ae603b96c1  AI30-I2/part-C.txt
af7da4aedf9dbf01fd89c437b6c65424791eebbcf4269d90a855cd270e27d3fc  AI30-I2/part-D.txt
3a0ac7d608d3d71c84f38b89893cf5fb310ae5d224b0fc17c142a3381f1c2ec7  AI30-I2/part-E.txt
3c988bcbdd6ffc4f5c93d8de36136b0c560dc44e3dd2af1927bc92b233e8361c  AI30-I2/mcp/fold-deepseek.txt
561a06eeb63f135133a57736c2463432ef7ec75c5af2d80976e4527bbcc48403  AI30-I2/mcp/fold-kimi.txt
65a432781d96d780b7fca510ef1b099ebe0debdc0e9b6fa93d6c7117fc33623a  AI30-I2/mcp/A-01-deepseek.md
036dfcd3e00557ee82e03e931506e9b0c5a9c816ed7def45fe40f7487fbcd8b6  AI30-I2/mcp/B-01-deepseek.md
96c5947d185bcf166d982695c747738c0a3692d383e1d70cb9b599ac458b006c  AI30-I2/mcp/C-01-deepseek.md
763aed301b0bf031b422ce7304d85cae8c87b022f034838cd17bc29dae4324ec  AI30-I2/mcp/D-01-deepseek.md
c5d793ecd2e623c1fbd92ea8e0910faaa2f25702c3520acc5674268d5344f33c  AI30-I2/mcp/E-01-deepseek.md
39206e276e93f18fc030ff375af380523686e94a23e788e913f3ca3f56a3a158  AI30-I2/mcp/full-01-deepseek.md
9fe9629b2ca5537bef3d90e17087ec215cd60dfb1a62f0e9154a41581533da63  AI30-I2/mcp/full-02-deepseek.md
c2d4e4dc3633916fa556d0c65b8ca1b09efc37a97c978ef31706457c54de71b2  AI30-I2/mcp/join-deepseek-01-deepseek.md
2db01ff0db98953cf60b9c4b3b0bfe9405f92cdb3f475d310765586b7ba5db0d  AI30-I2/mcp/A-01-kimi.md
02e3d1a940992f0e9d85d2e50e26206e4644c4693012fdf8e2ad55e19c055c22  AI30-I2/mcp/B-01-kimi.md
143918eaee97e21431f7bb0aca2f0030975cec5409152d83b01109e3e16f1024  AI30-I2/mcp/C-01-kimi.md
c0969161b774ed0457f1ac32bd8266756d10dc1ef4369e0737d3dbbe70066d2d  AI30-I2/mcp/D-01-kimi.md
14de49a9b1fe5abaa490ffd2fd362ce29b1a2f1df2b12d7dbcf40d79136a88b2  AI30-I2/mcp/E-01-kimi.md
0eff3c3be4d0f49f54e502c1658c95b612bc240b8fb349e9b7d406cb8594f22d  AI30-I2/mcp/full-01-kimi.md
7985fccb0573925af8ac8568a524d8af9d9455c29466efe0b94ef6665a2364b3  AI30-I2/mcp/full-02-kimi.md
4e7ca42b98c940486439bf508ea90aa388de40fc694156233ad794e2778eefc0  AI30-I2/mcp/join-kimi-01-kimi.md
```
