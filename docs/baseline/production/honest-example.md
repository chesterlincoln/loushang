# CP05 · 直接运行 Coding 示例时的成功判据

[设计候选](../../proposals/honest-example.md) · [修复方法](../../design/production/02-coding.md) · [证据归属问题](repair-proof.md) · [产品目标](../../PRODUCT.md)

第三方照着示例运行一个临时修复，常用退出码决定能否继续。C-05 要求示例自己识别失败发生在哪一步。排查范围是 F06 与 P06.1、P09 的这一项消费路径。普通仓库、独立检查者、真实模型及安装验收仍开放。

## Python 依据

2026-12-26 UTC 核对 zhnt/loushang 指定工作树 `lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f`。以下位置相对 docs/internals，公开文档目录无本地差异。未读 Python 测试、示例或实现，未实测 Python。

- strategy/strategy.md L5–17、glossary/loushang-product.md L311–315、architecture/architecture-overview.md L20–26 和 architecture/subsystem.md L401–445 要求可验证交付。Coding 解释领域产物，Agent 拥有循环，Harness 治理执行，HarnessWork 单独记录履约事实。
- architecture/harness/workspace-execution-boundary.md L5–24 将受限进程执行与产品层的审批、结果投影、提示分开。architecture/coding/method-facts-contract.md L5–31 保留方法和步骤身份。
- 已接受的 architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md L5–11、L40–45 强调保留身份、生命周期、实际结果和必要依据，回放不恢复执行授权，实施仍不完整。所查资料没有规定 Rust 示例的成功退出条件。本例据 Rust 的 repair.v1、C-05 及下述反例制定，不改变两版的工作协议。

## 旧版反例

冻结 Rust 提交 `4331b971a65faa9802fa60d3573c27000de169bc`。按分层脚本选取 ai、agent、foundation、harness、hosting 和 production，单独构建库。将 examples/coding.rs 原样作为干净下游的 main.rs，SHA-256 为 `f382bff1af1bb51c758b541c1aaf573825b3fa54a01e97ac60744d1f47a22c25`。不混用在途修改。Linux x86_64、rustc 1.100.1、bubblewrap 0.12.0，固定程序 /usr/bin/cmp。两次运行同一制品，SHA-256 为 `3d08cc3447b83e2bba473f45a39f977cc1d1aff14ecca06a3d6dc0239fc075bf`。

| 直接运行条件 | 实际检查和写入 | 终态与退出码 |
| --- | --- | --- |
| 沙箱无法建立命名空间 | 两次 workspace Isolation，中间仍返回 Written，记录 11 | Changed，无基线和复测记录，退出 0 |
| 宿主允许原 bwrap 隔离 | cmp 报首字节不同，写入 wrong → fixed，同一检查通过 | Verified，记录 7、11、15，退出 0 |

原件在 R2/CP05-D1 的 red.log、red-run.log、red-host.log。沙箱暴露了退出码误报，工作投影正确地保留 Changed。不能由此推定产品在该条件下也报 Verified。

## 具体原因与边界

1. examples/coding.rs L68–108 只传播调用层错误。成功返回的 Outcome 可能带 failed，循环打印后继续，结束时固定 success=true，打印 Work 后返回成功。scripts/check-layers.sh 另有 check_result 检查成功输出与引用，直接运行示例时没有这道检查。
2. src/harness/governance.rs 的 Run::handle 可能返回拒绝、观察、执行结果或调用错误，取消时可能已写结束记录。src/harness/session.rs L243–320 中批准与执行中的中断另有约束。不能在报错后统一补一条成功结束或重试。
3. src/production/coding.rs L105–200、L266–347 区分失败结果、基线和净变更，正常结束前即使复测通过也不能报告 Verified。src/hosting/isolation.rs L23–36 将部分程序不可用情况归为 Isolation。isolation/process.rs L172–185 仍以退出是否成功判定 Failed。单一失败位不能识别检查原因。cmp 的输入不存在和两个文件内容不同均可能非零退出。
4. [CP02](repair-proof.md) 还有 F08 写后混入、检查启动凭据和来源连续性问题。这里仅能在受信命令、私有合成目录、无并发改动的假设下验证示例自检。C-04 未通过，依赖它的正式示例修订及验收均未开始。AG-02 联查限定在同提交 examples/interrupted_stream.rs 的协议错误和监视终态，不替代 Agent 评审。

## 临时示例的故障语义

D1 下游的 Owner 沿用默认 notice。冻结库 src/harness/governance.rs L43–46、L232–251 在执行未知或结果未能确认时提示重开会话。D1 的 main.rs L19–34、L142–185、L207–217 将提示原样转述，随后关闭临时目录。本例无法兑现该指引。另有几个地方直接传播错误。相同的 Io 可能来自不同提交，后续的结束、报告或释放错误也可能替代首个失败。

在 R2/CP05-D2 以同一份已核对的 D1 库和下游源码副本复现。只在测试副本的宿主回调和调用边界加入故障点。临时目录始终在试验自建的私有父目录中。将会话目录改成仅可读和进入，令后续真实存储写入失败。另以改名破坏两文件报告前提，用含一个自有文件的只读子目录制造清理失败。不改动日志、SDK、真实用户目录或现成回执。每次结束后试验进程检查残留并单独回收。

| D1 试验 | 观察 |
| --- | --- |
| 在首次检查批准后阻止结果落账 | 返回 Unresolved，仍提示重开，本次临时目录已释放 |
| Begin 或 Assistant 提交失败 | 两者都只显示 Io |
| 基线隔离失败后再出现 Finish、报告或清理失败 | 单项故障分别只剩 Io、项目文件集合不符或清理错误。叠加时只剩清理错误 |
| 非 UTF-8 参数 | 参数读取 panic，退出 101 |

以上见 red.log 与 red2.log。首次组合注入的目录权限改变过早，阻止了测试夹具自身创建受限子目录，未计作程序结果。改为预置子目录后再触发权限变化。D2 另在宿主用原有隔离命令取得真正的 cmp 差异，批准写入后才阻止结果落账。post2.log 里实际文件已改成 fixed，因此错误必须区分写入本身与结果记录未知。临时示例的失败处置不适用于持久宿主。

## 结果显示故障和提前停止

R2/CP05-D3 的 red.log 以 D2 原件另编译试验副本。试验只在宿主插入时点记录、故障和报告入口计数。先让读取结果与审批预览正常显示。隔离不可用时只把首次 verify 结果重定向到 /dev/full。退出 1、Finish 为 false，但诊断只有基线阶段的显示失败，已返回的 Isolation 消失了。D2 在检查工具结果之前先写标准输出，这次写失败直接结束了该步。

另两次在提交 Begin 前和首次检查批准后分别限制会话目录写入，仍允许进入项目。前者返回 session Io，后者返回 Unresolved。两次均未进入文件报告。D2 只在正常结束路径和手工指定缺程序时报告，导致能读的现场没有显示。D2 的 post2.log 中额外读回只说明试验人员观察到了文件内容。检查未知结果必须分别验证示例对使用者的输出和试验自身的读回。
