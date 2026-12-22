# PLC7 · `coding.arch.default` 作为第二个能力提供方

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc7-contract.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/harness/plugin/plugin-lifecycle-plc7-contract.md)（机器辅助翻译）

## 设计决策

`coding.arch.default` 是第二个完整 Bundle 能力提供方。它使用相同的软件包解析，声明，执行审批，精确的负责方准入，组件宿主，Session 关系图，负责方代次，Product Session，停用路径作为 `coding.lsp.default`。

PLC7 必须用一个接受一组有序的第一人 Provider 规格的 Coding 能力-Plugin 组成来取代 LSP-shaped Product 组成接合。LSP 和 Arch 可能保留私有的 Product 适配器，但他们不能拥有对等的装配根目录或独立发布 Session 关系图。

Arch 套装是 PLC7 中 LSP 中的独立：

```text
coding.arch -> harness.workspace(read, list, search)
```

LSP 的 `semantic` 面是会话 - control 接口，而不是中性架构事实协议。PLC7 因此不声明合成对等物依赖。在 Coding 接受狭义的使用方负责的事实端口和 LSP 适配器之后，后一档可能才会添加一个可选的边：

```text
coding.arch -. optional .-> coding.lsp(semantic)
```

## 精确标识

| 关切 | 标识 |
| --- | --- |
| Plugin | `coding.arch.default` |
| Provider 贡献项 | `coding-arch-default` |
| 能力 | `coding.arch` 契约 v1 |
| 工具贡献项 | `coding-arch-tools` |
| 工具目录 | `coding.arch.tools` 修订版本 1 |
| 工具 | `inspect_import_graph` |
| Provider 来源 | 经核实的第一当事方软件包修订版本 |
| Product 范围 | 精确 Coding Session 范围 |

能力只暴露使用方相关的有类型的方面：

- `analysis` 用于确定性分析器操作；
- `tool-runtime` 用于被接纳的同级模块工具包；与
- `diagnostics` 用于绑定的 analyzer/cache 诊断信息。

语言提供方，事实缓存记录，索引文件，迁移锁和配额核算仍然是私有的 Bundle 内部。它们不会成为环境服务或公共 Plugin 方面。

## Product 配置与私有状态

Provider 收到一个严格版本的绑定文档，包含绝对工作区根目录，绝对 Product 负责私有数据根目录，私有状态模式版本，正字节配额。未知，缺失，相对，布尔整数或者在激活之前离域值失败。

私有索引的状态遵循这些规则：

1. 其路径仅来自 Product 绑定输入，从未从可变的 Plugin 来源字节中衍生出来；
2. 每个持久化文件是模式转式的，以原子方式被替换；
3. 不相容的模式被围起来重建或由明确版本的操作迁移，从未乐观地解释；
4. 失败的写入保留了最后一个完整的版本；
5. 配额在发布之前被检查，不能被缓存刷新绕过；
6. 禁用、删除、停用和私密数据删除仍然不同；与
7. Provider 处置器只关闭自己的代次，绝不删除私有数据。

## Provider 与工具职责归属

Provider 工厂只收到已声明的依赖方面和不可变绑定输入。它返回一个 Bundle，它的两侧共享一个运行时负责方。处置者拒绝一个外国或混合的负责方套装，并且准确负责方代次是幂等的。

文档支持的同级模块 `tool_pack` 只要求 `tool-runtime` 面。工具负责方阶段的 `inspect_import_graph` 隐形，提交仅在能力代次可用后，在 Provider 处置前退役。`on_demand` 控制初始工具激活，而不是 Provider 标识或信任。

无 CLI/bootstrap 调用方在切换后可直接调用 `register_coding_arch_tools()`。兼容性导出只有在无法建造、注册、公布或退休一个实时工具的情况下才能保留。

## 一个装配和生命周期

`coding-architecture` Session，Product 编译执行一个有序的操作：

```text
resolve Base/LSP/Arch package revisions
  -> compile one Product Plugin plan and selection
  -> approve executable Definition groups
  -> admit both Capability Providers and sibling Tool packs by exact owner
  -> construct one Component Host
  -> bind Workspace, LSP and Arch in one Session Graph
  -> capture typed Tool consumers
  -> stage and atomically publish all owner generations
  -> publish the usable Product Session
```

失败在任意点的回滚阶段为工具代次，按反依赖顺序构造提供方。没有失败会回到直接 Arch 构造或工具注册。

活性会话将他们的精确 Arch 软件包，实例，私有状态模式，能力代次和工具准入钉入。Update/disable/remove 只影响新的会话，并产生常见的 Plugin 生命周期所使用的相同的重启要求的证据。停用只在工具和能力负责方回执结算后才完成；清理重试无法报告虚假的终态。
