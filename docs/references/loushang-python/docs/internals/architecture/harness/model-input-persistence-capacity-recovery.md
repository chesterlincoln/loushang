# 模型输入的持久化与容量恢复

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/model-input-persistence-capacity-recovery.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/model-input-persistence-capacity-recovery.md)（机器辅助翻译）

## 决策摘要

持久化保证适用于所有已记录的投入。

```text
freeze the exact logical and Provider-visible request
  -> durably commit reconstructable Model Input facts
  -> recheck cancellation
  -> permit Provider transport
```

变更是物理表现和 failure/control 边界：

1. 附加增长的 Model 输入值使用递增的，内容处理的 v2 表示法，而不是重复一个单一的 `messages` 组件；
2. 现有的 v1 事实仍可读，从未隐含重写；
3. 每个 Provider 尝试保留其预传输制备的快照，而一个单独的终态结果则描述所有内部传输重试后的逻辑调用；
4. 模型选择与 Session 活性进行序列化，在发布一个选择事实之前验证稳定的上下文要求；
5. Provider 失败在 AI、Agent 和 Harness 边界之间仍然是有类型的；
6. 在持久化 Model 输入提交和传输之前对精确或保守的请求容量度量标准进行评估；与
7. 溢出恢复使用限定等级的压缩，最多使用一个新的逻辑恢复调用。

此边界不引入第二个会话记录决定权，静默地将对模型可见的内容，重写历史记录标识或将 UI 文本改为输入到重试策略。

## 适用范围

本边界涵盖：

- Model 输入部分的实际代表和重建；
- 会话 JSONL 代表要求的附加费用；
- Model 输入载荷版本和下层的读取器策略；
- Session 选择序列化和稳定上下文要求；
- AI-to-Agent 结构的模型调用失败；
- 逻辑调用结果事实；
- 适配器 -- -- 拥有的请求 -- -- 能力衡量标准；
- 界压缩和1发外溢恢复；与
- 重启，取消，重试，分支，叉和孤立项语义。

## 范围之外

第一个交付没有：

- 重写或删除 v1 Model 输入事实；
- 将 ConversationStore 改为全局 Blob 存储；
- 跨越会话或同级模块分支的不可变内容复制；
- 声明，即 Provider 请求构造或散列成为子线；
- 持续任意 Provider 响应正文；
- 推断账户应享待遇来自乐观的模型目录上下文窗口；
- 在第一个结果片中制作每个 Provider 传输阶段持久化；或
- 静静地总结一个只有文本的模型图像。

## 所需不变量

下列不变量是不可谈判的：

1. **传输前的提交，** Provider 传输号开始，除非准确制备的尝试是可持久重建的，哈希值可核查的。
2. **相同的冻结载荷.** 传输接收载荷，其哈希值被实施；无对模型可见变更发生于屏障之后。
3. **仅限附录历史.** 现有事实，记录 IDs，父级，修订版本和快照 IDs 不由普通负载，恢复或迁移重写。
4. **Active-路径可达性。** A 快照引用仅通过其祖先路径可达事实。分支从不引用同级模块专用节点。
5. **记录.** 每一个编码的 Model 输入记录都留在存储上限内；大型叶片被分裂而不是截断。
6. **失败时拒绝操作.** 缺少，错误的实物，篡改，循环，太深或交叉同级模块引用阻碍重建，传输。
7. **有类型的策略.** 内建的重试和压缩策略消费结构化类别，从不公开的 UI 传言。
8. **无诊断性渗漏。** 持久化失败只包含允许的列项。
9. **序列化选择.** Model 发布不能与当前采样提交序列相交。
10. **Brounded 恢复.** 压缩批次，合并深度，逻辑恢复尝试均有明确的限制。

## Model 输入载荷版本 2

### 记录版本管理

现有的记录类型保持稳定：

- `model.input.component`；与
- `model.input.prepared`。

它们的 v1 编解码器和价值类型仍在注册。V2 由 `ConversationRecord.payload_version == 2` 代表，具有单独的编解码器和值类型；内部的 Model 输入模式和投影版本也是明确的。

混合 v1/v2 记录对一个 v2-aware 读取器有效。新写入只在下层读取器推出关卡满足后才使用 v2。

### 旧版读取器策略

当前的通用解码器保留了未知的种类或载荷版本作为不透明值。行为适合可选的扩展事实，但对于需要的 Model 输入事实来说不安全，因为一个老的读取器可以静默地省略持久化采样边界。

v2 写入启用前：

1. 当需要的核心 Model 输入型使用未知的载荷版本时，释放型桥必须失败时拒绝操作；
2. 对含有 v2 事实的会话，宣布不支持将等级降为比该桥老的二进制；与
3. 当需要严格的下级拒绝时，推出程序必须选择会话兼容性契约中最小的读取器功能或明确叉入较新的会话格式。

只更改记录类型是不够的，因为未知类型也是不透明到当前通用的解码器。

`ConversationPayloadCodecRegistry` 现在允许一个配置将核心载荷类型标记为需要已知的版本。标准 Agent 会话记录配置标记需要的两种 Model 输入类型，所以一个未知的 Model 输入载荷版本与 `unsupported_required_payload_version` 失败；未知的扩展类型仍为不透明。含有 v2 事实的会话不得以比此桥更老的二进制打开。由较老的二进制文件严格强制执行仍需要未来的会话 format/minimum 读取器边界或明确的分叉。

### 按内容寻址的值结构

V2 使用粗体，有类型的，领域分离节点。它不每 JSON scalar 创建一个记录。说明性价值是：

```text
ModelInputNodeRef
  record_id
  ordinal                 # node position inside a bounded bundle
  node_kind
  content_hash

ModelInputSequenceTail
  algorithm_version
  previous_tail_ref | null
  appended_item_refs[]
  total_item_count
  sequence_hash

ModelInputLargeValue
  encoding
  chunk_refs[]
  decoded_bytes
  value_hash

ModelInputNodeBundle
  schema_version
  nodes[]                 # encoded bundle remains below the record ceiling

ModelInputSnapshotV2
  existing invocation/runtime/source fields
  logical_root_ref
  prepared_root_ref
  model_visible_headers_root_ref
  logical_input_hash
  prepared_payload_hash
  outcome = "prepared"
```

小的映射和 scalar 值仍存在于有类型的节点内。附加增长序列，从稳定的再利用中受益的工具阵列，大字符串使用引用。一个大叶子被一个确定性，模式转换算法分割，并在 JSON 解码或传输验证之前完全重建。

逻辑和制备的根目录是独立，因为 Provider 适配器重塑消息。当它们的规范内容和编码匹配时，可以共享同樣的有类型的大叶。per-请求字段仍然位于可重复使用的消息尾部之外，这样它们不会使稳定的序列前缀失效。

### 递增序列规则

一个序列只有在前一个活动路径序列是同一算法和值模式下经过验证的前缀时，才具有递增性。新的尾巴存储只附加或更改后缀引用。一个快照存储仅仅是最后的 root/tail，从来不是累积项或块引用阵列。

如果一个适配器重写一个更早的项目，最长的经验证的前缀可能会被重新使用，而更改后的后缀再次被实现。因此，预计实际增长是：

```text
O(unique materialized content + prepared attempts)
```

这不是一个无条件的 `O(turns)` 声明。

### 打包与存储追加成本

V2 决不能在没有测量约束的情况下乘以单记录附加物。在其生产前，关卡，实现必须至少选择并基准确定：

- 绑定的节点绑定，所以一个普通的尝试会增加一个恒小数的记录；或
- 执行一个 lock/load/fsync 和一个仓库重建的 ConversationStore 批次附件，用于命令的记录批次。

如果绑定的绑定物符合暂时关卡的要求，通用批次 API 就不是一个正确性的先决条件。大型输入可能需要多个绑定，因此批次附件仍然是候选项优化。无实现可使用节点/每平面物化。

### 重建与资源边界

V2 重建：

- 仅解决快照祖先；
- 验证记录类型、正则、领域分离的哈希值、序列计数、根目录哈希值和最后 logical/prepared 哈希值；
- 拒绝循环和 duplicate/conflicting 标识；
- 封顶节点计数，引用深度，并解码字节；
- 可在装入的 Session 内以散列键缓存已核实的节点；与
- 将没有参考准备的快照组件绑定作为孤立项事实处理，绝不作为对模型可见的调用。

Model 输入载荷版本 2 现在使用有类型的值，序列尾，映射根目录和规范 JSON 块节点在绑定的绑定中。普通写法使用 v2，而 v1 仍可读。大型 JSON 字符串符号在确定性 48 KiB 字符块之前是独立对齐的，允许相同保留的 base64 图像在形状不同的逻辑和准备的消息之间共享。Bundles 目标 700 KiB，并使用前切片添加的存储批次扩展。快照只保留了3个根目录，并在传输之前重建与哈希值验证。索引和再利用仅限于已核实的活性路径祖先，有节点，深度，项目计数，解码字节限制。取消可留下孤立项捆；后期尝试只能在校验后从其活跃的路径中重新使用它们。

## 尝试与结果语义

### 已准备的调用尝试事实

现存的每尝试语义。AI 内置传输重试保持一个 `invocation_id`，增量 `attempt`，准备准确的载荷，提交在传输前是新的 `model.input.prepared` 快照。重复使用 v2 节点的相同值；准备的快照本身仍然不同。

`ModelInputSnapshotV2.outcome` 仍为 `"prepared"`。预传输事实无法完成声明，失败或 Provider 验收。

### 逻辑调用结果

第一个结果切片附着在逻辑调用完成所有 AI-internal 重试之后的完全一个隐藏的 `model.call.outcome`。其引用：

- 逻辑 `invocation_id`；
- 每为尝试准备的快照 ID；
- (a) `completed`、`failed` 或 `cancelled` 处置；
- 失败时安全有类型的错误字段；
- 可供使用的最后用途。

坠机可能离开准备的快照而不用终态结果。回放将这些调用归类为 `unknown`；它不会发明终态事实。

AI 曝光了现有制备的与 Harness 无关终态结果记录器请求提交器。Provider 运行时在内部的重试循环达到终端生部后，一次引用它。Harness 提交器通过与它所准备的快照相同的修订版本决定权将结果序列化，并要求结果到引用上，在活动路径上完全排序尝试序列。隐藏结果事实包含没有生成内容或 Provider 响应正文。失败的结果只保留代码，来源，可重试性，HTTP 状态，请求标识，使用，并明确允许列出的 scalar 细节。一个结构化的 Provider 正文可以贡献有边框的标识符形状的 `type` 和 `code` 字段，但绝不是它的消息或任意的响应摘要。现有快照仍为不可变。重试和恢复父级链接仍然是后期恢复切片的一部分。选定的路径投影组均按调用编制尝试，并将缺失的终态事实报告为 `unknown`；它从来没有编造一个失败或完成的结果。伪造一个 off - 路径汇总线程，当存在时保留唯一关联的终态结果。

如果以后的要求要求每个运输阶段都有持久化记录，AI 必须暴露出一个由相同的每样样本承诺序列拥有的哈尼斯中立生命周期观察者。Session 代码不得通过单独的修订版本决定权在重试之间附加尝试结果。

### 提供商重试与恢复的区别

```text
AI transport retry:
  same invocation_id, attempt += 1

Harness retry without changed logical context:
  new logical invocation, retry_of_invocation_id

Compaction recovery:
  new logical invocation, recovery_of_invocation_id
```

恢复和重试没有伪装成另一个 AI 传输尝试。

## 结构化失败边界

### AI

AI 拥有 Provider 特有的解析和稳定的失败类别：

- `context_overflow`；
- `request_too_large`；
- `unsupported_input`；
- `invalid_tool_history`；
- `request_validation`；
- `safety_rejection`；
- `authentication`；
- `rate_limit`；
- `timeout`；
- `service_unavailable`；与
- `unknown_provider_error`。

HTTP 状态限制错误家族，但不会抹去一个更具体的经过验证的 Provider 分类。公用错误文本为呈现，而非策略输入。

### 智能体（Agent）

Agent 保留一个有类型的模型调用失败，并发出一个稳定的失败标识。可选的，允许添加的 `error_info` 值可能伴随 UI/replay 兼容性的助理错误，但基础设施，会话记录，监听器和扩展失败不合成为 Provider 消息。

`error` 和 `aborted` 仍然不同。错误助手不是对模型可见。当前被中止的边界修复被明确审查，因为它是轮次不成功的调用进入后期的对模型可见文本轮次。

### Harness

Harness 坚持终端逻辑结果，对重试和压缩使用有类型的类。Regex 分类仍仅作为不能提供结构化错误的自定义适配器的兼容性回退。

持久化错误细节使用允许列表：

- 状态代码；
- 请求标识；
- Provider 错误类型和代码；
- 本地稳定类别；
- 数字容量字段；与
- 异常级。

任意 Provider `message`，`detail`，响应正文，提示词回声，文件系统路径或对模型可见内容不是默认的持久化。Model - 隐形头和准备的载荷投影继续排除凭据，并以准确的请求事实. 接收一个单独的安全评审。

## Model 选择边界

Model 选择遵循此顺序：

```text
serialize with Session activity / wait for idle
  -> capture one transcript revision and effective context
  -> resolve the candidate Model
  -> derive ContextRequirements through the shared normalized-context analyzer
  -> validate stable requirements
  -> append agent.model_selection
  -> publish the live Model
  -> refresh settings/extensions and emit post-commit notifications
```

第一个切片覆盖稳定的要求，例如图像，音频，文档以及需要的工具输入。Per-调用推理，结构输出，温度，工具选择和流式输出仍然是最后的 AI 预检关切。

校验失败变更没有会话记录事实，设置，实时 Model，扩展状态或事件。提交刷新和观察者失败后报告退化的诊断信息，不能声明表示仅附件的选择被回滚。

AI 预检仍然是强制性的，因为上下文可能在选择之后和下一次采样边界之前的变更。排队模型选择和提示词定购必须进行指定和测试，而不是授权给 UI 计时。

## 请求容量边界

Provider 适配器拥有来自其冻结的请求的度量衡：

```text
PreparedRequestMetrics
  canonical_bytes
  estimated_wire_bytes | null
  message_bytes | null
  message_count
  image_bytes
  tool_schema_bytes
  estimated_input_tokens | null
```

`canonical_bytes` 描述了被冻结的审计代表。除非传输发出完全相同的字节缓冲区，否则它不会被命名为 `wire_bytes`。SDK 适配器提供了保守的传输估计值和安全性差值，而准确的序列化则无法提供。

预算事实决心在这一优先事项中：

```text
account/endpoint runtime fact
  > explicit user endpoint override
  > curated Provider/model limit
  > unknown
```

未知的限度是可以观察到的，但不能成为发明的硬拒绝的理由。有类型的 Provider 容量失败后，恢复可以从已知的限度或保守的减少失败的请求得到一个较小的边框目标；它绝不能进入一个无限制的重试循环。

容量预检发生在 Provider 载荷准备之后和 Model 输入提交之前。一个被拒绝的，未同意的候选项记录安全预检诊断信息，但不是准备好的传输快照。任何请求如达到传输，则仍然存在已承诺准备的快照，但后来被拒绝。

## 有界压缩

在压缩本身服从选定的 Provider 预算之前，无法启用过量流量恢复。

压缩器：

1. 计划轮次输入和输出保留预算之下的安全批次；
2. 准备和预先飞行每份摘要批次；
3. 编制有限度的部分摘要；
4. 通过有界扇形和深度合并部分摘要；
5. 执行一个包含所有摘要 Model 输入快照的最后一段检查点；与
6. 最多开始一个新逻辑恢复调用。

限制包括最大批量，合并深度，总摘要调用，总计来源字节以及恢复尝试。一个没有合法切割的批次明显失败。

包含图像的来源上下文选择一个显式策略：

- 通过具有图像能力的模型进行总结；
- 将图像替换为确定性元数据占位符，并持续 `image_omitted` 降解诊断；或
- 拒绝自动压缩。

没有模式静默丢弃图像语义。最终检查点可继续存储一个合并的汇总和完整的排序快照行；持久化部分 plans/results 只有在压缩中空空难恢复成为接受的要求时才需要。

已执行的标准路径使用默认的占位符模式，记录使用 `image_omitted` 的降解计数，并在 512 KiB 的请求's 规范每次汇总制备消息封装(或更严格的调用方限制)时封顶。会话轮次被打包，最多没有分拆成 16 历史批次；部分摘要在大多数四个层面合并。来源共计上限为 8 MiB，32 共计模型调用，每调用枚携带有界输出令牌储备。一个没有合法切口的轮次在任何模型调用之前失败。所有成功的历史，合并和分裂前缀 Model 输入快照仍然在最后的检查点行中排序。

## 取消、崩溃与孤立项的处理语义

| 最后一个持久化事实 | 传输可能选项 | 回放时的解释 |
| --- | --- | --- |
| 仅 v2 component/bundle | 无 | 孤立项内容; 不是一个调用 |
| 已编写快照，在传输之前已取消 | 无 | 已准备但尚未发送；终端取消如果录入，否则未知 |
| 准备快照，传输启动，进程崩溃 | yes/unknown | interrupted/unknown；从未通过推论完成 |
| 已编制快照 + 失败结果 | 对 | 终端类型化失败 |
| 编制快照加完成结果 | 对 | 终端补全 |

孤儿在仅一个附件的存储中是安全的，只有在通过当前活动的路径可以到达并准确核实时才能再利用。取消从不回滚一个已经持久化记录。

## 现有 Session 与迁移策略

升级后的读取器负载并重建 v1 快照，并在推出关卡后将新的尝试写为 v2。它不会在恢复期间转换以前的事实。第一个 v2 尝试可能实现完整的当前有效输入一次；后尝试再利用 v2 尾巴。

推迟对旧的 v1 重复进行物理再生。接受的未来设计可以：

- 叉入新的会话，并有明确的分界线；或
- 引入保存每个记录 ID，顺序，修订版本的 sealed/compressed 存储段，并解码事实。

禁止将权威 JSONL 重写在原位语义上。
