# 21 能力组合与替换

产品可以声明“需要代码语言服务”，但真正提供服务的是某个工作区内已经挂载的实例。区分能力名称与实例，才能判断哪些资源可以复用、何时应当释放。

## 从声明到实例

| 概念 | 示例 | 决定什么 |
| --- | --- | --- |
| 能力 ID | `coding.lsp` | 稳定地标识所需功能 |
| 能力组合包 | 实现该能力的运行时、资源和内部绑定接口 | 哪些组件一起提供能力 |
| 挂载策略 | `disabled`、`on_demand`、`always` | 不启用、按需启用或始终请求 |
| 已挂载实例 | `coding.lsp@workspace:<workspace-id>` | 本次绑定属于哪个工作区 |

产品选择策略，Harness 规划依赖、解析具体提供者并执行绑定。运行时管理实例的存续，查询和展示读取其投影。查看依赖图不会触发实例启动。

## 依赖检查

若 B 是 A 的必需依赖，先绑定 B 再绑定 A，释放时先 A 后 B。可选依赖允许缺席。即使作用域相同，也不能据此跨产品复用实例。进程级实例不能直接保存只在一次会话内有效的对象。规划阶段应报告缺失的必需依赖、完整的循环路径、作用域冲突及未声明的跨产品依赖。

例如，进程级组件若缓存首个会话的工作区工具，第二个会话可能误用此前的目录和权限。应按作用域重新取得依赖，或通过允许的稳定引用访问当前实例。

## 更换实现

能否替换由能力声明、提供者来源和刷新边界共同决定。更换可热更新的资源时，使用新版本统一发布。若变更影响不能在线替换的依赖，保留已发布实例并明确提示需要重启。替换一个提供者不能让持有旧引用的调用方继续访问已释放的实例。

**设计依据**　[挂载](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/capability-dependency-and-mount-lifecycle.md) · [替换](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/capability-variation-and-replacement-boundary.md) · [刷新](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-resource-refresh-boundary.md) · [组件职责](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/current-owner-map.md)

---

[← 目标推进与工作验收](20_goal_execution.md)　·　[目录](00_index.md)　·　[Plugin 与 Extension →](22_plugin_extension.md)
