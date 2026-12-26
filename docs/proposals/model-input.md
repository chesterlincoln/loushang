# HM02 · 捕获供私有存证的模型输入

[现状](../baseline/harness/model-input.md) · [AI27](../design/ai/27-input.md) · [评审](../reviews/harness/model-input.md)

## 宿主如何使用

一个受信 Recorder 在 record_attempt 中先核对权限、完整模型和当前采样位置。它拥有同时查看两份输入的权限。它调用 harness::model_input::Projection::capture(logical: ai::Request<'_>, prepared: ai::Prepared<'_>) -> Result<Projection, Error>。成功时对象独占一份内容，借用原件结束后仍能核对。所有读取方法都取 &self。

- call_id() -> &str 和 attempt() -> u16 对应本次尝试，不写进内容。重试可出现相同逻辑输入和不同正文。
- logical() -> &[u8] 返回下述模型能见逻辑输入的 UTF-8 JSON，prepared() -> &[u8] 返回 AI 交给发送方的 JSON 值的完整紧凑 UTF-8 编码。二者分别用 logical_digest() 和 prepared_digest() 取得直接作用于相应字节的 SHA-256 原始 [u8; 32]。校验方须同时绑定种类，不能互换。字节不是 HTTP 线上报文，哈希也不是内容来源证明。同版 SDK、投影、序列化依赖和构建特性下，相同内容应当字节一致。原始对象遵循当前 serde_json::Value 的键序和数字表示，核验应读取原字节，解析重编码可能改变顺序和浮点表示，未承诺任意版本或不同实现之间的规范化互通。
- 同步有界操作。错误为 Error::Identity（调用号空或超过 128 字节、含空白或控制字符、尝试编号不在 1..=3、两份模型 ID 不同）、Error::Limit（逻辑或准备任一编码超过 32 MiB、任一原始 JSON 值路径超过 80 层含根、两份输入原始 JSON 合计超 262144 个值、消息和各类列表过大）、Error::Invalid（非有限数字或无法编码）。错误和 Debug 不得输出输入数据。可有多个错误时先验身份，不保证其他错误优先级。失败不交付半份。入口只用于 SDK 预检后同一真实回调，不是校验器或准入点，不能从合成相同 ID 的调用证明模型来源或实际发送。
- 消息数、工具数、单条消息的内容项、单回复的调用数和图片数各自不超过 8192。原始 JSON 包括 prepared.body、每个工具参数 schema、每个历史调用参数以及可选响应 schema。对象键不计独立节点。深度和数量先于递归拷贝。源数据由提供方持有，不能寄望此操作保护不受信适配器自身构造或释放值的成本。上限是本次私有存证配置，超限必须拒绝发送，不能改写或裁剪请求。

## 逻辑 JSON v1

各键必须存在。文本不改写，可选值缺失用 null。仅采集影响模型输入和识别目标所需的公开值。具体协议转换、模板、有效默认值、供应方可见 headers 仍以准备结果为准。自定义适配器必须确保模型可见值都进入 prepare 的返回值，且鉴权信息绝不进入此值。

- 顶层键 version（整数 1）、model、system、messages、tools、options。model 含 id（单个 provider:endpoint:model 字符串）、protocol（openai-completions、openai-responses 或 anthropic-messages）、base_url（声明地址，不能证明实际发送目的地）、upstream_id、region、lane。没有账户密钥、认证来源、定价或供应方模板配置。
- 消息用 kind 区分。user、assistant_text 另含 text。user_content 另含 content 数组。tool 另含 id、content 字符串和 failed。assistant 另含 text、reasoning、calls、images、stop（complete、length、tool_use）。calls 每项含 id、name、arguments。用户内容与回复图片每项用 kind 区分，text 含 text，image、attachment 含 media_type 和 data（带标准填充的标准 Base64）。保留顺序和隔离后实际推理文本。无模型内部证明、历史回复标签、用量、成本或修复计数。
- tools 每项含 name、description、parameters。options 含 streaming、schema、max_output_tokens、temperature、reasoning、tool_choice、cache_key、cache_retention（short、long 或 null）。reasoning 用字符串 default、disabled、enabled 或单键对象 effort。tool_choice 用字符串 auto、none、required 或单键对象 named。这里记录传给适配器的选项，不猜供应方隐含配置。
- 本轮限定投影和独立核验。没有隐式持久化、解码后重发、展示、会话变更、重试或授权。不要直接把请求字节打印、发给其他角色或拼进普通日志。宿主必须在返回 Ok 前另外完成存储确认；取消仍按 AI27，若记录未获确认则独立核实。后续按本机私有来源、采样位置和实际许可绑定，分段增量保管、校验并记录单独的终局。禁止把反复全量 JSON 当作持久追加策略。
