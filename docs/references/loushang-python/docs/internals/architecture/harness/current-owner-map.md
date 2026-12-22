# Harness 各组件的职责归属

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/current-owner-map.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/current-owner-map.md)（机器辅助翻译）

## 适用范围

Harness 是跨产品执行基质。它拥有可重复使用的机制，契约，生命周期形状，并具有明显的压倒性平台默认值。Product 拥有领域语言，提示词，策略选择，呈现语义以及从用户意图或 Method 输出转换为 Product 操作。

Harness 不是导入 Product 软件包或更高等级的 Product 运行时。特别是，Harness 不能依赖 `loushang.coding`，`loushang.harnesswork`，`loushang.work`，`loushang.method`，`loushang.channel`，`loushang.harnesstui` 或 Product UI 软件包。

## 已实现的职责划分

| 负责方 | 负责的事项 | 不负责的事项 |
| --- | --- | --- |
| `runtime` | 取消，retry/scheduling 原始体，负责方扫描精确注册生命周期，运行时配置声明，准入，解析，绑定，刷新处置 | 实时注册表冲突策略，Product 能力选择策略或提供商行为 |
| `config` | layered/scoped 配置机制和可选的 Agent 设置类型，补丁命令，模式编解码器和管理器生命周期 | Product 专用字段，路径，激活效果，凭据或呈现 |
| `session` | Agent 会话配置、与 Product 无关组装、turn/lifecycle 协调、命令和维修绑定、Session 外观接口和检查 | Product 提示词内容、领域操作、UI 状态、Work 持久化 |
| `multiagent` / `session.subagent` | 现有 Agent 树、运行句柄和输入路由；共享 Agent 子会话创建、回合调整和可重试的清理 | Product 运行时配置，角色，工具选择，工作区实现或持久化子项策略 |
| `conversation` | 与 Product 无关会话标识，记录，repository/catalog 和回放契约 | Agent/AI 消息模式或 Product 特有载荷意思 |
| `transcript` | 可选 Agent/AI 会话记录配置，编解码器，file/session 生命周期，上下文重建，compaction/retry/navigation 机制，隐藏可重建的 Model 输入事实和恢复 record/plan 证明 | Product 压缩提示词，语义摘要策略，Product 存储选择或提供商传输结果 |
| `context` | 上下文物项，包装，确定性 budget/accounting 记录，简要评价基础 | Product 显要值策略或模型特有估计值决策 |
| `tools` / `approval` / `policy` / `sandbox` | 工具作者和托管执行机制，动作策略评价，审批生命周期效果，执行作用域进程启动授权，Plugin 恢复父级协调以及可选封装绑定 | Product 风险默认值，executable/catalog 准入，Product 审批措辞，任意 Product 命令 |
| `resources` / `extensions` / `capabilities` | 资源发现和前置，软件包物化机制，舞台 Extension/resource 代次有精确的实时注册停用，能力装配以及粗糙的能力图契约，规划，事务挂载绑定，实时状态和只读投影 | Product - 内置内容，信任决策，激活策略或 Product 特有 Provider 行为 |
| `host` / `cli` / `events` / `presentation` | 与 Product 无关宿主生命周期，RPC/JSON 投影，运行时事件契约和可重复使用的呈现 | AppService 租房，Channel 协议，Product 语法或最终 UI 装配 |
| `worker` | 尝试 state/CAS/epoch 决定权；五流 value/replay 和 read/fence 机制；主管，C5，选入，启动关卡和回执存储；有意拥有的准备和根式负责方 publication/retirement；载荷验证和命名的配置由调用方保管 | Product selection/approval 或 GC 决定权，原生进程保管，自动历史 repair/retirement |
| `journal` | 字节编解码器，物理 append/read/publication，根基文件绑定，保留写入方 borrow/close 保管，绑定的私有文本读取，共享路径基于缓存字节发布在调用方保管下 | Worker 语义闭合，Product 策略或进程收尾 |
| `diagnostics` / `continuity` / `workspace` | 共享诊断 records/export，连续性提供商装配，单发执行，并绑定由会话负责的进程原始 | Product 专用的恢复 UX，业务审计保留，protocol/server 选择，Product 交付物语义 |

### PackageProduct 与 Plugin 管理边界

PackageProduct 是软件包的 Harness 侧负责方级编排大于 Worker 和资源原始：POSIX 载荷 quiescence/GC/root 作用域，规划，物化，绑定，恢复，回执新鲜度以及候选项的证明。`plugin_management` 拥有理想状态，操作和实例分类账；`resources/packages/plugin_lifecycle` 拥有物理物化，时代切换和平台原生 file/ACL 适配器。

Coding 保留了它的公共名义外观，精确的 Product 准入，query/Base 策略，diagnostic/error 配置和薄的构造绑定。在历史腌菜或传输路径必须保持稳定的地方，`_coding_*.py` 兼容性锚地保留已公布的模型标识(通过 `_restore_identity`)，而不引入第二个运行时决定权或导入 `loushang.coding`。

## 已接受的能力图目标（已实现挂载运行时）

所接受的 [能力依赖和挂载生命周期](capability-dependency-and-mount-lifecycle.md) 决策与上文的负责方表一起增加了粗能力图：

| 职责 | 当前实现 |
| --- | --- |
| 计划依赖、闭合、顺序和校验 | `RuntimeCapabilityGraphPlanner` (`loushang.harness.capabilities`)，一个纯规划器 |
| 以事务方式绑定最终节点，并使用绑定签名不变 | `RuntimeCapabilityGraphBinder`，中转 Provider 值和负责方作用域注册，以解剖方式发布成功的代次，并逆向退休替换节点 |
| 拥有已挂载的能力状态，代次和作用域租约的实时 | `RuntimeCapabilityGraphRuntime`，拥有一个 Product/runtime 关系图，并发行代次瞄准使用方面租约(非全局可变状态) |
| 项目只读关系图快照，解释和影响路径 | `RuntimeCapabilityGraphProjector`，披露承诺的 `MountGraphSnapshot`，注册清单、解释和 dependency/impact 路径无活值 |

`harness.workspace`，`harness.resources`和 `harness.session`(契约 v4)在单机由 Session 负责的关系图中以 `harness.model_input` 为生产载体。由 Coding 负责的能力，例如 `coding.lsp` 和 `coding.arch` 插座通过 Product - 被获准的配置，而不是成为顶级的关系图节点。

键不变量：

- 使用方只接收申报的方位(e.g.，授权文件系统或进程发出端口)，从不接收关系图 Runtime，生进程宿主，审批网关或沙箱后端。
- 一台根目录型自有资源候选项型机车是在 Extension 发现型机车前建造的，最终与被接纳的配置事实型机车并转让给 Session 关系图型机车一次；后候选项工厂或对等绑定路径是被禁止的。
- 已经装入候选项(边问题选择和会话记录 Store/Profile/Compaction 绑定)的 Session Provider 转让组合；代次瞄准使用方路由活调用在发布之后。
- 挂载关系图快照和注册库存仍然是单独的权限和时钟；快照引用不变的 Runtime 配置指纹坚持了 Session 标题。
- Extension 重载使用较窄的代次时钟(`ExtensionRunner` 中装声明和负责方瞄准绑定，然后逆向退出被替换的代次)；历史对模型可见工具模式仍为承诺的 Model 输入事实所拥有。
- 初始实时绑定器支持直接依赖方面；`stable_reference` 边缘为失败时拒绝操作，直到接受单独的稳定偏导和刷新事务。

生成的 [Harness 能力目录](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/capability-catalog.md) 是来源后置覆盖投影。

## 依赖方向

```text
Product composition root
        -> Harness public contracts and optional profiles
        -> Agent / AI public contracts where an optional profile requires them

AppService / Product host
        -> Product narrow ports
        -> Harness Session or Work adapter

Harness -/-> Product, HarnessWork/Work, Method, Channel, Harnesstui, or Product UI
```

`session` 是组装负责方，因此具有较高的扇形外观。在装配边界上可以接受高扇风；循环，Product 导入和下层导入 Session 公共枪管不是。

## Session 装配结构

标准 Agent 会话装配有三个明确阶段：

1. **基金会**：诊断信息，工具，资源，导航和打击。
2. **维持**：压缩和重试机制配有 Product 策略输入。
3. **Product 绑定**：模型，标识，命令，扩展，维修，检查绑定。

`SessionCompositionPorts` 存储阶段输入为凝聚记录；`SessionComposition` 存储阶段结果，并保留了现有的使用方的平，只读兼容性属性。Session 的 Product 组装拥有完整的回执软件包合并为惰性计划，声明最终确定，并使用原 Seed/selection 值精确的负责方完成，宿主和负责方分组。没有通用启动引擎，第二协调器或注册表的引入仅仅是为了转发回调。

Session 启动还配置了现有的资源加载器上的 Skill 发现：为附件工作区选择包含 Session cwd 的最深流宿主根目录，压制私有根目录内部的发现项目，并拒绝两个根目录套外的 cwd。

### AgentProductSession 作为装配根

`harness.session.agent_product.AgentProductSession` 是**与 Product 无关会话装配根**，不是通用运行时。它刻意拥有能力图，资源目录，Extension 生命周期，Worker 准备，压缩钩子的高范离子组装和处置，其宽度的构造器是这些输入的显式准入点。它的大小反映装配宽度，而不是第二个运行时：能力架构工地是架构由 CLA0/RCP0 固定在这个类别上，协调内部留置委托给上面指定的合作者。

## 公共 API 与加载

`loushang.harness` 是狭长的基座入口。可选的，更大的配置，如 `loushang.harness.session` 和 `loushang.harness.transcript` 通过懒惰的外观保存其公布的符号：导入一个配置并不导入或构造所有实现运行时，同时访问一个符号加载它的负责方模块并缓存结果。

兼容性外观保持稳定，而内部管道被分割成单向叶模块：

- **资源加载器**：外观接口 → 软件包策略 + 快照处理流程 → 发现叶片(上下文，内置，临时，文件系统) → 描述符剖析；external/project/user 来源协调留在 `_loader_discovery`，解析从不离开导入发现或公众外观接口。
- **Runtime 配置**：外观接口 → 类型 + 准入 + 解析 + 绑定 + 标准槽位；叶模块从来没有导入配置解析或外观接口。
- **Agent 设置**：管理器 → 有类型的设置补丁 + 模式编解码器，没有直接的依赖的场级序列器辅助函数。
- **Workspace 图像载荷**：工作区改为工具和宿主提示词输入共享 `harness.tools.workspace.image_payload`(MIME，尺寸，base64，内含限制，尺寸调整准备)；使用方特定省略，呈现与每个调用方保留。
- **工具执行**: 工具定义负责方 → 执行绑定；执行宿主使用私有结构定义端口而不是导入 `harness.tools.core`。

## 可选的 Product 会话记录延续

私家 `harness.transcript._resume_continuation` 配置拥有本地第一输入 stage/commit/unknown/publication 隔离标记，并在同一 Product Session 实例上守护历史更新程序，重用原感知 lifecycle/Artifact 提交器和权威查找。它没有引入第二写入方，台账，控制器或执行授权。

`harness.transcript._resume_records` 解码常见的 V1/V2 绑定字段，证明旧版 record/payload 关联，预测选定的旧版时代，并构建第一输入记录。`harness.resume_effects` 验证和编码负责方义务。Coding 供应 version/namespace 规则，标称构造器，摘要，意向匹配以及运行时准备发布。历史的成功从未授予当前执行或重试决定权。

### 可选的活跃 Session 延续

私有的 `harness.session._resume_continuation` 配置由 Coding 现有的 AgentSession 选择，继承了原来的 AgentProductSession。它在同一实例上拥有固定的 candidate/input/publication/once 分发程序，重用原来的关系图，提示词，请求证据和写入方准入，不创建平行的实时会话控制器。

## Worker 与 Plugin Runtime 边界

### 常规 Worker 准备与 Windows 启动尝试的资源保管

内部的 `harness.session._worker_provider` 集成驱动原生准备在同一任务中，并拥有返回的 Graph/Prepared 移交，面可见度，提交和释放 -once 集成。Worker 拥有 attempt/preparation 状态机和原生释放证明；PackageProduct 坐标 Product quiescence，舞台重试，坚持历史重考，恢复证据高于 Worker 的 ReceiptIO 和历史名称规则；Coding 保持 selection/currentness，绑定请求准入，并薄面额条目。

选定 Worker 符号查询运行通过有明确决定权上限的已申报只读面；注册跟随普通的 Session 生命周期，失去或退休的 Session 会使未完成的代理无效。

### Plugin 审批、选择、与生命周期

- 审批在两个原生 Plugin 日志上拥有有序的 Plugin 恢复父级协调(检查入学人数、可重新考核的入学人数以及封存确切的成员关系)；不存在第二个父级注册表或交叉日志事务。
- 选择预检和 Product 准入仍然有别于软件包安装和 Session 的使用；Session 回执将所选的装配套件，软件包修订版本指纹套件和目录代次套件标注。
- 管理能力 Plugin 启动拥有部分收购回滚：如果中途收购失败，则以反向顺序进行注册解风，而不留下活面。

## 由 Product 负责的排除项

除非单独接受的边界记录表明 Product 的多次实际执行，否则 Product 仍属以下所有：

- 提示词，模型默认值，领域词汇和策略默认值；
- 用户意向解析和 Product 操作解析；
- Method - 对 Work 准备和 Product Work 执行；
- Product 事件词汇和最终 UI 投影；
- Product 存储根目录，保留策略和交付物含义；
- 云租房，计费策略，凭据和 AppService 授权。
