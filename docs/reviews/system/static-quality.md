# QUALITY-01　历史 Rust 源码静态复核

本次只看 rust/main 已提交的 31cac9ac4293fa292fc57fcd2cac6a943d28f9d3，src 树 5b5a3c9ec4eb41800a530cf3a5024b316912d1d6。未纳入在途工作、tests/、examples/、其他仓库。下列数字用于确定复核顺序。没有执行目标程序、界面或测试，不能单凭指标认定存在缺陷或验收通过。

## 结果和边界

固定 [crapper](https://github.com/unclebob/crapper/tree/fdd0c01387e4211c74b23c2cdd11c06d90883838)、[dryer](https://github.com/unclebob/dryer/tree/ad371d460854b937039410d2c3889a4da94a753a) 的原版 CLI 逻辑。本地运行时把两个工具的在线解析器获取函数切换到 PyPI 的 tree-sitter 0.27.0 和 tree-sitter-rust 0.24.2。未改动计数、规范化、候选筛选与评分算法。未验证默认在线语法包是否给出完全相同的结果。

- 155 个 .rs，33,258 行。逐文件显式传入两个工具，含 src 下的测试文件。Rust 语法树均无解析错误。静态语法树的 1,459 个 function_item 中，两个工具同样跳过内联 mod tests 中的 40 个函数及两个块内嵌套函数。未展开宏和条件编译，嵌套决策会计入外层。本轮没有逐行评审全部源码。
- crapper --no-coverage 得 1,417 项。按测试文件路径、外置测试模块、函数和祖先的测试属性分出 348 项测试相关函数，其余 1,069 项有 180 项 CC ≥10（其中恰好 10 的 26 项），54 项 ≥20，18 项 ≥30。另有 7 个测试相关项 ≥10。只分离整个函数，函数内部的测试分支仍计入。CC 是 1 加 if、循环、match 分支、? 和逻辑与或。覆盖率与 CRAP 均为 N/A。按 CRAP = CC² × (1 − 覆盖比例)³ + CC，即使满覆盖也无法使 CC ≥10 的函数达到严格低于 10 的目标。CC 较小仍可能需要补测。
- dryer --threshold 0.8，保留默认至少 4 行、20 个规范化节点。1,091 项过规模门槛，含 307 项测试。结构指纹 Jaccard 相似度至少 0.8 的有 28 对，含 2 对测试。16 对得 1.0。评分忽略部分名字与字面量。它不等同于重复行占比，也无法涵盖函数内部和门槛以下的重复。metrics/dry.edn 保留原始分数和位置，D01–D28 按其顺序编号。
- 在仅计非测试标签函数时，CC ≥10 的 AI 有 38 项、Harness 56 项、HarnessWork 27 项、Hosting 30 项、其余 29 项。先查会改变授权、数据和用户判断的路径。纯分派与逐次传播错误的高分需按职责判断。

## 可独立验证的风险

**Q1　流式预览可能把不连续文本显示为连续内容。** src/ai/invoke/assemble.rs:47–63 接受单块至 1 MiB、合计至 8 MiB 的文本。经 src/agent/drive.rs:271–276、src/harness/runtime.rs:252–255 到 src/apphost/service.rs:204–209 时，只有本次累加不超过 262144 字节的块才写入草稿。依次给出 262143 个 a、BC、D，在提交前读取草稿，按代码会得到 a…D，完整答复为 a…BCD。若 CLI 此时已打印草稿，src/terminal.rs:53–59,109–121 的前缀判断在提交时失配，可能重印全文。建议由 AppHost 保证草稿始终是可确认文本的 UTF-8 前缀，首次截断后停止追加，提交和中止时清除截断状态。用外部适配器验证三块、跨界中文、取消及下一轮重置。检查 CLI 不重复输出和各端能区分预览与确认记录。

**Q2　TUI 超限输入可被静默丢弃，CLI 先分配再检查。** src/terminal.rs:265–299 的粘贴或字符超过 16384 字节时落入空分支。输入框已有 abc，再粘贴 16382 个 ASCII 字符并按 Enter，按代码会提交 abc。src/clients/mod.rs:11–18 与 src/apphost/service.rs:295–303 看到的均是旧输入。CLI 的 src/terminal.rs:95–103 先用 lines() 读完整行，队列容量 8 不能约束单行。建议客户端统一限制说明与超限反馈，避免无提示发送旧输入。CLI 应限制暂存空间，拒绝后消费至本行结束，避免尾部被当作下一条命令。须核对 trim 前后的语义，避免改变已承诺的输入行为。验证 16383/16384/16385、中文跨界、窄屏、退格恢复、空行、粘贴换行和后续有效命令。以上均是静态推演，未做 UI 实操。

## 高复杂度路径

|编号|位置与 CC|建议拆分依据与保持条件|
|---|---|---|
|Q3|src/ai/http/decode.rs:447–552 event 68，src/ai/http/decode/responses.rs:525–631 response_event 45|前者含 27 个 match 臂及 25 个 ?。447–467 先校验通用帧，468–548 又解析 Anthropic 事件并维护块状态。472–480 与 481–548、504–511 与 512–524 分别按同一标记两次分派。Responses 的 532–548 和 549–629 同样先按类型选形状再分派。按各协议在入口把原始字段收束为私有事件，再由现有唯一状态机应用。保持非法字段、未知事件、乱序 delta、重复块和结束顺序的拒绝语义。|
|Q4|src/harness/session.rs:145–324 Session::append 48|145–174 负责所有权、幂等和容量，175–292 计算状态与队列动作，293–324 保存及发布。83–96 重放也走同一入口。拆出状态转移时必须保留 240–246 拒绝时记住已过期提案的效果，以及 298–305 保存失败回滚和失效标志。验证重复批准不再授权、时钟回拨、写后失败与重开恢复。|
|Q5|src/harness/plugins/resources/skills/scan.rs:267–363 tree 44|根身份、遍历、规则预算、读取与回访同处一处。将 304–344 的目录内容决策和 351–361 的最终核对分开。保持整次共享计数、取消检查、首次 SKILL.md 截止、目录替换拒绝和 Complete 的发布时间。|
|Q6|src/hosting/isolation/process.rs:265–382 drive 44|281–338 运行状态和结算原因选择，339–368 回收与排流。将选择原因从副作用中分离，保留唯一 child 所有者和结算优先顺序。覆盖同时退出、取消、超时、126/127 未确认执行、读错误及未清理完成。该分数含两处 cfg(test) 钩子中的判断。|
|Q7|src/harnesswork/custody/index.rs:41–151 latest 38|42–69 头部与身份，70–119 分段校验，120–150 下界与历史恢复。先与在途改动核对，保持错误顺序、单次增量读取、尾部不完整与历史不匹配的区分。|
|Q8|src/terminal.rs:177–302 tui 34|194–258 追读与渲染，259–300 事件与提交。优先把 Q2 的输入变更和反馈做成可独立检查的决策，保留终端恢复守卫及真实窄屏检查。|

## 逐对核查

|候选|语义与处理建议|
|---|---|
|D12，1.0|src/harness/plugins/manifest/mod.rs:119–124 与 resources/package.rs:96–101 使用同一 valid 和 Source::Builtin。保留两套解析入口，标签核验与来源构造可由私有构造函数负责。另见 manifest/mod.rs:101–107 与 resources/skills/selection.rs:6–14 手写来源复制。核实是否刻意限制 Clone，避免扩大公开面。|
|D18，0.925926|src/harnesswork/goal.rs:165–170 与 ledger.rs:9–14 对同一 Scope 等标识采用相同 128 字节、首字符和 ASCII 规则。可由 HarnessWork 内部统一规则，验证 0/1/128/129 字节、首点、非 ASCII 与重复工作标识。|
|D20，0.923077|src/harnesswork/ledger/attempts.rs:12–18 与 rebuild/check.rs:27–33 都按序号定位再核对完整回执。可共用私有切片查找并由各调用方映射 Foreign 与 InvalidHistory。保留活账与读回的独立来源核验。验证同序号异账本、越界和正确回执。|
|D13，1.0|src/harness/session/inputs/journal.rs:30–34 与 storage.rs:94–99 的 ASCII 1–96 字节规则完全同形。输入、操作者与会话、操作的业务身份不同。仅在同一字符集规则必须共演进时共享词法检查，分别保留领域判断。|
|D21，0.896552，D02，1.0|src/hosting/workspace/create.rs:63–69、git.rs:159–165、discovery.rs:83–89 以及未命中的 edit.rs:47–52 可在 workspace 内共享取消判断，保留错误转换及实际检查时刻。src/agent/drive.rs:100–106 所在的 Agent 另有失败类型，不能反向依赖 Hosting。|
|D03、D16，均 1.0|src/ai/http/tests/{outbound,request_headers}.rs:3–9 重复实现了请求头提取，宜下沉同一测试模块。src/hosting/workspace/create/tests.rs:19–27 和 edit/tests.rs:23–31 可复用一次性 checkpoint 操作，但两个线程局部槽和步骤类型须隔离。|
|D01，1.0|src/agent/drive.rs:24–33、40–53 仅入口边界不同，已经共享 start。保留外部意图及唯一执行循环。|
|D04、D05、D15、D17、D19|MIME token 允许加号、上限 127。Method 名称上限 64。HarnessWork 标识上限 128。跨包相似掩盖了契约差异。|
|D06，1.0|src/ai/response_json.rs:48–53 与 src/foundation/json/decode.rs:25–30 同为 JSON 空白跳过。两者预算累计、数值保真与错误契约不同。以边界样例交叉验证，避免替换整套解析器。|
|D09、D10、D14，均 1.0|三个 Drop 同样显式解锁，分别管理目录、会话标记以及工作区锁。共用释放手法不能成为合并锁生命周期的理由。保留异常退出与被动描述符继承的回归检查。|
|D07、D08、D11、D22–D28|十对 Error::source 映射。各错误保留不同来源链，抽象会掩盖具体错误归属。|

## 后续大模块验证

1. 在同版干净隔离副本按模块选择一次契约和故障用例，已审核安装 cargo-llvm-cov 后导出 target/coverage/rust/lcov.info。核对提交、feature、目标、时间、测试退出码、文件和行命中，再用 crapper --use-existing-coverage 加目标路径。工具会把缺失映射记成 0%，这类项保持未知并先查映射。直接核对每项未舍入分数是否小于 10。
2. 审核并固定 [mutator](https://github.com/unclebob/mutator/tree/264dc965fa79b60942018143e7e323b517635a69) 与其相邻目录 crapper。在同版独立可写副本先 --scan 目标文件，排除测试辅助代码，复用有效覆盖率。使用 --use-existing-coverage --max-workers 1 --test-command 指定可发现该行为错误的离线测试，分文件核对。确认原件及工作副本基线通过。单列未覆盖、存活、等价、编译失败和超时。超时虽可能被工具记作杀死，仍须定位。测试或依赖变化时复核缓存，必要时只在已选范围 --mutate-all。不得在在途工作区运行。此轮未调用 mutator、cargo 或实测覆盖率。
3. 每个真实问题先以外部消费者任务复现，再锁定行为、改动和复验。按仓库设计与实现两轮三方流程处理。此处只提供静态筛查材料。

## 判定与复现进度

**未通过。** Codex 分析作者 /root/quality_scan 先做静态自评。DeepSeek 和 Kimi 独立审阅同版报告、圈复杂度表的高值区间、28 对候选及对应源码节选。两方都将 Q1、Q2 列为阻断，当前没有产品层面的质量通过结论。两个模型通过 MCP 读取文字，没有看过实际界面。完整扫描数据、工具来源、命令及自评分别见归档 QUALITY-01 的 metrics、REPRODUCE.md、DOWNLOADS.sha256 与 SELF.md。报告的静态输入不含后续在途修改。

- Q1、Q2 由 UX01 验证。后续使用合成适配器串联 CLI，实测超限后先追加的草稿与实际记录不一致，重印了 262143 个字符。TUI 用已有 abc 加超限粘贴，原会话记录只提交了 abc。CLI 的 8 MiB 单行导致进程峰值增加，Linux 默认终端还可能在程序收到数据前截断长行。Kimi 提到极窄终端布局风险，实测 46×3 的文本侵入输入行。需逐层修复并复验实际设备输入、真实反馈及后端接收内容。
- Q3–Q8 及重复候选按各自责任包的变更复核。保留不同来源、错误和资源寿命之间的隔离。优先定位共享的领域规则，不能因相似度高而合并不同权责。覆盖率、变异、后续版本与非 Rust 文件均须另验。

下列路径相对评审证据归档。mcp/index.md 可反查逐次请求的正文、指令和回执。摘要按字节检验。

```text
f5d086f3b0e3631b0205928d54d1a44d68202a796d863325b307ce31d0e9d240 QUALITY-01/request.txt
9e63e1125300b7dad9e204972f0c41a87704ab86a148d205495aa2386812779c QUALITY-01/mcp/request-01-deepseek.md
   2026-12-26 12:30:54 UTC -> 2026-12-26 12:31:49 UTC returned 75f78b2750d991ab61020e765bbd0407211c7d0d3999f73f1d7c04464779fde6
3d8a2f6c007170eb21594385a0b870b0fe97d22c7e3386779e5a6306a54a51c8 QUALITY-01/mcp/request-01-kimi.md
   2026-12-26 12:30:54 UTC -> 2026-12-26 12:33:07 UTC returned 75f78b2750d991ab61020e765bbd0407211c7d0d3999f73f1d7c04464779fde6
```
