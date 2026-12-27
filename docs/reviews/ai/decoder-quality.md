# AI41-D1 · 公开下游行为对照

[历史基线](../../baseline/ai/decoder-quality.md) · [设计候选](../../proposals/decoder-quality.md) · 实际运行与映射见卷内 013、015

## 如何运行

在 R2/AI41-D1 目录使用 Linux x86_64、Rust 1.100.1 含 rustfmt 和 Clippy、Python 3.14.8、OpenSSL 4.0.3、开发头文件、Git 和本机锁定依赖缓存。将 REPO 指向含冻结提交的 Rust 仓库。无需打开仓库工作树中的源码。候选文件的完整行区间和摘要见 ranges.txt。历史脚本与旧运行日志单列在 history.txt，作者判断另存。

```sh
python3 -IBu run.py "$REPO" > repeat.log
python3 -IBu audit.py repeat.log
python3 -IBu quality.py
```

前两条只依赖当前设计候选和冻结提交。第三条另需相邻 AI38-I1 归档的 52 件工具及 isolated.sh、run.py，依赖 Linux Landlock、setpriv、libseccomp 与系统 CPython 3.14。各轮临时二进制摘要会因构建路径而异。以输入、退出状态、完整断言、用量和终态、实际请求总数和响应字节摘要为重放基准。

## 单次验收范围

- prepare.py 核对 d64e33e1639cf8cb9a51632e63d3b21e84a9a482 的 git ls-tree 摘要，导出 46 件，包括完整 src/ai、三个数据文件和 Cargo.lock。SDK 入口只导出 ai，sdk.toml 与 AI38-consumer 的独立 SDK 清单字节相同。旧缓存的 5 个测试文件不同，故完全重建。客户端不调用库内私有帮助函数，不复用工作区目标或旧客户端。离线锁定只允许新增本地 decoding-lab。通过冻结构建、客户端格式和严格 Clippy。错误导入 loushang::agent 的独立探针必须得到 E0432。
- client/src/lib.rs 只公开合成模型、上下文和选项的装配。常规依赖为独立 SDK 和 serde_json。测试及示例使用 Tokio，记录器测试另用 async-trait。loop.py 只监听 IPv4 本机随机端口，创建一次性证书，客户端子进程仅获证书目录、证书路径和端口。逐次检查 POST 路径、合成授权、工具、模型和 stream 参数。服务端检查连接数、重复请求、读取上限与期限，异常终止子进程并等待退出。结束后临时目录删除。
- wire.py 生成 210 个有名样本。one 为 HTTP 定长、未具名 SSE。two 为 19 字节分块，Messages 和 Responses 的流附匹配的事件名。同名样本携带相同业务内容。完整响应使用 JSON。两次使用同一组客户端制品。两条路径分别 135 条流和 75 个整包，按协议为 Chat 69、Messages 58、Responses 83。各路 23 个 Complete、18 个 ToolUse、2 个 Length、166 个 Protocol、1 个 Cancelled。每路另跑示例 3 次请求，在程序输出中分别看见丢弃、调整预算和待审批。总计 426 次回环请求。两路是两组传输条件，不能当作 420 个独立设计用例。
- client/tests/matrix.rs 1–165 对每次调用按公开返回值判断。每条流核对所有实际事件及顺序、观察器最后用量和一次尝试。整包通过 complete 核对结果，日志的 events=0 表示无公开事件队列。每次结束均核对 Recorder.finished 只调用一次、结果、尝试数。除完整回复失败外也核对已知用量。成功时还检查来源、正文、推理、无图片、工具列表和参数，U1_cache 检查 USD 估价。工具只演示送审判断，没有执行。
- audit.py 复核运行输入、每个样本的一一对应关系、封装后的 HTTP 响应总字节摘要、每组日志行号。特别复核 C2 正确层级的重报或 null 仅有一处差异，U2 只改一个计数且有完整 stop 和 [DONE]，U3 的 54 组完整与流式报文仅对应 usage 块区别于成功样本。测试本身比较完整事件，日志仅记名称、结果和长度。样本明文及断言均为虚构数据。

## 双向定位

表中数字均为相应文件行，工具与标签公共构造见 wire.py 1–29、91–109、131–166、220–233、268–289。以标签前缀在 audit.log 找两次命中的所有行，再按 attempt-4.log 样本名反查。共用收尾见 matrix.rs 425–431。Q1 对应客户端、Q2 对应流、计数与直接上游协议、Q3 对应下表及质量记录、Q4 对应原件摘要与再评审条件。

| 清单 | wire.py | client/tests/matrix.rs | 每路 | 主要区分 |
| --- | --- | --- | --- | --- |
| C1 | 30–40 | 166–185 | 9 | 多候选、结束后继续、空选择和缺尾 |
| C2 | 42–60、67–73 | 186–201 | 10 | 同层 id 与 function.name 重报只留启动和第一段，null 可继续。末次预览后取消，下一次相同载荷仍成功 |
| C3 | 61–64 | 202–213 | 3 | 先看到思考、正文，再发工具。类型错时两项、原因错时五项 |
| F1 | 248–260 | 298–328 | 15 | 三协议整包、等义流和根错误 |
| U1 | 75–84 | 215–255 | 4 | 分段扣减、零、别名、总数与成本 |
| U2 | 85–88、110–114、167–168 | 256–296 | 6 | 坏块只保留第一笔，两个协议对输入的解释不同 |
| U3 | 220–265 | 298–335 | 108 | 每协议 18 组坏用量，整包和流式，完整预览和确认分别断言 |
| M1 | 115–121 | 337–344 | 8 | 隐藏块不公开，拒绝错误签名类型 |
| M2 | 122–129 | 345–353 | 6 | 空对象延迟至关闭，非空对象立即发布，封口后空增量同样拒绝 |
| R1 | 169–177 | 355–423 | 8 | 阶段与身份、done 后快照不得新增块 |
| R2 | 178–183 | 355–423 | 4 | 工具和正文各自重复开启、条目号变化 |
| R3 | 184–195 | 355–423 | 10 | 简版、逐块确认和标注绑定 |
| R4 | 196–205 | 355–423 | 6 | 逆序、无索引次序与有索引规范次序 |
| R5 | 206–212 | 355–423 | 7 | 终帧位置、截断分类、冲突帧不发布用量 |
| R6 | 213–218 | 355–423 | 6 | 名称、调用号、参数空白、空串封口和后续哨兵 |

## 过程与限制

1. attempt-1.log 使用 history/prepare-1.py、history/run-1.py、history/matrix-3.rs、history/read-3.rs。构建成功后硬编码旧 deps 布局，未找到库制品，没有发请求。attempt-2.log 用 history/prepare-2.py 和新版 run.py，从 Cargo JSON 找到制品，探针只传 SDK 自身目录，未得到预期导入错误。没有保留该次 rustc 诊断，不对错误码作推断。两次回溯中的本地目录脱敏为 AI41-D1。
2. attempt-3.log 采用 history/prepare-3.py，将 Cargo 列出的实际依赖目录全部传入，确认误引上层才失败。历史两件 Rust 代码两路通过，详见 audit-3.log。quality-3.log 提示示例 main CC 12 和两个只转发布尔标记的包装函数重复。提取可独立说明的结果处置，按调用方式表达协议。中间版本 history/matrix-intermediate.rs 在 quality-intermediate.log 的 check CC 10，改由统一的成功结果检查负责费用断言。未改变期望。当前版重跑后保留 attempt-4.log。
3. quality.py 复用经摘要核对的 Crapper fdd0c013、Dryer ad371d46 和 Mutator 264dc965，在独立副本扫描三个客户端 Rust 文件。quality.log 中最高 CC 9，Dryer 0.8 以上候选为空，Mutator 仅枚举 46 个变异位置。未采本轮行覆盖，未算 CRAP，未运行正式库变异，不沿用旧高值代码的通过结论。
4. 每个业务样本使用独立新调用，未验证进程重启、并发、恶意服务、真实账号、账单、授权与工具执行。第二条线路同时改变了分块和部分协议事件名，不能单独归因。回环验证首个外部可见差异，不能替代内部不变量证明。没有运行工作区或四端。设计中“保留”的旧用例属实施复验清单，未声称本次覆盖原库全体断言。

## 冻结设计与裁决

**AI41-D1 设计通过，实施仍在进行。** 2026-12-27 UTC。作者 decoder_debt 先核查设计和客户验证，/root 核对同版 001–017、迭代过的客户端与验证 018–030、原始质量报告 031–033 和 d64e33e16 的源码 034–040。四个新建独立评审 ai41_a136、ai41_b136、ai41_c136、ai41_d136 按名额分批阅读同一卷 40 件，均明确通过本机等价整理范围。五份判断逐项对应 Q1–4、C1–3、U1–3、M1–2、F1、R1–6。无产品界面改动。入仓文档改用相对导航并更新评审状态，原始候选保留在卷内。

1. A1、C-L1、D1。采纳失败整包也核对记录器用量的意见。Chat 缺停止原因时可先发布有效用量再失败，不能把所有协议错误的计数一律归零。实施前用旧版独立实验固定行为，改动后须复验。
2. A2、B01。保留进入终帧前的工具集合基准。此前未出现工具时，单一终帧首次给出两个合法工具的流式和整包回复均应能交付。若已有工具后又补未知项，仍按原规则拒绝。实施前后对照。
3. A3、B02、C-L2、D2。只改一小时缓存分桶为负，保留五分钟分桶有效的对照。客户端维护者扩充样本时同时核对成本、空参数和取消断言是否仍绑定预期样本。结构化截断、排队取消、断流与限额仍须按影响复验。
4. B03、D3。回环限定本机受控客户端。连接间检查期限、单次读取超时和退出后核量没有提供不受信服务的全局限额。运行维护者在开放并发或外部输入之前另核回收和硬上限。

## 实施前复验

AI41-I1/probe 使用同一冻结 SDK，增加三组行为检查，补齐全部失败整包的完成记录用量断言。两种响应封装各 213 项，均完整通过，另各实跑示例三次请求。R6_two 有四个可见事件，R6_two_full 返回工具提案。U2_hour_bad 在首个事件前失败。F1_c_missing 返回协议错误，仍记录输出 7。见 AI41-I1/baseline-more.log。此处只核实旧版基准。

## 归档

R2 归档中 request.txt 包含完整原件和行区间，manifest.txt 提供逐项索引。客户复跑时按卷内标记还原 001–017，保留相对路径。独立回执各自记录 UTC、身份、覆盖与限制。后续实施前对照单列。

```text
145b315c8032c639c12aa9684dd4b3765d69ee43ecf1aadc0707825e1400fe7c  AI41-D1/request.txt
f5973221710b9fa21b763dc14b1a7aade0e994c12cc4fdb1d76bc32fc1e3b551  AI41-D1/manifest.txt
d8334ddd8d65fdf874d38b0408f4a21d9e651507726b25fbe89784eea29ab8e0  AI41-D1/self.md
ff58c724b488356f723497e7d7264ca2b9a79b054e3da8700b9fa6ac1747b56b  AI41-D1/assembled.md
106ec54e8083cb099f0232838b3f3463efc6ae689e04fb143aa7a8b25febf1cd  AI41-D1/design-a.md
be44f9b811815502ac32fdd9da3c7fc28edee25343bb814e4d52b8ed05486614  AI41-D1/design-b.md
54aa1996b2af0f36631ef9ffe00749e77db054f98820972424fe323a9b3eb402  AI41-D1/design-c.md
aa318b272781ca0f78e5afdba2074874d70e07e5674e8c6f266ad065d2fffe02  AI41-D1/design-d.md
93277546983e21472640b3a2147c4e38951453a3ad261be181b8a126619cf2ee  AI41-I1/baseline-more.log
7710d81c5e4460634767fb80cdf48de33868c45170f984e66721bf4e030dbde1  AI41-I1/probe/client/tests/matrix.rs
ea8cfdc6b188f7d5ce5b333c9fb6463fcdc1e5328b33e715c177bae55d6c1719  AI41-I1/probe/wire.py
```

## AI41-I1 与 I2 · 解码器实施复核

[正式设计](../../design/ai/41-decoder.md)对应 Q1–4。两次均先由作者自评，再向不继承对话且未参与候选工作的 Codex A、B、C、D 提供相同材料。三个名额并行，第四人随后独立复核。下表中的任务名按 A–D 顺序对应下方同名回执。原件位于 R2 评审归档。manifest.txt 的序号、路径、摘要、完整行区间和长度与 request.txt 内的分隔行对应，回执逐项列出职责和风险。

| 实施轮次 | 范围 | 结论与处置 |
| --- | --- | --- |
| I1 | 001–087，ai41_i1_a142 至 ai41_i1_d142 | **未通过**。作者初评和 A、B、D 通过，C 指出 005 第 15 行把共享计数器支持的分次输入误写成 Responses 的行为。作者核对事件入口后撤回原结论。 |
| I2 | 001–099 和同轮补件 100–102，ai41_i2_a143 至 ai41_i2_d143 | **五份明确通过**。006–013 和 089–090 为最终十件，005、014 只供比较。修正文档并增补公开行为断言，生产代码未变。A、B、C 要求补原始覆盖记录，向四人提供相同补件，逐份闭合。 |

- **行为比较。** 新旧隔离 SDK 各运行两种传输的 213 个合成样本和两组各 3 次示例请求。432 次的比较摘要相同。核对错误前缀、记录器、请求字节和工具确认，误引 Agent 得到 E0432。HTTP 定向测试同一制品分两组 77 和 62 项，另有用量与队列 3 和 1 项，格式和定向严格 Clippy 通过。旧版与新版材料、验证程序和执行结果见 I1 的 015–065。
- **用量修订。** Chat 可分次接收输入和缓存量。Responses 进度中给出 30，终态只有命中 8、总量 37 和输出 7 时，输入仍未知，只发布一次用量。同一终态含输入 30 和命中 8 时才得到 22。092 第二次复用旧制品，已排除。093–096 重建，核对新 ID 后复验两项及其余十项。100–102 用同一制品和两份原始 profile 重新导出，逐字节相同。仅用量测试文件的 331 个唯一可计行全部命中。
- **Q4 质量。** 064 中生产测量项从 69 到 107，旧局部函数未单列。最大圈复杂度从 38 到 9，拆分职责使总值从 523 到 582。I1 测量的 265 项最高 CRAP 为 9.0469，I2 新测试单列为 1。066–087 的 12 个定向变异中，首次有 59 和 95 幸存。补上参数封口与空白响应标识断言后两者均检出。
- **保留限制。** Q4a 的 13 个未命中生产行、未测分支和未选变异由 AI 维护者在改动槽位、身份、顺序、限额或用量规则时再核。Q4b 的 Dryer 0.8 命中 013 第 9–11、62–64 行，事件名和字段不同，保留独立字面样本以发现键名错配，协议扩展时复查总复杂度和同形样本。Q4c 由构建负责人在输入变化时隔离目标或强制重建并核制品。真实供应商与四端仍按产品清单另验。

```text
5c699985ab817db63e9402cdc87d9a977689aaa9e912b4efdea2316b1da1b3f4  AI41-I1/request.txt
577640fffa179cf707bc36ac79cd663c01c818ec3f6fb28c8cadc7066fb59c80  AI41-I1/manifest.txt
1af52982fab2931b38706157346841c8ff2ecf900255b16f46b616896087a2fe  AI41-I1/self.md
7cb22645b953286a8105b8c099aedc7ec5ab2f9623dfef920a781d015946e662  AI41-I1/implementation-a.md
76a1148d432b6e75499842acab2d2a6855b7ec66c45ef46a4572786349147065  AI41-I1/implementation-b.md
8dde3db814f670434ee64c940aabd7696a8d14890c8ce84b0ab9cc85593c50d7  AI41-I1/implementation-c.md
d896bef4fa04a19f144dc8e306cee1687dfbd96dfd8a9dba8e4e88fbb99b06a5  AI41-I1/implementation-d.md
173991b666104919910c20b8e39bbcb178ee84f771cb94370b205bdc45fd62ed  AI41-I1/evidence/SHA256SUMS
52482d9c217166cddf7c6be8f6faaaebea06f16f03dccbad447cac7fd8ed0e89  AI41-I2/request.txt
2c0ab1769863ac3266f3e06d4effaa0768de8770be8b247e6111639f8a5e708b  AI41-I2/manifest.txt
e0e0d0a412a29b73dfd9eedebc369327b32b967afcc1ca55934e6a859763d499  AI41-I2/self.md
c59e8645ed88a048080879494764d98fb5ee3c4cb8a0833c0c026caaef2630e3  AI41-I2/implementation-a.md
8a5f560531281bbe662f6034e4c5265c64232761720ccfd7f1453c77c8907b1c  AI41-I2/implementation-b.md
9ee7e69f59998b2ab1bc41e893e1abdfd37d4dede9e92c8f9f2e59a18b99ed26  AI41-I2/implementation-c.md
37e3a49549938e16685aaa09a7eab18e35a58f314dea9115e1f3e5df13b4fa62  AI41-I2/implementation-d.md
af453fc98f83fe6d9840d66aa064c69851f664c5b5462ed925047a058fffe9ae  AI41-I2/evidence/SHA256SUMS
e4e0ee848c6027272a949f7780ee69bb362b8fa323dbd4ec312658cf26cfa645  AI41-I2/supplement.txt
5ce35ba0ee17b6bf48f10637a22649e42caab993bdabd587f51eacbc8f0caf95  AI41-I2/self-extra.md
```
