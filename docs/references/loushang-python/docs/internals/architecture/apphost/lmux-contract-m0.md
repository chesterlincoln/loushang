# lmux M0：受管部署与共享会话接缝

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/apphost/lmux-contract-m0.md)

## 2. 组件与候选准入

| 候选责任 | 决定 | 理由/约束 |
| --- | --- | --- |
| 用户级全局 Mux/服务目录及管理事务 | AppHost 可选 `managed` 组件组 | 跨 Product 部署编排；不放 Coding CLI/GUI；无需常驻 broker |
| 脱离终端并交接存活权 | Hosting 可选 service 机制 | 现有 ProcessLease/ChildSession 不具有交接后独立寿命，不修改其 close |
| 管理协议与认证 | AppServer 可选 managed local profile | 旧 G16 语义不变；只接 opaque 管理 port，不导入 AppHost/Hosting |
| Session scope/历史适配 | Coding trusted composition/catalog | Product 权威；不让部署索引成为 transcript 副本 |
| 唯一持久写入寿命 | Harness transcript lifecycle | Embedded/Hosted 同一写入口参与；只在 lmux 加锁不足 |
| 通用视图与 intent | Harnesstui conversation/bindings | UI 不持有 Product；保留 G16/G17/Embedded 各自终止语义 |

本合同仅准入 Linux graceful-managed profile 的 Target，不将 Hosting 的
候选 system-service/restart/跨平台自动后台全部提升为已接受能力。
目标源模块显式导入，不从 AppHost/Hosting 根 facade 自动导出/初始化。

## 3. 不可变值与公共端口

首批 `apphost.managed.contracts` 仅标准库值与纯状态转换，无 filesystem/env/
Product/GUI/asyncio 导入。验证值合法不等于赋予启动或连接 authority。

- `ManagedServiceKeyV1`：Product ID、规范化绝对 workspace、固定 managed profile；
  SHA-256 编码绑定三字段，生成稳定 service ID，不包含 Mux 名或启动实例。
- `ManagedNamespaceV1`：注入的规范化 platform home、用户 ID、机器身份；
  namespace key 区分同机器不同 home，也区分共享 home 的不同机器。
- `ManagedInstanceRefV1`：namespace key、service ID、instance ID；只供精确寻址，
  不含认证密钥、PID 或文件路径，不能独立作为启动/杀进程权限。
- `ManagedHandoffV1`：ref、attempt ID、provisional/committed/aborting 及 stop fence；
  commit 仅从未 stop 的 provisional 进入，已 committed 再 commit 为幂等观察，
  不是第二次交接；stop 后即使重试也拒绝 commit，abort 不可越过 committed。
- `ManagedStopEvidenceV1`：精确 instance ref、进程退出、应用完整结算与进程
  scope/句柄结算三种事实；stopped 必须全部为真，不能用 exit code 或
  socket 消失推断其余结算。

公共 Discover/Resolve 只返回只读摘要与 reference。EnsureStarted/ManagedCreate/
ManagedClose/Stop 必须显式 intent 与 operation ID。PrepareConnection 由 AppHost
连接协调器调用 AppServer client 重新认证，返回范围受限的 lease；不是 GUI
运行 CLI 的包装。所有 runtime error 为有界错误码，私有字段不进入 repr。
TTY 前置验证只在 lmux CLI，不进入公共端口。

## 4. Linux service 机制合同

外部输入：已准入完整 executable/argv/environment、私有控制根、attempt/instance、
单调启动预算与注入的中性 handoff/stop observation port。Hosting 不读 Mux 或
AppServer record，不解释 Product ready，只处理 owner 给出的判定。

机制提供：

1. shell=False、独立 POSIX session、stdin=/dev/null、close_fds 且仅保留白名单
   握手 fd；默认 stdout/stderr 不直接持久化原始内容。
2. 子端 provisional owner 检测启动握手 EOF；父端死亡时仍能自行清理。
3. 交接提交通过 consumer 的持久 CAS port，唯一提交点在子端；ack 丢失只
   进入 unknown。commit 后父进程退出不会向后台服务传播终止。
4. Linux 精确身份由 boot identity + PID start time + 可验证 pidfd 绑定；无法
   验证时不执行基于 PID 的终止。scope 退出清理只作用本次拥有的资源。
5. rollback 需 provisional→aborting 成功且有精确 OS 身份；committed/unknown
   不能被启动器超时清理。用户 stop 为 graceful-only，无自动 kill escalation。
6. 等待进程退出不证明应用成功收口；consumer 在 lease-last 成功后记录匹配
   实例的结算证明。异常退出/证据丢失返回 unclean/unknown，不能伪报 0。

进程树/句柄也是独立结算维度，pidfd 只绑定 leader，不能为裸 killpg 授权。
provisional 阶段由启动尝试持有 Hosting 的完整 scope/tree owner，服务内部
Product 已创建的 worker/tool 子进程仍由对应 Product/Hosting owner 持有；
handoff 提交将服务寿命交给自持 owner，但不销毁已存在的子资源 owner。
子端提交前 EOF 先通过应用 owner 收口子资源，再完成自身退出。rollback
必须验证当前实例 scope 身份，复用/扩展既有 `_posix_process` 的树/句柄
结算机制，不把一个单独 pidfd 当作整个 scope 的替代实现。若后代脱离已有
可验证 scope，必须保留债务并拒绝宣称已回收；支持该种后代需要先补受控
子资源 owner，不在底层扫描全机器进程猜测归属。

leader 先退出、后代仍持有 pipe、应用清理失败时 fence/配额债务仍保留。
干净 stop/rollback 的判定还要求 `process_scope_settled`，涵盖本次拥有的
后代与句柄。启动器死亡且子端无法继续结算时记录 unknown，由未来精确
reconcile 观察处理，不把超时或 leader 退出转换为 scope 回收成功。此点的
真实父死/后代存活测试是 M2 激活前置，不可只用已有 ProcessLease 类型代替。

系统 logout cleanup、runtime 目录被系统回收和机器重启不承诺续存；不自动
启用 linger/systemd。真实 Linux 安装+PTY 父死/EOF 是 M2/M4 必测，不以
subprocess mock 成功激活此 profile。

## 5. 存储、事务与锁权威

采用草案的 `$LOUSHANG_HOME/lmux/machines/<machine>/` 局部布局。平台纯路径
默认不修改；路径分类仍按 state/log/tmp/cache，不复制 Session 内容。
基础只读路径值不做 IO 准入：具体 private-directory owner 用 no-follow、
owner/mode、inode 验证和稳定锁，拒绝不支持可靠本地锁的布局后才启动。

全局 registry 用一个受限 SQLite 数据库承载服务描述、名称保留、operation
和配额；journal/数据库计入 80 MiB 上限。采用 DELETE journal + FULL 同步，
不制造无限 WAL；本地文件权限私有，路径/父目录已由 private owner 准入。
数据库 schema version 严格检查，不自动迁移未知版本，连接短寿命且有 deadline。

物理峰值准入：page_size=4096、max_page_count=8192（数据库最多 32 MiB）；
rollback journal 预留 34 MiB（含页头/段开销），事务辅助文件总计最多 8 MiB，
控制紧急预留 6 MiB，总计不超过 80 MiB。禁用 ATTACH/扩展加载、WAL、隐式
vacuum 与无界临时排序；temp_store=MEMORY 且查询结果/内存/操作批次有上限。
单写事务只处理一个有界 operation 或一个额度批次，并在进入前检查新增数据、
可能修改的现有页/索引页、journal 峰值与实际可分配空间，不能以 SQLite 的
max_page_count 代替文件总额治理。正常新增停止于 28 MiB 数据库水位，保留
控制记录更新余量；紧急预留禁止普通 create/log/tmp 消费。实际内核分配失败
仍可发生：停止新准入，现存实例认证 stop 通道不依赖 registry/log 写成功。
无法持久保存最终证明时报告 unknown/unclean，不伪造已确认的停止成功。

- UNIQUE(name) 与 UNIQUE(service key)；pending/停止状态继续占用名字。
- 长 RPC 不持有全局事务；intent 提交后释放事务，再调用服务，对账后 CAS。
- 每服务稳定的 lifecycle lock 序列化 epoch/start/stop/reconcile；不在释放时
  unlink。跨 runtime 根仍绑定同一持久 service fence。
- 子端 handoff commit、父端 abort/stop CAS 共用该序列。操作结果按 attempt/
  instance/operation 匹配，新代不能被旧回复更新。
- runtime 内只存当前实例机制/认证记录；持久 PID/最后观察不是存活 authority。
  runtime 丢失时拒绝另起实例，保留 unknown；不通过删除记录恢复“可用”。
- managed AppServer mutation 只接受 consumer-issued、实例与 operation 绑定
  的管理 authority；legacy create/close 直连拒绝。未登记的手工 G16 部署保持
  原语义，不自动接管。
- namespace 配额事务先预留后写入，日志/trace 共计 200 MiB，tmp 512 MiB；
  owner 确认退出后只可对账释放未使用预留。已落盘日志/tmp 跨退出/重启
  持续计费，直到存储 owner 验证删除/轮转才释放；未知文件和清理债务不当作
  空闲额度。控制收口保留额度，未知 pending 不删。

公共路径 resolver 接受可信平台根与临时覆盖，叶子不读环境；service/instance
ID 只接受固定小写十六进制，Mux 名不拼文件路径。显式 tmp 覆盖优先，默认
集中于服务器实例 tmp。Session 根不得与 control/runtime 交叠。

## 6. 默认 Session 适配与唯一写入

当前根分离和 `coding.hosted` v1 元数据属于旧显式 profile 合同，不删校验。
受管 profile 使用新 Product catalog/binding，CWD/user-home 为同库发现视图，
所有打开后身份归一到 canonical root + Product + conversation ID，不能因
选择了不同 scope 就制造第二个活跃 runtime 或第二把 writer lock。

准入过程：读取候选 header → 校验 Product/runtime profile/工作区 → 获取
规范 Session 的持久 writer lease → 重读身份/版本 → 打开现有 transcript。
已有普通 Coding transcript 保留 conversation ID、正文与附件引用，使用
**非破坏性 Product view adapter** 导出 hosted envelope：continuity 身份从
规范 Session 身份确定，不强制将旧 header 改写成 v1 create-operation 身份。
此选择细化草案的“受控适配”：不是跳过 Product 验证，也不在 registry
复制 Session 元数据。已有 v1 hosted 元数据需先验证其原合同再适配。

规范 binding identity 的冻结规则：已有合法 v1 hosted header 保留原 Product、
`continuityId` 和 `sessionId`，不按新算法改写；原 v1 create identity 校验仍
完整执行。普通 Coding 历史的 Session ID 保持 conversation ID，continuity
ID 为 `sha256(UTF-8(NUL.join(["coding.managed.continuity/v1", "coding",
canonical_session_root, conversation_id])))` 小写十六进制。路径经可信 native
resolver 规范化后注入；输入字段禁止 NUL/非法标量，不允许 scope/workspace/
service/instance 或当前时间参与。两种 scope 和 embedded 显式文件路径最终
必须映射到同一 root+conversation ID；root 被用户迁移是另一次显式存储
权威迁移，不伪装成普通 attach。UI selection scope 与 canonical envelope
分开校验，不能把 canonical identity 的 scope 反向用来扩大 discovery 权限。

新会话 create-operation 幂等信息保存在 Product 的 canonical transcript
metadata 中；失败/丢回复按 operation 与完整身份对账，不按名称猜测。
同工作区历史可恢复；跨工作区候选显示不可用原因，不能重绑定 cwd。
scope fingerprint 是发现准入约束，不是 Session 的唯一写入锁身份。

writer lease 放在 canonical session root 下的私有 owner namespace，逻辑授权
绑定 Product+conversation ID，物理互斥域为 root+conversation ID（见 §24）。读取/发现不取得 writer 权；持久创建/
恢复从统一 Harness transcript lifecycle 取得并保留到完整 Product runtime
dispose 成功。构造失败、Graph ownership 转移、取消和异常必须同一 owner
转移；清理失败继续持有 lease。既有短期 journal lock 保持，不能在整个会话
持有 journal 写锁阻塞合法 snapshot 读取。

所有规范 Session 的持久修改入口参加同一 writer owner：包括普通追加、
header/元数据维护、迁移、`delete_agent_transcript_jsonl`/Product delete 与
附件破坏性维护。删除另一进程的活跃 Session 必须 busy；同 owner 内部写入
使用受限现有 lease projection，不二次加锁自死锁。Graph 刷新/移交转移同一
owner，不先释放再竞争。纯读取不持 writer lease；fork 在 journal 读锁下
取得一致源快照，为新目标取得独立 writer lease，再复制/发布附件。

Embedded 与受管 Hosted 同时打开同会话时第二写者明确 busy；不同 Tab 指向
同一规范 Session 时不创建第二 runtime。测试必须跨两个真实进程，包括
embedded↔hosted 竞争，而非只测同一 asyncio.Lock。该变化涉及 Harness
持久会话生命周期，未通过其回归不得激活默认共享根。

激活矩阵补充：同一会话由 CWD/user-home/Embedded 显式文件三入口取得
相同规范身份与锁；Hosted 活跃期间 Embedded delete/维护拒绝；cleanup
失败第二 writer 仍 busy；释放后恢复成功。普通历史 discovery/失败 resume
不得改变 header/正文/附件引用；成功 resume 只追加正常会话记录。合法 v1
恢复保留身份，非法 v1 元数据拒绝；日志写入→崩溃→重启→续写仍受总额度。

实施入口 inventory（对应 writer 能力，不能只修一个 hosted 调用点）：

| 现有入口 | 需要接入的合同 |
| --- | --- |
| `harness.transcript.session_factory.AgentTranscriptSessionFactory.restore_context` | 恢复前取得规范 writer 并重验；persist=False 保持只读 |
| `harness.transcript.lifecycle.AgentTranscriptLifecycle` | 持久 create/restore 的统一 owner acquisition 与失败补偿 |
| `AgentTranscriptLifecycleSession._dispose_owned` | Product runtime 成功释放后再释放 writer；Graph owner 连续转移 |
| `harness.transcript.lifecycle.delete_agent_transcript_jsonl` | 非本 owner 的活跃会话删除 busy，不能只比较 current_session_file |
| `harness.transcript.product_session.ProductTranscriptSession.delete_session` | transcript 与附件清理使用同一被准入维护 authority |
| `harness.journal.jsonl.journal_file_lock[_at]` | 保留原短期读写锁，不替代 runtime writer lease |
| `coding.hosted_catalog` 与新的 managed catalog | 旧 profile 不放宽；新 profile canonical identity/scope 与 writer binding |

## 7. Harnesstui 与 wire 接缝

沿用已评审草案 §6.3–6.4。M3 共享完整 conversation view/presenter，分别
注入 Embedded binding 与 Hosted binding。中性端口不反向依赖这两个适配器；
Mux 外壳只负责成员/连接组合。主题与终端能力在客户端组合边注入。
输入 intent 不决定执行成功；请求投递、执行状态和 unknown 分别处理。
审批键包括 attachment/controller/member/Session/interaction/实际呈现内容，
不能跨 Tab 重用；总额与控制预留保持。工具富卡片/图片的协议增量不隐式启用。
