# PL04 · 在同一会话内选择和读取提示与 Skill

[现状与待联调项](../baseline/plugins/resources.md) · [目录安全边界](../design/harness/04-plugins.md) · [受信同步实例](../design/plugins/04-instances.md) · [评审](../reviews/plugins/resources.md)

资料阅读室让用户先看来源与说明，选择要使用的指令。查看了一份本地 Skill 后，用户可能拒绝把它交给模型。即使显示名不变，管理员换包后，早先的选择也不能读到替换内容。

## 作者交付什么

内置和本地包用同一份 UTF-8 JSON 契约。示意如下。

```json
{
  "resource_version": 1,
  "id": "library",
  "resources": [
    {"name":"digest","kind":"prompt","description":"摘要格式","text":"先列结论。\n再列每项依据。"},
    {"name":"cite","kind":"skill","description":"核对引文","text":"定位原文并核对页码。"}
  ]
}
```

- 原件至多 65,536 字节，含根深度至多 4，最多 200 个 JSON 值，拒绝重复键、未知字段和位置数组。版本须为整数字面量 1。可选 dependencies 为至多 16 个不同的必选包 ID，禁止自依赖。每包 1–32 个资源。id、依赖名及资源名均为 1–64 个 ASCII 字母、数字或下划线，区分大小写。资源名组内唯一，跨种类也不例外。保留 prompt、skill 两个操作名。
- kind 只有 prompt（提示）和 skill（可复用操作说明）。description 是供选择的单行说明，至多 512 字节。text 是 1–32,768 字节的纯文本。两者去空白后均须非空，禁止控制字符和 PL01 禁止的方向字符及行段分隔符。仅正文额外允许 LF、TAB。按解码后的 UTF-8 计量，原样交付，包括首尾空白。无参数、模板解释、路径、工具、外发或执行语义。
- 将正文置于同一份受检原件，避免另读路径时替换内容。用独立版本字段使原 v1 工具入口拒绝该格式，资源入口也拒绝工具清单。两者各自管理完整组，资源不能声明工具别名。无 Python 包或数据互读承诺。

## 宿主与消费者

新入口为 `loushang::harness::plugins::resources`。一个已认证的产品、工作区、目标、会话和写者独占一个 `Catalog::new()?`。新建为空，所有操作同步。**只有受信宿主持有目录、候选、计划、许可、Catalog 和授权回调**。宿主从关联原请求开始到方法返回串行处理写者、撤销和策略变化。不给模型、提供者或客户端传入这些对象。

1. 先取得受信检查器读取候选原件的权限。对明示的专用本地目录调用 PL01 的 `Directory::open` 和 `names()`，用 `Package::local(&directory, name)` 选择，本地限 Linux openat2、正常 procfs 和可信文件系统。内置用 `Package::builtin(label, bytes)`，标签同 ID 语法。检查时读取并冻结整个小包。两者的 `info()` 只提供 Info。其 source、revision、dependencies、items 标出 PL01 来源、包 ID 和原始文件 SHA-256、依赖与资源。每个 Item 含 name、description、kind、正文 bytes 和 digest（解码后正文的 SHA-256）。摘要为小写十六进制。来源和摘要不能证明信任。
2. `catalog.prepare(packages)` 接收完整目标组，保留项和所有依赖也须重选。至多 64 包，沿用 PL01 的重复来源、ID、贡献和依赖检查。宿主保留输入下标映射。用 `plan.selected()` 和 `catalog.list()` 对照新旧两组 Info，均按输入及声明顺序排列。列表本身只面向获准查看相应元数据的主体。未经核准不得投影来源或说明，说明和正文都按不可信数据处理，防止日志、终端、富文本或提示注入。列表没有正文字段，不保证作者没有在说明中重复私有内容。
3. 根据对原计划的独立批准，为每包调用 `plan.grant(&source, &revision, &[Kind::Prompt, Kind::Skill])`，只列实批的精确去重种类。宿主关联主体、批准、原尝试、依赖闭包与策略版本。不能从候选自动同意。`catalog.replace(plan, grants, check)` 消费该尝试，复用 PL02 的精确许可和 PL03 的受信同步实例。check 在 instances::Phase 的 Start 和 Commit 各接收一次完整 `&[Info]`，按原输入顺序，无外部副作用。核查成功才进入下一阶段。两次都检查当前身份、来源、信任、依赖版本、取消、期限及峰值预算。依赖按拓扑构造，不传正文或权限。提交前拒绝保旧，成功整组切换，逆序释放旧实例后返回。空计划和空许可集也要核准，成功卸载全部。
4. 在呈现选择的同一代调用 `catalog.bind(Kind::Skill, "cite")`，为原请求保存不透明 Ticket。找不到或种类不符返回 plugins::Error::Inactive。不要用迟到的名称去绑定新代。每次 `catalog.load(&ticket, action, allow)` 先核对原句柄。对有效句柄只调用一次 `allow(Request)`。Request 借出 generation（本目录当前代的不透明字符串）、package、item 与 action。Action::Preview 仅供查看，Action::PrepareInput 仅供准备候选输入。宿主对原主体、目标、请求、真实来源、修订、种类、用途及体量逐次判定。拒绝不得进入正文查询。成功返回 `Loaded`，`request()` 给出原请求的元数据回执，`text()` 给出所核实的正文。借用结束前不能可变操作目录。可重复使用同一 Ticket，每次重新批准。无自动重试。
5. 每次成功替换均更换 `generation()`，同名同内容亦然。停止接收旧请求后可直接 `revoke()`，无须新批准，可重复。清空组并作废所有未决计划和旧句柄。关闭、切换范围或写者时弃用原目录，重新选取和审批。不得以可能遭拒的空计划代替撤销。失效无法回收调用者已取得的文本副本，预览不能转作输入。实际展示、留存和外发仍须宿主校验接收者、原请求与当时有效代次和权限。正文与回执不产生审批、发送、执行、工作状态或结果事实。

## 失败、恢复和验证

- 检查及预检沿用 manifest::Error，错误下标从零计。包内重名或字段错误为 Schema，不支持的格式号为 Version，超过原件上限为 Bytes。重新选择全部所需原件，不能回退到其他同名项。新建、绑定沿用 plugins::Error。签发沿用 assembly::Error::Denied。装配沿用 instances::Error 的 Assembly、Activation 分类。拒绝或取消后以新计划重新授权。结果不明先核对当前 generation 和 list，未提供持久幂等回执。
- load 的 instances::Error::Stale 不调用 allow，Rejected 保留 Product、Budget 或 Cancelled 分类，Execution 表示受信查询失败或核验不符，不返回正文。错误不含路径及正文。发现失效必须终止原请求，重新呈现和选择。同步 I/O 和检查不可抢占，宿主限制候选、同时待审计划、已发句柄、文本副本及等待时间，取消时丢弃未提交结果。提交后到达的撤销另行处理。
- 在 PL04-D1 隔离目录运行 `bash validate.sh`。tests/plugin_resources.rs 用独立断言核查格式、来源、逐次读取、冲突、授权与代次。examples/plugin_resources.rs 以本地包和内置包构造实际阅读提纲，验证拒绝与失效。仅覆盖进程内受信宿主和无参数文本。回调中的 Request 是受信宿主向策略检查函数传递的借用视图。不能接收外部构造的同形字段作为来源证明或许可，回执若需跨进程存证，另由产品关联原请求与读取结果。
