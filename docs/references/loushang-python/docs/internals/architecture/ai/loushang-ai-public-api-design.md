# `loushang.ai` 公共 API 设计

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/loushang-ai-public-api-design.md)

## 设计目标

该包暴露调用一个具体模型所需的最小稳定接口。模型调用使用调用前选定的端点及凭据。产品编排、Session 状态和配额控制均不属于调用层。凭据生命周期见[认证](../../../auth/oauth.md)。

稳定的调用链路为：

```text
bound Model + Context + CallOptions
-> ProviderRequest
-> protocol adapter
-> raw stream parts
-> runtime and assembler
-> public events / AssistantMessage
```

## 根包

根包导出：

- `stream`
- `complete`
- `complete_structured`
- `get_model`
- `list_models`
- `Model`
- 公共的上下文、消息、工具、事件、用量、选项、认证及错误类型

高级注册表、加载器、规范化、提供商、定价、工具转换及追踪辅助函数保留在各自负责的子包中。

公共调用函数不接受注册表对象。适配器注册是通过 `loushang.ai.advanced.registry` 完成的进程级高级配置。

## 模型标识

通过以下具体三元组选择模型：

```text
provider:endpoint:model
```

绑定后的 `Model` 承载调用所需的生效端点事实：

- 提供商及端点标识
- API 协议
- 基础 URL 声明
- 区域及 lane 元数据
- 能力
- 认证声明
- 端点静态请求头
- 适配器配置
- 默认值
- 定价
- 可选的上游模型 ID

调用绝不会改变已选定的端点。

## 目录加载及绑定

加载器有三项职责：

1. 读取 JSON
2. 严格校验每个受支持的字段
3. 构建原始提供商树

`ModelRegistry` 是唯一的绑定职责方。在构建期间，它向每个模型应用一次端点事实、推导受支持的默认值、冻结索引并暴露只读查询。

以编程方式构建领域对象与从 JSON 加载对象，遵循相同的布尔值、整数、模态、价格、认证、适配器及默认值约束。

每个端点必须声明字面量基础 URL 或基础 URL 环境变量。创建任何 SDK 客户端之前，运行时展开必须得到非空且已完全解析的 URL。

## CallOptions

`CallOptions` 是冻结的严格数据类：

```python
CallOptions(
    cancellation=None,
    auth=None,
    headers={},
    cache_retention=None,
    cache_key=None,
    max_output_tokens=None,
    temperature=None,
    timeout_seconds=None,
    idle_timeout_seconds=None,
    retry=None,
    trace=None,
    pairing_mode="strict",
    reasoning=None,
    tool_choice=None,
    output=None,
)
```

在构造阶段执行校验。运行时绝不会静默接受旧版形式或强制转换无效值。

`timeout_seconds` 是一次完整尝试的权威超时设置。
`idle_timeout_seconds` 是原始流数据片段之间的权威超时设置。

## ProviderRequest

`ProviderRequest` 仅包含动态调用状态：

```python
@dataclass(frozen=True, slots=True)
class ProviderRequest:
    model: Model
    context: NormalizedContext
    options: CallOptions | None
    base_url: str
    headers: Mapping[str, str]
    mode: Literal["complete", "stream"]
    max_output_tokens: int | None
    reasoning_effort: str | None
    reasoning_enabled: bool | None
    temperature: float | int | None
```

从 `request.model` 读取静态事实。请求头为只读，URL 已完成解析。

## 协议适配器边界

生产适配器为：

- `AnthropicMessagesAdapter`
- `OpenAIChatCompletionsAdapter`
- `OpenAIResponsesAdapter`

每个适配器精确实现以下接口：

```python
def invoke_raw(request: ProviderRequest) -> AsyncIterator[RawPart]
```

可选的 `validate_request(request)` 钩子可以在调用之前拒绝不兼容的模型配置。在注册时检查一次适配器签名。重复注册 API 会失败。

协议适配器仅包含传输协议映射。它们不识别产品令牌类型，不推导账户标识，不选择端点，也不负责凭据生命周期。

## 适配器配置

受支持的适配器数据类如下：

### OpenAICompletionsConfig

- `store`
- `developer_role`
- `streaming_usage`
- `max_output_tokens_field`
- `reasoning_effort`
- `reasoning_effort_map`
- `strict_schema`
- `assistant_reasoning_content`
- `reasoning_format`

### OpenAIResponsesConfig

- `developer_role`
- `max_output_tokens`
- `prompt_cache_key`
- `long_cache_retention`

### AnthropicMessagesConfig

- `fine_grained_tools`
- `interleaved_thinking`
- `long_cache_retention`

未知配置键无法通过校验。

## 认证边界

调用层仅接受：

- `ApiKeyAuth(value)`
- `OAuthBearerAuth(access_token, extra_headers={...})`

模型的生效认证声明定义主要认证请求头及前缀。认证继承采用完全替换：

```text
model auth
else endpoint auth
else provider auth
else no auth declaration
```

最终请求头按以下顺序合并：

```text
endpoint static headers
-> primary credential header
-> bearer extra headers
-> call headers
```

后续任何一层都不得替换主要凭据请求头。

模型调用使用已有凭据。[loushang.ai.auth](../../../auth/oauth.md) 负责登录、续期和凭据存储。应用负责浏览器交互。

## 上下文与能力校验

在移交提供商之前，所有上下文均转换为 `NormalizedContext`。以下事项严格校验：

- 顶层上下文键
- 消息角色及组成部分
- 工具名称及模式
- 工具参数映射
- 布尔字段
- 用量中的令牌计数及费用值
- 工具调用与工具结果的配对

默认配对模式为严格模式。修复需要显式指定，并发出诊断信息。

能力校验使用实际生效的模型，在调用适配器前拒绝该模型不支持的流式输出、工具、推理、结构化输出、温度、附件及图像请求。

## 流契约

原始提供商流必须恰好发出一个终态数据片段：

- 成功（success）
- 错误（error）
- 中止（aborted）

运行时不会为静默结束的流伪造成功。终态不可变；任何事件都不得将错误或中止变更为成功。

OpenAI Responses 中与长度有关的不完整状态属于成功截断。
未分类的不完整状态属于协议错误。

## 用量

用量规范化遵循以下规则：

- 仅包含用量的最终数据块产生用量更新
- 推理令牌不重复计入输出令牌
- 部分提供商用量仅更新实际存在的字段
- 有效的提供商总计值予以保留
- 最终消息的用量和费用仅组装一次

当所需的定价未知时，费用保持未知。

## 错误

`AIErrorInfo.code` 的类型为 `AIErrorCode`。原始提供商错误码在提供商边界进行映射；未知原始错误码保留在 JSON 安全的详情中。

根包的模型查询将查找不到模型或存在歧义的失败映射为专用的类型化异常。

## 追踪

追踪采用允许清单。可以记录安全的标识、状态、重试、令牌计数及字符计数字段。

追踪排除：

- 请求头和凭据
- 提示词和响应体
- 文件路径
- 任意嵌套载荷
- 异常消息
- 工具参数值

工具参数仅以键名以及内容和命令的字符数进行汇总。
