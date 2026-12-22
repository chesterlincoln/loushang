# Harness 控制面的运行机制

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/control-plane-runtime-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/control-plane-runtime-boundary.md)（机器辅助翻译）

本文摘录扩展路由的设计。授权和审批契约见 [策略和审批重新设计](policy-approval-redesign.md)。

## Extension 路由

### 路由声明与解析后的路由

在 `loushang.harness.extensions.routing` 中，Harness 将扩展自行声明的路由与运行时解析出的路由分开管理。

```python
@dataclass(frozen=True)
class RegisteredExtensionHandler:
    local_route_id: str
    event_name: str
    handler: Callable[[object, object], object | Awaitable[object]]
    priority: int = 0
    after: tuple[str, ...] = ()
    before: tuple[str, ...] = ()
    on_error: Literal["skip", "fail_chain"] = "skip"
    metadata: Mapping[str, object] = field(default_factory=dict)


@dataclass(frozen=True)
class ResolvedExtensionRoute:
    route_id: str
    extension: LoadedExtension
    registration: RegisteredExtensionHandler
    registration_index: int
    source_info: SourceInfo[Path]
```

解析后的路由保留扩展对象，供各扩展的上下文工厂、来源诊断和运行时错误回调使用。`ExtensionRoutePlan.from_extensions()` 对每一代扩展集合只编译一次注册信息，并按事件公开解析结果。分发时传入当前请求的上下文工厂。为新的工作目录构造路由器不会重新编译计划，也不会重复报告校验诊断。

在同一扩展的同一事件内，显式指定的 `local_route_id` 必须唯一。规范路由 ID 如下。

```text
<extension_id>/<event_name>/<local_route_id>
```

每个组成部分先规范化，确认非空后按 UTF-8 做百分号编码，再拼接起来。RFC 3986 规定的非保留字符原样保留，`/`、`%`、`#`、Unicode 字符和空白字符均须编码。因此，`#duplicate-N` 后缀可保留给规划器生成的标识，不会与声明中的组成部分冲突。`route:` 引用使用编译后的计划公开的、已编码的规范 ID。

排序引用采用无歧义的限定语法。

- `route:<canonical-route-id>` 目标正好是路由；
- `extension:<extension-id>` 只针对当前事件的所有活动路由从该扩展中。

`legacy-0001` 等自动代号由注册顺序生成，用于旧版处理器，不是公共十字扩展引用契约。明确重复本地的 ID，自引用，畸形引用，缺失的活性引用产生鲜明的诊断信息。引用到一个不活跃的可选扩展被忽略，因此使扩展失效不会产生命令噪声。

`ExtensionSurfaceDescriptor` 生长同样的 `after`，`before` 和 `on_error` 田。这些字段描述贡献顺序，并保持可选性，因此现有的构造器保存行为。`LoadedExtension` 获得默认的 `handler_registrations` 字段。注册是负载后的权威运行时来源；`hooks` 是一颗兼容性投影。

对于不携带注册的 `LoadedExtension(hooks=...)` 和遗留扩展对象，计划编译以扩展顺序合成注册，映射插入顺序和处理器列表顺序。当存在明确的注册时，加载器从它们中衍生出兼容性 `hooks` 投影；相互冲突的双输入生成一个诊断，而不是运行一次处理器两次。

API 的贡献仍然是来源兼容的：

```python
api.on("context", handler)
api.on(
    "context",
    handler,
    route_id="redact-secrets",
    priority=20,
    after=("extension:base-context",),
    on_error="fail_chain",
)
```

现有的清单 `handler` 字段不是一个可靠的运行时路由标识，在此批次中不用于排序。Runtime 订单由注册 API 或程序接口描述符宣布。未来的清单扩展必须添加一个明确的路由 id 和精确的 API/manifest 匹配，与无法匹配且模棱两可的诊断信息匹配；它不能从事件或 Python 函数名中推断标识。

### 稳定顺序

顺序按事件编译，具有这些优先规则：

1. 仅活动路由；
2. 明显的 `before` 和 `after` 边缘；
3. 对其余已就绪的路由，优先选择优先级数值较大的路由。
4. 最初的扩展和处理器注册顺序作为最后的打结者。

规划器计算出紧密相连的组件，在组件之间保留边缘，在地形学上对缩合的关系图进行排序。现成集使用 `(-priority, registration_index)`。循环产生带有受影响的路由标识的 `extension_route_order_cycle` 诊断；该组件的内部边缘被放弃，其路由使用优先级+注册顺序。进入、离开和无关的循环制约仍然有效。路由器从不根据文件系统计数顺序选择不同的赢家。

### 分发模式

`ExtensionRouter` 在编译的计划上提供了四个产品无关操作：

- `observe`：引用每路由并收集非 `None` 结果；
- `first`：在注入谓词接受的第一个结果时停留；
- `reduce`：让一个注入的归约器将每个结果与不透明状态结合；
- `intercept`：减少专业化，其归约器可能停止链条。

通用还原契约是：

```python
@dataclass(frozen=True)
class RouteStep(Generic[S]):
    state: S
    stop: bool = False


Reducer = Callable[
    [S, object, ResolvedExtensionRoute],
    RouteStep[S] | Awaitable[RouteStep[S]],
]

async def reduce(
    event_name: str,
    state: S,
    *,
    event_factory: Callable[[S, ResolvedExtensionRoute], object],
    reducer: Reducer[S],
    context_factory: Callable[[LoadedExtension], object],
) -> RouteStep[S]: ...
```

每个路由都会收到从最新的状态中创建的事件。`None` 的处理器结果跳过归约器。归约器收到解析的路由，所以 Product 诊断信息保留来源标识。递减器可以是同步或异步；归约器，事件工厂和谓词错误是 Product 错误，宣传不变。只有处理器调用受路由的 `on_error` 管理。`stop=True` 随最新状态立即返回。`observe` 返回命令的非 `None` 结果，`first` 返回第一个谓词匹配或 `None`。

Harness 附表处理器包含处理器失败；Product 代码验证和解释 Product 特有结果。这可以取代重复的循环，而不将 `AgentMessage`，`ToolCall`，会话决策，提示词或交付物类型移动到 Harness 中。

`ExtensionDispatcher` 仍为兼容外观层比 `ExtensionRouter`。它现有的 `dispatch`，`dispatch_first_truthy` 和 `dispatch_input` 行为仍然保持稳定。

处理器失败时：

- `on_error="skip"` 记录来源信息含诊断，引用运行时错误回调并持续；
- `on_error="fail_chain"` 记录同为诊断，在引用回调后加高一个带类型的 `ExtensionRouteError`；
- 取消异常不转换为诊断信息；
- 无效的 Product 结果由注入的 Product 归约器报告，而不是通用的 Harness 路由报告。

运行时错误回调是最佳的：回调失败不能轮次 `skip` 路由进入失败的链条。对于 `fail_chain`，路由器总是从原来的处理器错误中提升 `ExtensionRouteError` 链。路由器捕获 `Exception`，而不是 `BaseException`，所以取消，进程退出，键盘中断则保持正常的传播。

`ExtensionResourceRuntime` 为资源钩子消耗了同样编译的路由顺序，但保留了贡献汇总语义。这样可以避免第二次排序实现，同时在焦点资源运行时中保持资源结果的解译。
