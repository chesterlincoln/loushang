# PL05 · 一次选择原生 Skill 和已批准的文本包

[任务和边界](../baseline/plugins/skills.md) · [PL04](../design/plugins/05-resources.md) · [评审](../reviews/plugins/skills.md)

用户要用当前项目的引用规则和阅读室的摘要提示。如果近处两份规则同名，不能让用户无意中改用全局版本。如果刷新中断，之前已经核准的选择应可继续使用。宿主必须能区分正文预览与准备输入，并说明所用规则来自哪里。

## 输入和范围

入口为 `loushang::harness::plugins::resources::skills`。宿主为一个产品、工作区、目标、会话和写者独占一个 `Library::new()?`。它独占一个 PL04 Catalog，不给外层可变引用。该范围的包和原生指令都从此入口选取，不得并行维护可回退的第二个目录。原 PL04 独立入口及 v1 声明语义不变。

1. 由宿主在调用前逐根授权只读发现和冻结正文。传入至多 64 个 `Root { path, rank, required }`。path 是受信普通本地文件系统的绝对 Skill 根路径，不允许父级回退或符号链接。根不存在时必需根失败，可选根记 Absent。绝对根路径至多 4095 字节。枚举名须为 UTF-8，不含 PL04 禁止的控制、方向字符或行段分隔符。相同物理根重复传入拒绝，不按正文去重。只接受宿主已核准且互不重叠的根，宿主负责边界和范围。不得从清单、模型或祖先设置获取路径与等级。
2. 优先级从高到低为 Rank::Temporary、Project(距离)、User。项目距离为从 cwd 起算的祖先层数，越近越优先。同级不同根没有先后特权。包中的 Skill 在所有原生根之后。显式包之间仍按 PL04 整组冲突规则预检，无自动覆盖。提示只按 PL04 处理，通过覆盖检查的原生 Skill 和提示同名拒绝装配，被压制的原生项不影响包提示。包依赖只能指向显式包。
3. 调用 `library.discover(&roots, packages, policy, poll)`，传入本代全部 PL04 Package 和 `Policy::default()` 或显式限制。poll 为同步的 `FnMut() -> Result<(), Stop>`，按当前主体与时限返回成功、Denied、Cancelled 或 Deadline。宿主负责从原请求核对到返回的写权和策略串行化。开始、遍历及交付计划前协作检查，不可中断阻塞中的系统调用。失败无发布。不要将 Library、计划、授权回调、票据交给声明方或客户端。

## 发现规则

- Policy 的 depth 默认 6，允许 0–32。根深度为零，每根广度优先，目录内稳定排序。先按等级，再按输入下标遍历根。查到准确的 SKILL.md 即停止处理该目录的下层内容，不加载 scripts、actions.json 或其他资源。跳过隐藏子树和 node_modules。达到深度仍检查本层，跳过更深内容属于策略内完成。仅通过 Linux openat2 无链接打开，根下不得跨挂载，要求正常 procfs。候选和忽略文件须为单链接普通文件。观察到身份变化、路径异常、未知 I/O、权限失败时整次拒绝。每个完整根在遍历期间核验已访问目录的身份，结束本根前再核查路径和根本身。额度触发时立即放弃该根，可能尚未执行目录末尾复核。冻结各自读到的文件，无跨根原子快照。宿主须防止扫描期间并发修改，不可用指纹证明当前磁盘状态。
- 支持 .gitignore、.ignore、.fdignore 中的空行、整行 # 注释和单个目录名模式，可带末尾 /，允许一个 * 匹配任意部分。只用于跳过该层与后代的匹配子目录，规则向下只增不减，兄弟互不影响，不能隐藏本层 SKILL.md。UTF-8，接受 LF 和 CRLF。模式剥去可选末尾 / 后，首尾空白、BOM（含文件开头）、否定、路径、转义、复杂通配符都拒绝，不当作普通字面量继续扫描。单文件至多 65,536 字节。单次累计至多 256 条，每条模式至多 128 字节。按 `matches` 限制模式比较次数。
- 全部原生根共享 entries（默认及最大 4096，非点目录项，含无关项）、bytes（默认及最大 8 MiB，原件和忽略文件）与 matches（默认及最大 65,536），三者可降至 1。条目或字节只允许额外取得一个超限证据，随后停止其余根 I/O。忽略规则或比较额度耗尽也停止。每根覆盖状态为 Complete、Absent、Incomplete(原因) 或 Skipped。报告给出总计数与深度边界，丢弃不完整根的整批内容。任何未完成的必需根拒绝整次发现。额度不足导致必需根被跳过时，Incomplete 的 index 和 limit 始终指触发不足的原始根下标和额度。首次可选根不完整时只允许严格高于首个不完整等级的完整根参与选择。相同及更低级别的 Skill 一律 Suppressed，包括包内 Skill，提示仍可用。第一次成功发布后再发现不完整返回 Incomplete，不能发布该次计划。撤销不恢复初次特权。
- 支持 UTF-8、每份不超过 65,536 字节。文件从独占一行的三个短横开始，到下一行独占的三个短横结束头部。必填 `name: cite-source`、`description: 核对页码`，可填 `disable-model-invocation: true` 或 false，默认为 false。每行一个键加冒号空格和值，不接受重复、未知字段或隐式语法。值按单行纯文本处理。name 1–64 字节，ASCII 字母、数字、下划线和短横，区分大小写，保留 prompt、skill。允许 LF 或 CRLF 换行，头部结束行后的正文换行统一为 LF，再按 PL04 的说明和正文限制检查。正文不解释参数和命令。只支持用户明确发起。manual_only 为真时后续产品不得向模型自动列出该技能。任何不合规候选均拒绝本次发现。
- 同一名称最高可用等级只有一份则 Selected，多份均为 Conflict，低级均 Shadowed，其他名称仍可用。无同名候选时不可用，禁止换根重试。仅把胜出的原生文件交给 PL04。所有显式包仍整体核准，包内被遮挡或压制的 Skill 即使获得包级许可也不能绑定。显式包与原生胜者合计至多 64 个装配单元。超限整次失败，不截选。原生来源以 Source::Local 表达，directory 绑定根路径、身份、等级和文件相对位置，name 为 SKILL.md。Revision 的 id 仅是宿主分配的装配标识，不是插件安装身份，digest 是完整原件的 SHA-256。

## 查看、批准与读取

- `plan.report()` 借出本次 Report，含 policy、roots（原输入顺序、等级、必需性、根标识和覆盖结果）、complete、barrier、计数、sources 和 entries。每份来源列 source、revision、dependencies、root（原生根下标或无）、relative（原生相对位置或无）、admit（是否需要装配许可）。条目通过 owner 下标关联来源，列 name、kind、description、manual_only、bytes、digest 和 state。正文摘要使用标准化后字节。只向有权者披露对应元数据，说明和正文均按不可信内容处理，不记入日志。原生内容由有权检查器读取，浏览者和调用者均不持有原件。报告 fingerprint 是该版本内的选择摘要，绑定根输入顺序、范围、策略、覆盖、统计、来源修订和选择结果。相同选择可以有相同摘要，不能替代审批或活动代次。不承诺跨构建稳定，也不证明被忽略的文件或完整磁盘树未变。
- 按原尝试和整份报告独立批准策略与来源，为每个 admit 来源调用一次 `plan.grant(&source, &revision, &kinds)`。沿用 PL04 的精确种类集合，原生为 Skill，显式包含声明的全部种类。逐包许可不授予使用权，不能从发现结果自动生成批准。用 `library.replace(plan, grants, check)` 在 Start 和 Commit 按完整 Report 核对请求、范围、依赖、信任、并存预算、期限与取消。失败保旧，成功一次更新报告和有效目录，所有同名旧选择失效。失败重试须重新发现、核准和提交。成功后 `report()` 返回当前报告，初始和撤销后为 None。代次 `generation()` 只用于同一性检查。
- 只允许从 Selected 行发起选择。呈现时调用 `bind(kind, name)` 并保存原票据。该操作按种类和名称寻找唯一的 Selected 行，找不到则返回 plugins::Error::Inactive。不能拿 Shadowed 行的同名键发起选择，否则会绑定到胜者。宿主须在授权时复核选中来源。每次 `load(&ticket, Action::Preview 或 PrepareInput, allow)` 按原代、实例和实际路由核查，再由 allow 核准本次 Request 的 generation、fingerprint、origin、entry 和 action。成功仅返回借用当前代的 `Loaded`，用 `request()` 和 `text()` 核对来源、用途和实际正文。复制到外部的副本须另行治理，预览不能转作输入。停收后 `revoke()` 直接清空并作废原票与计划，反复调用安全。切换身份或重开须重新检查并审批，不能用空计划替代紧急撤权。
- 发现错误按配置、根下标和原因、取消、同名歧义、预检或不完整分类，不携带路径、正文和 I/O 原文。在根扫描允许产出计划时，显式包自身的预检错误优先于原生重名和混合容量错误。显式包之间同名（包括重复提示、不同种类和被压制的包 Skill）均沿用 PL04 预检，按原输入及声明顺序报告 Error::Manifest(manifest::Error::NameConflict((包下标, 项下标), (包下标, 项下标)))。仅未被压制的原生名称与显式包提示同名返回 Error::Conflict。Error::Manifest 的下标按显式包输入顺序再追加胜出原生项（按报告中来源顺序），私有投影标识与显式包冲突时也拒绝，不能据内部标识改走工具入口。许可沿用 assembly::Error，替换和读取沿用 instances::Error 的 Stale、Assembly、Rejected、Activation、Execution 分类。过期或外来票据不调用授权回调。没有持久回执、跨进程恢复、后台刷新或任意代码执行。

容量开销需同时计算完整组与暂存组、检查器冻结的原件和解码正文、忽略规则、目录队列及报告。宿主限制并存尝试和副本，失效后主动丢弃旧计划。根的数量、路径、总条目和全局字节限额只约束单次原生扫描。

在 PL05-D2 隔离工程运行 `bash validate.sh`。tests/plugin_skills.rs 和 tests/plugin_skills_conflicts.rs 验证真实临时根与包间冲突。examples/plugin_skills.rs 演示修正重名、读取本地 Skill 和包提示、核对回执及拒绝将预览转作输入，再验证换代失败保旧及撤销。产品联调责任见基线。
