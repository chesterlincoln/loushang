# HOST02 · 同一项目里的第二个写者

[公开契约](../../proposals/workspace-identity.md) · [评审](../../reviews/hosting/identity.md) · [用户工作](../system/practice.md) · [验收任务 A](../../acceptance/product.md)

在同一个仓库分别打开两个会话。一个会话获准编辑，另一个从子目录打开同一文件。若两处都能越过最后一次版本检查，用户可能看到两次成功，磁盘却只保留其中一次。另一个风险是项目被搬走后，同一目录名指向新项目。这两类问题分别需要修改协调和工作区身份核对。

## 依据与取舍

现行 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals) 工作树干净。下列路径相对 docs/internals，核对设计及协议，未读取上游实现、测试或示例。

- `strategy/strategy.md` 的可恢复交付，`glossary/loushang-product.md` 的 Code-Enabled Product、Coding Product，以及 `architecture/{architecture-overview,subsystem}.md` 明确通用工作区能力由 Harness 组合，Product 决定范围和用途。上游 Hosting 聚焦本地进程。Rust 沿用 [S05](../system/upstream-scopes.md) 和 W01 的分工，在 Hosting 放本地目录访问和写入协调，授权、会话治理仍在 Harness，仓库流程在 Coding。
- `architecture/harness/workspace-path-mutation-boundary.md` 的 Path Engine 与 Mutation Queue 已接受。按规范绝对路径协调同一文件，独立文件可并行，失败释放，路径解析本身不授予权限。`workspace-operation-boundary.md` 和 `workspace-tool-pack-boundary.md` 分开通用操作和产品语法。上游文档不能证明普通文件队列可跨进程互斥。Rust 从任务 A 的写前冲突和跨端要求追加本机协作进程验证。
- `architecture/harness/multiagent/workspace-collaboration-and-git-handoff.md` 的第二阶段首批实现区分协作分工和底层锁。Git 补丁应用另有仓库级锁及暂存、未暂存等指纹。HOST02 仅更新现存普通文件，一个输入集合不能代表完整 Git 状态。
- `architecture/decisions/accepted/ARD-005-resume-continuation-commit.md` 要求当前所选规范工作区仍可用，摘要不能替代权限及结算。`architecture/apphost/hosted-session-workflow-g17.md` 把工作区与会话根的准入交给产品装配，重查其身份。Rust 把打开配置、文件指纹、一次计划与上层授权分别核对，不承诺共享持久化格式。

## Rust 起点和差距

从 `4c08a6332` 的 [W01](../../design/hosting/01-workspace.md) 到本轮 `d7264b9da2de52df4f31c5b9f10f21e08c76c5dc` 已加入 [HOST01](../../design/hosting/02-lifetime.md) 的检查占位与独立收尾。核对 [工作区源码](../../../src/hosting/workspace.rs)、[错误与计划](../../../src/hosting/mod.rs)、[既有测试](../../../tests/workspace.rs)和[示例](../../../examples/workspace.rs)后的判断如下。

1. 保留规范根位置与目录对象、命令和授权绑定。原址换成另一普通目录时会拒绝；祖先符号链接的缺口见下。另开同配置支持核对身份与输入指纹，每个打开实例的计划分离。历史上移走又恢复、关完句柄后对象编号复用无法仅从当前摘要重建，须在恢复准入另验。
2. 保留目录相对访问、普通文件和链接限制、写前两次输入核对、替换与同步语义。HOST01 的 Busy 只管本实例未领取的检查。检查用独立的只读副本，不要求其他实例因一次检查而停止写入。
3. 缺少跨实例提交协调。旧版在可取消点暂停首个写入，同配置另开写同一文件成功，或另一写者依赖该输入修改第二个文件成功。首批八项测试要求两者都被拒绝，实测旧版 6 过 2 失败。此反例证明两个写者可同时进入写入路径，没有声称本次已经复现两次提交成功或数据丢失。最终复核和原子替换之间仍有竞争窗口。
4. [Launcher](../../../src/launcher.rs) 将身份写入会话绑定。[Coding](../../../src/production/coding.rs) 将 Unknown 转为待核实，其余错误作为已知失败，写入后再读指纹。另一写者可能在后一次读取前更新工作区。P06 必须核对产物证据与本次提交，不能直接把后读结果归给本次写者。

## 位置复核反例

`team/repo` 已获准读取和修改。先把 `team` 搬为 `saved`，再在原位置创建指向 `saved` 的目录符号链接。即使所有移动都在调用前完成，一次性对整条绝对路径指定 NOFOLLOW 也只保护末段 `repo`。设备号、目录对象和授权文件版本仍相同。旧版及首版原型均实测读取和指纹成功，原计划把 `saved/repo/a` 从 before 改成 new contents。提交前暂停再移动也能写入。另有首次打开时根链接尾随斜线仍被接受的反例。

保留受信宿主首次选根时解析上级别名的能力，修正末段链接的尾随写法，在首次访问及后续操作逐段复核规范根。同一可取消点验证拒绝、取消、恢复后重新准入与过期计划冲突。上层仍负责识别到位置失效时撤销旧授权。单次静态位置复核不能保证目录在此之后从未移动。

## 验收归属

| 工作 | HOST02 验收 | 必须继续的联调 |
| --- | --- | --- |
| P03.2、J18/J20 | 重开核对配置和输入，目录移动、原址替换不能重定向读写，旧计划不能换实例使用 | P03.1、P07 处理恢复前来源验证、身份代次、重新授权和同名会话选择 |
| P03.2、J08/J22–24 | 并发写入冲突可观察，取消点退出释放，保留命令持有边界 | Harness 和 AppHost 验证撤权、写者交接、意图结算、丢回执和重启，四端展示可核实的状态 |
| P06.1、J27/J31 | A 的写前冲突、嵌套工作区、外部变动保护，独立文件可并行 | 真实脏仓库及暂存区对照、发现、新建、精确编辑与撤销、检查新鲜度、受信交付和跨进程工作流，见 [P06](../../PRODUCT.md) |

现有清单限制和命令配置仍适用。独立验证仅用获准的临时目录，不替代真实项目、宿主接管或完整产品验收。
