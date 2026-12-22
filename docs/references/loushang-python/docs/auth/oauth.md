# `loushang.ai` 身份认证

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/auth/oauth.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/auth/oauth.md)（机器辅助翻译）

认证的整个生命周期由 `loushang.ai.auth` 管理。Agent、Coding、TUI、CLI 等应用层可以展示认证状态或打开授权 URL，但不自行解析令牌、用 OAuth 授权码换取令牌或刷新凭据。

## 公开接口的职责边界

公共 API 将获取认证与使用现有的认证区分开来：

- `await auth.login(model)` 启动配置的 OAuth 流程并返回 `OAuthLoginSession`。它不会打开浏览器，等待用户或者调用模型。
- `await auth.get_auth(model)` 将已有的认证解析为 `ApiKeyAuth` 或 `OAuthBearerAuth`。它可能会加载和刷新一个符合条件的凭据，但从不开始登录或打开浏览器。
- `await auth.status(model)` 报告模型是否已通过认证，以及应用可提供哪些操作。该调用不会执行登录或刷新凭据。
- 如果匹配的 OAuth 适配器支持撤销，`await auth.logout(model)` 会先撤销已存储的凭据，再从 Loushang 存储中移除该模型的凭据。它不会删除由外部来源管理的凭据。

解析的请求对象被明确传递到模型调用：

```python
import loushang.ai as ai

model = ai.get_model("moonshot", "openai-completions", "kimi-k3.1-pro")
request_auth = await ai.auth.get_auth(model)
message = await ai.complete(model, context, auth=request_auth)
```

如果应用已经构造了 `CallOptions`，使用 `CallOptions(auth=request_auth)` 效果相同。一次调用不得同时使用两种传参方式。

## API 密钥

API-key 模型，`get_auth()` 读作模型目录的 `auth.apiKeyEnv` 和 `auth.apiKeyEnvs` 声明。缺失的配置与 `reason="missing_credential"` 和 `configure_api_key` 动作加起来的 `AuthenticationRequiredError`。`status()` 在不提升的情况下暴露了相同的状态。

## 配置驱动 OAuth

标准 OAuth 授权代码流量为模型配置，不是 Python 提供商类：

```json
{
  "auth": {
    "kind": "oauth",
    "provider": "company-oauth",
    "oauth": {
      "client_id": "authorized-public-client",
      "authorization_endpoint": "https://login.example/authorize",
      "token_endpoint": "https://login.example/token",
      "scopes": ["model.invoke"]
    }
  }
}
```

可选的 OAuth 字段为 `redirect_uri`，`revocation_endpoint` 和 `token_endpoint_auth_method`。没有 `redirect_uri`，通用的客户端绑定一个 ephemeral HTTP 回转回调。流程则使用状态校验和 PKCE。标准流量没有 `KimiOAuthProvider`，`GitHubOAuthProvider` 或 `OpenAIOAuthProvider` 类。

### 应用负责的交互

申请决定如何提交授权 URL：

```python
import webbrowser
import loushang.ai as ai

session = await ai.auth.login(model)
webbrowser.open(session.authorization_url)
credential = await session.wait()
```

`login()` 启动回转回调监听器并立即返回。应用程序可能使用浏览器，打印 URL 或者在另一个 UI 中呈现。`session.wait()` 交换回调代码，并保存产生的 `OAuthCredential` 在 `FileCredentialStore` 中。认证软件包从不导入或调用 `webbrowser`。

由此产生的凭据关闭了正常的请求循环：

```python
request_auth = await ai.auth.get_auth(model)
message = await ai.complete(model, context, auth=request_auth)
```

## 凭据与刷新

`OAuthCredential` 持续生命周期状态。`OAuthBearerAuth` 是请求级状态。Model 协议适配器只接收请求级认证和解析头，从不接收生命周期凭据或他们的来源。

在模型申报的认证类型中，解析顺序仍为：

1. 明确请求认证。
2. 明确供应的 `OAuthCredential`。
3. 显性凭据文件。
4. 默认 `FileCredentialStore`。
5. 一个注册的外部 `CredentialSource`。
6. 模型配置的 API-key 环境变量。

提供方管理或通用 OAuth 凭据可以通过模型的通用 OAuth 配置刷新。更新的 Loushang 凭据文件和默认存储凭据以原子方式被写入。

导入的凭据只有在 `CredentialSource` 宣布为 `supports_refresh = True` 时才具有刷新资格；一个兼容的已注册的刷新扩展仍然执行协议操作。在其令牌过期或刷新窗口内不选择加高 `CredentialExpiredError` 的来源。

## 认证扩展注册表

特别认证能力使用 `AuthExtensionRegistry`。注册表目前支持 `CredentialSource` 扩展：

```python
from loushang.ai.auth import AuthExtensionRegistry

extensions = AuthExtensionRegistry([company_source])
request_auth = await auth.get_auth(model, extensions=extensions)
```

模块级 `register_credential_source()` 在默认注册表中注册一个来源。解析器逻辑查看模型的注册表中声明的认证提供商；它没有提供商 ID 或底座 URL 分支。

凭据来源定义了：

- `id`
- `description`
- `recovery_hint`
- `experimental`
- `supports_refresh`
- `matches(model)`
- `load()` 和 `load_file()`

它由另一个应用程序创建的导入认证。它不得执行 OAuth 登录，刷新，撤销，模型调用或 UI 行为。

## OpenAI Codex 外部凭据

`OpenAICodexCredentialSource` 是一个实验性的凭据导入商，而不是 OAuth 登录提供商。它可以从 `~/.codex/auth.json` 读取一个以文件为后端的 Codex ChatGPT 登录，并转换为 `OAuthCredential`。其元数据为：

```text
id = "openai-codex"
description = "Use existing Codex CLI login"
recovery_hint = "Run codex login"
experimental = True
supports_refresh = False
```

Loushang 不拥有 OpenAI OAuth 客户端，不曝光 `auth.login(codex_model)`，也不覆盖或刷新此来源。OpenAI Codex 支持当前导入现有的 Codex CLI 凭据。它不执行 ChatGPT OAuth 登录。Codex 拥有浏览器登录和自动令牌刷新；运行 `codex login` 用来建立或修复它。Codex 可能在 OS 凭据存储中存储凭据，在这种情况下实验性文件导入是不可用的。将 `auth.json` 当作密码处理。

## 凭据存储

`FileCredentialStore` 默认值对 `~/.loushang/auth/{provider}-auth.json`。它用原子替换来写 UTF-8 JSON，用模式 `0700` 来创建目录，并在有 POSIX 权限可用的地方使用文件模式 `0600`。托肯斯被排除在普通对象爬行器之外，决不能被记录下来。

## 错误处理

生命周期失败是结构的认证错误：

- `AuthenticationRequiredError`：无可用的认证；检查 `reason` 和 `available_actions`。
- `CredentialExpiredError`：没有允许的刷新路径存在。
- `RefreshFailedError`：配置的通用或注册的刷新操作失败。
- `InvalidCredentialError`：凭据数据不正确或不兼容。
- `OAuthProviderNotConfiguredError`：通用 OAuth 客户端配置或其回转方向无效。

这些失败发生在提供方请求之前，所以应用程序不会从通用 HTTP 401 推断认证状态。

可运行的上应用示例在 [`examples/auth`](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/examples/auth/README.md) 中。
