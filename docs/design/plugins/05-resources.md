# PL04 · 预览与取用提示和 Skill

[工作依据](../../baseline/plugins/resources.md) · [作者格式和外部契约](../../proposals/plugin-resources.md) · [实例](04-instances.md) · [评审与证据](../../reviews/plugins/resources.md)

在工程根目录运行 `cargo run --frozen -p loushang --example plugin_resources`。[阅读室示例](../../../examples/plugin_resources.rs)装入内置提示与本地引文规范，按来源从列表选取条目。用户允许预览本地 Skill，拒绝将它用于输入，并用获准的提示构造提纲。撤权后再次使用旧选择会失败。示例不调用模型。使用本地包需要 Linux x86_64、支持 openat2 的内核和正常的 procfs。

## 编写一份包

从[本地样本](../../../data/resources/desk.json)和[内置样本](../../../data/resources/base.json)开始。两者均为 UTF-8 JSON，resource_version 为整数 1。每个包有 id、可选 dependencies 以及 1–32 个 resources。每项都要写明 name、kind（prompt 或 skill）、description 和 text。ID 和名称限 1–64 个 ASCII 字母、数字或下划线。包名和资源名分别查重，资源名在两种资源间共用。原件最多 65,536 字节，说明最多 512 字节，单项正文最多 32,768 字节。详细字符、版本和依赖限制见[字段表](../../proposals/plugin-resources.md)。

正文就是要传递的无参数文本。换行和制表用 JSON 的 LF、TAB 转义。宿主不解释其中的命令、路径或模板。请勿把私有内容写入名称或说明，元数据可能供选择者浏览。旧 v1 工具声明按原接口使用，两种清单不会相互装入。

## 受信嵌入者如何使用

1. 从 `loushang::harness::plugins::resources` 导入 Catalog、Package、Kind 和 Action。用 `Catalog::new()?` 为一个已认证的产品、工作区、目标、会话和写者创建空目录。宿主独占目录及所有许可和票据。任何变更或读取都要与撤销和写者切换串行至返回。检查器要先有权读取完整原件。
2. 用 [Directory](../harness/04-plugins.md) 打开管理者选中的专用本地目录，只接受 names 中列出的单名。调用 `Package::local(&dir, "desk.json")` 或 `Package::builtin("library", bytes)`。宿主保留已选根路径到来源目录标识的对应表，只有获准者才能查看该路径。用 info 核实来源、原件修订、依赖及资源说明、字节数和摘要。列表没有正文字段。作者可以在说明中重复正文，展示前仍需核查披露范围并安全转义，禁止将来源、说明或正文直接写入日志。
3. 用 `prepare` 提交完整目标组，含保留项和依赖。对照 `plan.selected()` 与 `catalog.list()` 检查影响。按独立核准的准确来源、Revision 和去重 Kind 集合逐包 `plan.grant`。审批主体、原计划、范围、策略和期限由宿主关联。仅知道摘要无法取得授权。用 `replace` 消费计划与许可，在 Start、Commit 两次按原输入顺序核对整组的当前身份、来源、依赖版本、取消、期限及预算。检查函数只能做有界、无副作用的同步检查。
4. 从 `list()` 选定准确来源、修订、种类及名称后，在同一代为每个可选项执行 `bind`，在宿主保存 Ticket、generation 和原请求的对应关系。用户稍后选择时只取回原票据。按查看或准备候选输入调用 `load`，每次都核实真实来源、包修订、正文摘要、范围、体量及 Action。只在允许后使用 Loaded 的 `text()` 和 `request()`。后者记录相应代次、包、条目和用途。保留证据时须在借用结束前按权限复制所需字段并关联原请求，不接受外部提供的同形字段作证。
5. 查看不许可准备输入。准备输入不许可发送。跨请求使用前必须再次核对当前权限与代次，不得把预览副本交给模型。持久记录、模型发送、工具调用及执行各有单独的授权。成功发布同一内容也全部换代。正常卸载走已批准的空组。撤销须先停止接收请求，再直接 `revoke()` 或关闭。切换目标、写者、会话或重开均需新目录和新批准。已交付的副本无法由撤销收回。

| 现象 | 处理方式 |
| --- | --- |
| 检查报 Version、Schema、Bytes、Json 或文件错误 | 按分类纠正原件或目录。重新选择所有需要的包，禁止绕过受限目录或隐式回退。 |
| prepare 报 ReservedName、NameConflict、Missing 或 Cycle | prompt 和 skill 在此阶段作为保留名拒绝。按原输入、包内声明或依赖下标定位，均从零起。改名或补齐依赖后重新准备。 |
| grant 报 Denied，replace 报 Assembly 或 Activation | 核实审批所对应的尝试及准确的来源、修订、种类和预算。替换失败保旧，重新准备并授权。结果不明先核查当前组和代次。 |
| bind 报 Inactive，load 报 Stale | 条目缺失、种类不符或原选择失效。终止该请求，重新呈现和选择。不得拿迟到的名称重绑。 |
| load 报 Rejected 或 Execution | 前者保留 Product、Budget 或 Cancelled 原因。后者说明已进入查询但未获核实的正文。均不交付文本。先查权限或核对原件，不能自动重试。 |

## 内部约束

[解码](../../../src/harness/plugins/resources/package.rs)复用 PL01 固定目录项与有界读取，内置和本地共用 F01 校验。按完整原件计算修订，按解码后 UTF-8 字节计算每项摘要。私有候选只向 PL02 和 PL03 提供名称、依赖及固定操作投影。原件与只读正文分别冻结。公开元数据不会返回原件或正文。声明方无法取得实例、授权回调或宿主引用。

[Catalog](../../../src/harness/plugins/resources.rs)持有唯一的 [Runtime](../../../src/harness/plugins/instances.rs) 和当前元数据。每个包的不可变正文数组在计划中按输入下标保管。PL03 按依赖次序回调时，通过唯一修订和来源确定该下标，将对应数组移交给一个 Reader，不向依赖者导出正文。每次成功发布只由底层注册表产生整组代次，Catalog 直接借用它作相等性检查，不依赖时间顺序。独占调用内完成提交、逆序释放旧实例与替换元数据，期间没有额外用户回调或可恢复失败点。取消只在核查时生效。回滚、换代、卸载、撤权与关闭均按 PL03 释放实例。旧票据不持有正文或原件。未消费计划仍由宿主持有，失效后应立即丢弃。

读取先核对组代次，再由 PL03 验证句柄的实例代次及准确修订。只有操作、名称、来源与元数据一致才调用逐次准入函数。Reader 查找同名同种类的文本，交付前再次检查长度和摘要。Loaded 借用目录，不能并发换代。此刻之后由宿主治理副本。

每组至多 64 包，原件合计最多 4 MiB。另计解码后的文本、元数据、路由与构造临时值。旧组和新组可同时存在，宿主还要约束预检前的候选总数、未决计划、票据、会话和副本数量。检查回调及同步 I/O 无抢占能力。工具共同发布、原生多根发现、产品参数展开和跨端恢复见[待联调项](../../baseline/plugins/resources.md)。

## 复验

执行 `cargo test --frozen --lib harness::plugins` 和 `cargo test --frozen --test plugin_resources --test plugin_resource_edges --test plugin_instances --test plugin_host`，再运行本页示例。[契约测试](../../../tests/plugin_resources.rs)覆盖作者输入、冲突、授权、刷新和撤销。[补充回归](../../../tests/plugin_resource_edges.rs)追踪五段文本的来源、换目录、拒绝分类和 64 包换代。[内部测试](../../../src/harness/plugins/resources/tests.rs)核对正文损坏不交付以及原件和实例持有的正文实际释放。
