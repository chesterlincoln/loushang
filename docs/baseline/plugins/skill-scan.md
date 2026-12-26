# PL06 · Skill 扫描如何保持目录边界

[提案](../../proposals/plugin-skill-scan.md) · [评审](../../reviews/plugins/skill-scan.md) · [目录来源](skill-roots.md) · [已有质量证据](../../reviews/plugins/skill-roots.md#r8-分轮独立补审与质量复查)

2026-12-26 核对指定工作树 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f，docs/internals 无本地差异。只看设计和公开契约。战略与术语表将 Skill 定义为供人和产品选用的指令，架构总览及 subsystem 的 Harness 条目把通用资源机制、授权与生命周期放在领域产品之下。发现不执行命令，不赋予插件身份或发送权限。

- [ARD-021](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md#L14-L40) 已接受。由宿主确认项目界限。无 Git 和明确界限时仅 cwd 是项目层。广度优先、叶目录停止、不可变的继承规则和跨根预算一起防止漏查后误选低优先级规则。初次部分发现与刷新分开判定。
- [资源刷新](https://github.com/zhnt/loushang/blob/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture/harness/session-resource-refresh-boundary.md#L5-L36)将整组换代交给 Harness，产品提供生效前提。上游的持久化版本、命令行输出和 Windows 兼容没有在本次验证。
- Rust 比较点 014ab9d2b224a074312b91bc7dc1ae6445b531ca，沿用 [PL05](../../design/plugins/06-skills.md) 和 [PL05-R1](../../design/plugins/07-skill-roots.md)。64 根、预算数值、受限模式语法、无链接打开、先审核全部位置以及错误下标是本地约定。PL05-Q1 的 61 个定向测试未发现两个故障注入，即拒绝合法的第 60 个附加根、无仓库时多探测上层旧目录。补充试验能检出两者。它们是测试盲区，未在原版实测出这两种产品错误。

PL06 归 Harness 资源包，关联 P03.2、P04.2、J12、J25 和任务 B/C。受信宿主在同一批规则下核对实际来源、缺席和覆盖原因。若目录间规则串用、未复核即发布，项目引用可能消失或取错。QUALITY-01 Q5 对应 PL05-Q1 scan.rs 第 272–368 行，tree 的 CC 44、实测 CRAP 44.2018。它把根身份、目录内容、遍历、额度和回访合在一起，每个待访问目录复制整份规则引用。run、parse、read、ignore 也超过 10。优先在隔离设计原型中固定行为，再验证能否集中相同决策并减少复制。另有 fingerprint::selection 及 Library 的 discover、load 超标，留在质量清单，不能宣称全包达标。

PL05-R2 的来源等价、禁用和兼容性，PL04-C、PL01-R2c 的真实会话、撤权、第二种产品装配、四端与重启接管仍须联调。本次没有产品 UI、安装、正式实现或跨端结论。
