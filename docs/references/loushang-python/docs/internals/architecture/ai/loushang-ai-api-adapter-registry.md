# Loushang AI API 适配器注册表

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/loushang-ai-api-adapter-registry.md)

本文记录当前 `loushang.ai` 的 API 适配器注册及路由边界。

## APIAdapter

`APIAdapter` 是唯一正式术语，直接定义为协议（Protocol）：

```python
class APIAdapter(Protocol):
    api: str

    def invoke_raw(self, request: ProviderRequest) -> AsyncIterator[RawPart]: ...
```

适配器按 API 语义转换请求和响应，例如 `openai-responses`、`openai-completions` 和 `anthropic-messages`。它不是模型服务 `Provider`，也不负责模型目录。

## APIRegistry

`APIRegistry` 维护 `api -> APIAdapter` 的通用适配器映射，提供：

- `register_api_adapter(adapter, source_id=None)`
- `get_api_adapter(api)`
- `list_api_adapters()`
- `unregister_api_adapters(source_id)`
- `clear_api_adapters()`

注册时会验证 `api`、`invoke_raw(request)` 和可选的 `validate_request(request)`；重复 API 注册立即失败。

内置适配器由 `register_builtin_api_adapters()` 注册。进程级高级配置通过 `loushang.ai.advanced.registry` 使用同一套适配器术语。

## ProviderRegistry

`ProviderRegistry` 保留厂商专用适配器优先路由，键为 `(provider_id, api)`。解析顺序固定为：

```text
ProviderRegistry exact (provider_id, api)
    -> 命中：厂商专用 APIAdapter
    -> 未命中：APIRegistry.get_api_adapter(api)
```

这两层不是两套模型选择机制。调用前已经获得 Endpoint 完整、包含生效配置的 `Model`；注册表只选择如何执行该 `Model` 所声明的 API。

## 调用链

`stream()` 和 `complete()` 共享以下路径：

```text
Model
-> ProviderRequest(model=Model, ...)
-> ProviderRegistry.resolve_api_adapter(model.provider_id, model.api)
-> APIAdapter.invoke_raw(request)
-> RawPart
-> AssistantMessageEventStream / AssistantMessage
```

`ProviderRequest.mode` 区分 `stream` 和 `complete`，不会产生第二条适配器路径。

## 边界

- `ModelRegistry` 维护 `Provider -> Endpoint -> Model` 目录并返回完整的 `Model`。
- `ProviderRegistry` 维护厂商/API 精确适配器路由。
- `APIRegistry` 维护通用 API 适配器的回退路由。
- `APIAdapter` 执行协议转换，不选择 Endpoint 或 Model。
- 公共调用仍只传 `Model`，不注入注册表或单独传入 Endpoint。
