# 会话资源刷新

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/session-resource-refresh-boundary.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/session-resource-refresh-boundary.md)（机器辅助翻译）

## 设计决策

`loushang.harness.session.SessionResourceRefreshRuntime` 拥有已绑定的 Product 会话资源绑定的排序刷新。它用一个小的会话端口集组成了现有的 Harness 资源刷新协调器：

1. 可选择准备绑定的 Product 运行时；
2. 重新装入当前 Product cwd 的绑定；
3. 当阶段代次扩展接口存在时，将未公布的 Extension 代次和运行制成可选的 Product 声明预检；
4. 允许候选项扩展运行时贡献已发现的资源；
5. 应用共享的禁用技能激活策略；与
6. 提交新绑定并重建 Product 的提示词和工具视图。

当绑定的 Extension 运行时曝光舞台代次扩展接口时，重新加载使用更强的 [Extension 与资源代次生命周期](extension-generation-lifecycle-boundary.md)：资源发现和实时的绑定发生于一个未出版的候选项，运行时和资源一起出版，旧的代次仅在之后退休。普通的 `refresh`/`refresh_async` 方法仍然是资源的兼容性路径——只有刷新和运行时没有代次支持。

扩展请求的刷新是失败包含。Harness 通过 Product 回调报告异常，并在刷新成功后才能同步扩展诊断信息。它故意不选择诊断码或用户可见的措辞。

## 产品绑定

产品提供资源加载器，资源绑定持有人，cwd，设置，可选扩展发现运行时，绑定提交回调以及视图重建回调。他们还选择何时要求刷新以及失败是如何记录或提供。承认运行时能力声明的 Product 也可以在候选项的校正值快照之上提供同步，纯预检。Harness 没有导入的 Product 解析器或推断其授权项。

## Coding 绑定

Coding `AgentSession` 绑定 `DefaultResourceLoader`，其解析的资源根目录，禁用技能设置，当前 `ExtensionRunner`，prompt/tool 重建以及 `extension_resource_refresh_failed` 诊断投影。其现存的监视器仍然是 Harness 资源监视器，其 Product 回调选择了手表重载和随后的 Coding 扩展运行时刷新行为。

Coding 保留扩展 API 事件类，并绑定共享的 Extension 会话协调器。资源 - watch 变更输入相同的舞台重装路径，而不是刷新绑定两次。前 `coding.session.resource_refresh_controller` 没有平行的实现。

## 依赖规则

`harness.session.resource_refresh` 可能依赖于 Harness 资源记录，激活和刷新协调。它不得是导入 Coding，具体资源加载器或扩展运行器，Product 设置，Product 诊断信息或 UI/RPC 类型。所有这些值都通过狭义的回调和协议跨越边界。
