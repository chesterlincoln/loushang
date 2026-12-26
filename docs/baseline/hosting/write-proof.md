# HOST08 · 已经写入的改动和随后通过检查的文件

W-03 · [公开提案](../../proposals/write-proof.md) · [评审](../../reviews/hosting/write-proof.md) · [任务 A/B](../../acceptance/product.md)

用户只批准改价格文件。替换后另一个编辑者变更税率输入，或修改检查脚本。即使下一次检查通过，用户也需要知道原批准对应哪一份输入、哪些字节已写入、复测与原改动能否对上。[J27、J31](../system/practice.md) 要求真实差异归属和当前版本的可核查证据。本节点限已明确准入的既有文件单次替换，含精准编辑生成的 Write。普通仓库、多文件、新建、撤销和真实命令还需后续联调。

## 上游与分工

2026-12-26 核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，该工作树 docs 干净，与 R2 起点相同。仅查 docs/internals 的文档和公开契约。

- strategy/strategy.md、glossary/loushang-product.md 与 architecture/{architecture-overview,subsystem}.md 区分可验证交付、产品语义、工作履约和本地机制。架构约束 Hosting 不反向依赖产品。下列路径相对 architecture。
- harness/workspace-{operation,tool-pack,path-mutation}-boundary.md 将通用文件操作、差异和规范路径协调交由 Harness，产品安排工具和策略。上游 Hosting 侧重进程。Rust 依 [S05](../system/upstream-scopes.md) 由 Hosting 执行本地受限替换并出具证据，Harness 核准意图并结算，Coding 比对验收，HarnessWork 引用来源。
- harness/multiagent/workspace-collaboration-and-git-handoff.md 的仓库锁和分层指纹覆盖 Git 交接。decisions/accepted/ARD-005-resume-continuation-commit.md 将工作区复核、恢复绑定和执行授权分开。上述文档未给出与 Rust 完整输入指纹互通的写后证明格式。本提案以 R2 的并发反例为依据，不推断 Python 运行时行为。

## 现状和反例

Rust 基准 `31cac9ac4293fa292fc57fcd2cac6a943d28f9d3`。在 `1ad127e76312b81039b3e09a4549603769bc00b3` 重新逐文件核对 Hosting 和 Coding，相关源未变。核对 [W01](../../design/hosting/01-workspace.md)、[HOST02](../../design/hosting/03-identity.md)、[工作区](../../../src/hosting/workspace.rs)、[Coding](../../../src/production/coding.rs) 与 C-04。W01 是旧设计名，整改项 W-01 另指私有状态排除。

1. **W-01 未闭合。** Workspace::open 只收根、授权清单、命令。合成 state2/old.json 显式授权后仍进入 files 和 Check 预览。试验无真实状态、无外发。不能靠本节点输出摘要消除访问风险。限在可信方事先排除所有状态目录的独立夹具验证，联调必须重查准入、访问和执行边界。
2. **W-02 有可复用能力。** 对上述提交独立重跑 workspace_identity 的 13 项和 workspace::tests 的 6 项。含并发打开、跨进程旧新文件锁、输入重叠、取消与放弃、持有者退出、替换后同步失败。非阻塞锁争用立即 Conflict。协作锁不约束外部编辑器，末次核对后至替换前的窗口仍在。跨会话实际授权、W-01 接入后的混合访问和最终窗口保全须另验。W-01 → W-02 → W-03 依赖仍适用。
3. **F08。** M3 修订 只按代码推导归因风险。当前 Write 重新核准整个输入，Written 给出目标前后摘要和差异。[HOST03](../../design/hosting/04-git.md) 另有最近目标见证，不能代表其他输入。Coding::perform 仍把 execute 返回后另取的 fingerprint 作为 output。project 以此连接后续输入。
4. **新增实测。** 独立工程保留该提交 Hosting 原代码。执行后先留无干扰指纹作对照，在后读前用屏障放行外部写者。无干扰一组指纹一致。分别改目标 price、另一输入 tax 和 check.sh，三组后读均异于对照，却都等于随后 Check 计划的输入。实证到 Hosting 公开调用序列，未运行 Coding 投影、命令或模型，未复现虚假 Verified。

[HOST05](../../design/hosting/06-edit.md) 可以归入同一 Write。保留 [HOST07](../../design/hosting/08-read-fault.md) 的采样失败分类。独立的 [HOST06](../../design/hosting/07-create.md) 会改变输入集合，不能复用该证明。检查生命周期仍走 [HOST01](../../design/hosting/02-lifetime.md)。H-07、C-04 必须以持久来源和真实检查验证失效路径。

## 独立原型补验

D1 对发布对象复用一般输入检查。父目录同步后为新文件增加硬链接，或同时改变普通执行位并将正文换成无效 UTF-8，两个用例都已知对象违反批准条件，却都报 `Unavailable(Denied)`。用户失去了“已知冲突”与“无法核实”的区别。不能把所有 Denied 统一改成冲突，读取权限不足和无法解码仍不构成有效正文采样。

原型还需区分两种身份。即使发布句柄只余一个链接，原名也可能指向同文新对象。D2 只允许目录项检查否决匹配，不采用该项的身份或内容补证。另在独立消费工程从冲突开始重做准入、批准和现场比对，检验两种输入集合、锁释放和误引上层。上述范围未改变 W-01、W-02 与正式 C-04 的依赖。

D2 还存在组合故障。取样时长度改变，第二次句柄检查已经看见，随后查名失败会使结果降为缺证。同长度的有效正文已知不同，后续句柄查询失败也会丢失这一事实。两例在隔离副本注入故障复现，均保留写入事实。另有带特殊权限位的目标仍能制订替换计划，但替换只复制普通权限。D3 为单文件 Write 加入预先拒绝条件，并把各次成功观察到的冲突与其余错误分开处理。

示例的失败分支还需要正反两种证据。用同一段脚本给缺失现场同时加入首次核对相符提示，D2 仍返回成功。D3 改为显式失败，且独立核实移出内容、原名未重建和锁释放。合成审批只验证调用顺序，不代表真实批准与持久结算。

## 从 Git 见证到写入证明

[HOST03](../../design/hosting/04-git.md) 只为最近一次确认写入保存一份目标见证。D3 先由 Git 读发布句柄，再由回执读一次。第一处已经识别出额外链接，却只返回“无见证”。在同步后增加硬链接，等 Git 观察完成，再让后续元数据检查失败或移除额外链接，分别得到缺证和可比指纹。两种结果都遗失了已知冲突，后一种还可能错误延续整组输入的归因。

两份证据要共享第一次观察，保留各自的用途。整个输入集合、授权和批准的检查仍是独立义务。即使非目标内容已变化，Git 仍可确认最近一次写入与目标相符。

## 已知长度与取证失败

D4 的首次观察保留了文件长度，却只用来核对后续观察。批准写入 `new` 共 3 字节，在父目录同步后、首次观察前改为 6 字节，安排正文读取失败，原型给出 `Unavailable(Io)`。在相同时点缩为 0 字节，安排首次查名被拒，原型给出 `Unavailable(Denied)`。这两次初查已能证明内容不可能与批准版本相同。若改成“价”，仍是 3 字节，长度本身无从证明变化。两种错误均应保留为缺证。

另一个反例发生在首次长度相符以后。读取时改成单字节 0xff，受限读取成功，随后句柄和查名均出错。D4 先解码，丢失了取到的样本长度，再报告 `Unavailable(Io)`。D5 让写入证明独立核对两处长度。普通读取仍按 HOST07 分类，失败的部分读取不能当成完整样本。

合成示例还存在误操作风险。D4 把拼错的参数当作默认任务并完成了临时写入，非 UTF-8 参数导致 panic。D5 要求错误参数在建立夹具和准入前停止，只显示用法。
