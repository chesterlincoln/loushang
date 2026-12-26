# PL05-R1 · 从当前工作目录推导可逐根审核的 Skill 来源

[接口提案](../../proposals/skill-roots.md) · [评审](../../reviews/plugins/skill-roots.md) · [前置范围](skills.md) · [PL05 指定根](../../design/plugins/06-skills.md)

## 需求与证据

本次核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals) 的设计和公开协议，仅使用 docs/internals 下原文。未查 Python 实现、测试或示例。

- 已接受的 architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md 第 14–40 行明确两类项目根和两类用户根、最近 Git 与宿主界限、非 Git 回落到 cwd、当前会话配置的唯一来源、旧项目目录退出及覆盖屏障。其实施状态不能证明 Rust 已交付。
- architecture/harness/platform-resource-layout-boundary.md 第 22–57 行将通用布局交给 Harness，实际工作区由宿主提供。平台目录以 LOUSHANG_HOME 为准，缺省用用户 home 下的 .loushang。项目可见范围与平台路径均不能赋予写权。
- plans/2026-11-30-skills-discovery-improvement.md 第 47–86、100–118、174–186 行仍标为提案。采用其中与接受版一致的边界矩阵及可独立验证的细节，包括嵌套仓库、worktree 文件、项目距离、场景诊断和旧目录只查自身。未把内部类型名、具体复用算法、旧版格式互通和未落地的设置键当成 Rust 合同。
- architecture/harness/plugin/resource-catalog-rcp5-contract.md 和 architecture/harness/session-resource-refresh-boundary.md 要求统一发布、取用与失效。原生目录不建立插件安装身份，发现不触发执行。用户命令、模型输入、持久回执和重启接管需要产品消费者验证。

Rust 以 31cac9ac4293fa292fc57fcd2cac6a943d28f9d3 为比较点。0f6bf9091 已交付的 PL05 接收明示专用根，能冻结并按用途读取原文，但调用者须自己推导路径、范围、距离及平台默认值。若让各客户端分别向上找，普通 cwd 可能被误当成明确边界，也可能把外层仓库、祖先设置或旧目录当成现有工作的规则。已有工作区 Git 内容访问也不代表用户批准了 Skill 扫描。

## 节点与交接

| 编号 | 职责与独立验收 |
| --- | --- |
| PL05-R1，Harness，P03.2/P04.2，S06/S20，J12/J25 | 在嵌套项目中只获取当前会话授权范围的 Skill。识别目录或文件形式的受信 Git 标记，尊重更近的明确边界。用户、平台和显式用户资源位置逐根审核。展示旧入口提示、部分发现和压制原因。核对撤权、失败保旧和实际正文。复测 PL05-I2 随访的累计长路径、目录重开和叶目录旁置文件。 |
| PL05-R2，Harness 与产品 | 稳定目录等价、所有来源别名、禁用选择器与持久证据需要共同设计。未能证明等价时继续沿用 PL05 的重叠拒绝。扩展头部和忽略语法、跨版本读取单独验证。 |
| PL04-C、PL01-R2c，P03–08 | 真实宿主提供当前会话配置、真实 cwd、Git 元数据探测授权和独立边界凭据，串行控制身份及撤销。产品校准选择及用途批准、模型摘要与输入、故障提示和多端恢复。验证第二种装配和工具资源共同发布。 |

本节点验证 Linux 本地文件系统下的受信嵌入式 SDK。不是历史数据迁移或完整产品验收。PL05-R2 与消费者责任仍待交付。
