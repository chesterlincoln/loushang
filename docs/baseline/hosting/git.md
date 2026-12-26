# HOST03 · 已有仓库的只读基准

[公开提案](../../proposals/workspace-git.md) · [评审记录](../../reviews/hosting/git.md) · [任务 A](../../acceptance/product.md) · [HOST02](../../design/hosting/03-identity.md)

任务 A 要在同一文件保留用户已暂存和未暂存的修改，保护未跟踪文件。复测或准备撤销前需要回答三个问题。开始前哪些内容已存在，之后哪一层发生变化，本次获准的那一份写入还在不在。仅看工作树当前内容、Git 的短状态或者执行后再读的摘要都不足以回答。

## 上游依据

核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals) 干净工作树。下列相对路径从 docs/internals 起算。只用设计和公开协议，没有读取上游实现、测试或示例。

- `strategy/strategy.md`、`glossary/loushang-product.md` 的 Code-Enabled Product 与 Coding Product 区分可复用能力和完整仓库工程。结合 `architecture/architecture-overview.md`、`architecture/subsystem.md`，Coding 选择流程、准入和冲突处理，Harness 拥有审批与治理，底层机制不能依赖具名产品。
- `architecture/harness/workspace-tool-pack-boundary.md`、`workspace-path-mutation-boundary.md` 把通用操作、路径身份、差异和修改协调放在工作区层。路径解析不能授予访问权。与 `architecture/coding/README.md` 一同核对，工具提供者和业务装配分离。
- `architecture/harness/multiagent/workspace-collaboration-and-git-handoff.md` 已实现的第二阶段首批交付明确由 `harness.workspace.git` 采集证据、维持安全条件、返回结构化结果。Coding 选择工作区、判断是否可操作并呈现冲突。共享项目的分工不能替代文件锁。隔离产物应用核对仓库与制品身份，区分暂存、未暂存和未跟踪，已脏文件再改也令计划失效。其补丁应用针对独立制品，要求触及路径没有本地脏改。R2 的 A 要处理用户正在编辑的同一文件，不能直接套用整文件拒绝或重置策略。

据此本节点放在 Rust 的通用工作区机制 `hosting::git`，延续 [S05、S11](../system/upstream-scopes.md) 和 W01 的分层。只提供本地结构化事实和原执行方可证明的关联。Harness、Coding、AppHost 分别负责授权和意图、业务验收和撤销、会话归属与展示。此节点不实现上游的工作树租约、分支或补丁应用。

## Rust 起点与实践缺口

检查 `4c08a6332` 的 W01、C01 及现行 `0ab05fbf668b36663f141197c18ae94b7b1fb582`。既有 [Workspace](../../../src/hosting/workspace.rs)、[计划和结果](../../../src/hosting/mod.rs) 及 [Coding](../../../src/production/coding.rs) 的取舍如下。

1. 保留 W01 的固定根、文本清单、写权限和限制。HOST02 已验证规范位置、获准输入、跨实例锁、提交与同步结局。现有指纹没有 HEAD 与索引。只暂存未改工作树时，旧指纹相同不能证明索引未变。
2. `Effect::Written` 给出新旧内容摘要和本次差异。`Coding::perform` 再取当前指纹为 output。此时原锁已经释放，其他工作区可能已经写入。两个不同实例甚至可以先后用同文替换，单看内容摘要无法区分。提案只在原有受保护的成功路径留存最小对象信息；读取者不能依据后读内容创建写入证据。
3. [C01 修复方法](../../design/production/02-coding.md) 按当前授权文件的指纹判断证据连续性。HOST03 不直接更新方法、工具、历史信封或交付结论。观察到索引变化也不能让一个已获批的旧协议调用自动获得撤销权。

## 验收划分

| 关联任务 | 本节点可独立验收 | 继续联调 |
| --- | --- | --- |
| P03.2、J08/J18/J20 | 受信宿主单独准入指定 Git 根，按原文件清单读取，不激活仓库配置，不改变索引或已有授权，错项目和不完整观察拒绝 | 端侧选择、读取权限更新、跨进程恢复和未决意图 |
| P06.1、J27、A | 真实临时仓库中独立区分同文件的两层修改、已取消跟踪但文件仍在、未跟踪内容变化、索引单独变化、授权外路径不投影 | 真实普通仓库发现、完整初始补丁与全树独立核验、更多 Git 格式、精确编辑和仅撤销本次修改 |
| P06.2、J31、A/B/C | 另一会话在原提交后用不同或相同文本改写，旧见证均不再匹配。另开实例不继承归属 | Coding 按原意图、回执和方法判定交付，跨端显示版本与过期原因，独立副本复跑 |

## 资料和格式

D1 和 D2 仅用受控临时仓库验证外部任务。索引依据 [Git 索引格式](https://git-scm.com/docs/gitformat-index) 选择默认 v2 的普通条目。对象表示和位置依据 [Git 对象](https://git-scm.com/book/en/v2/Git-Internals-Git-Objects) 及 [仓库布局](https://git-scm.com/docs/gitrepository-layout)。本机使用 Git 2.55.0 构造和独立核对样本。产品的只读采集路径不调用 Git 程序。示例建立的提交仅在自动清理的临时仓库。

[Git 引用命名规则](https://git-scm.com/docs/git-check-ref-format) 对分支中的每段有限制。普通文件名检查不能保证一个引用可作分支。用本地 `git check-ref-format` 独立校验，`refs/heads/main.lock`、`main..test`、`main.` 和中间段以 `.lock` 收尾的分支均被拒，`refs/heads/team/v2.1+hot_fix-3` 可用。D2 采用更窄的显式子集，另保留 W01 对敏感名称的拒绝。命名不合规时不得尝试从临时锁文件读取提交名。

对真实仓库文件需在处理前限制可消耗的读取及解压字节，只在返回前检查累计量不足以保护宿主。实测旧原型的本轮余额为 8 KiB 时，面对 512 KiB 的元数据或解压载荷，在拒绝前已处理完整的 512 KiB。后续 Rust 和 Python 的只读适配器均应覆盖引用准入与失败时的资源消耗。这是 Rust 本轮提出的验证要求，未推断 Python 存在同样问题。
