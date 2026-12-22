# Method 工作方法架构

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/method/README.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/method/README.md)（机器辅助翻译）

## 适用范围

本文档是当前 `loushang.method` 的 canonical architecture note。

历史 design specs 和 experimental methodology 文档可以提供背景和演进理由，但当它们与当前代码、测试或本文件冲突时，优先以当前代码、测试和本文件为准。

## 定义

Method 是面向一类任务的结构化工作契约。

它定义：

- 何时适用
- agent 应扮演什么角色
- 工作处于哪个阶段
- 应按什么 workflow 推进
- 需要遵守哪些 constraints、audit points 和 gates
- 应产出什么 work products 与 acceptance results

换成运行时语义：

```text
Method = Work Contract
Skill  = Local expertise or capability guidance
Tool   = Executable action
Policy = Permission and approval boundary
Work   = Business intent enactment and authoritative runtime facts
```

## 模型自主性边界

**Method 规定“什么必须成立”，模型决定“怎样达到”。**

Method 应稳定表达一类工作的目标、适用条件、角色责任、约束、audit
points、gates、预期产物、验收条件和证据要求。它不应把某一代模型需要的
认知脚手架固化成长期流程，例如：

- 强制每个普通任务先生成 todo；
- 固定的逐步推理、反思或 self-critique 模板；
- 每隔若干工具调用注入一次进度提醒；
- 仅靠 prompt 约束的通用 verifier 流程；
- 静态模型路由或工具选择启发式。

在 Method 的约束和 Product/Harness 授权边界内，模型可以自主选择任务分解、
工具顺序、局部推理策略、是否使用子 agent，以及是否维护临时计划。模型能力
增强时，这些内部策略可以减少、替换或消失，而不要求修改 Method contract。

需要区分两种计划：

```text
帮助模型思考的临时 plan
  -> model- or Product-owned strategy, admitted Extension, or Skill

供人、团队和系统共同遵守的 plan
  -> Product binding -> Work acceptance -> Work-owned fact
```

当计划涉及跨 agent 协作、人工审批、预算、恢复、审计或验收时，它不再只是
模型的认知辅助。Product 必须把它绑定成本次运行专用的 Work 契约，由 Work
接受、排序和记录；执行中的改变应成为显式 revision 或 deviation，而不是模型
静默改写历史。

同样，Method 可以规定“必须提供哪些验证证据”，但不应默认规定模型必须使用
某个通用 verifier prompt。Product 解释编译、测试、扫描、领域校验和独立执行
环境产生的证据，Work 记录这些证据及其对 outcome 的影响。

这个边界使更强的模型获得更大的局部自主性，同时保持 Method 的组织约束、
Work 的权威事实以及 Loushang substrate 的权限、证据、持久化和协调边界稳定。

## 当前边界

`loushang.method` 负责：

- 方法资源
- 技能支持的方法适应
- 方法注册表和明确选择
- 方法编译
- 方法投影
- `MethodPlan` / `MethodStep` 数据语义

`loushang.method` 不负责：

- Coding CLI 选项解析
- Coding 会话执行
- Agent 循环内部
- 工具执行策略
- 工作日志持久化
- 原生 TUI 渲染或回放

Current Coding 特有的方法用法通过 `loushang.coding.domain` 进行桥接。这是一个兼容外观层超过共享的 Method 运行时，而不是单独的长期 DomainApp 执行层。在 V3.1 目标中，Coding Product 工作准备器消耗 Method 计划，其 Product 工作执行器将每个被接纳的步骤绑定到 Harness。方法执行后，`loushang.harnesswork` 拥有由此产生的运行，计划，步骤，结果，事件 -log，回放，交付物引用和偏差事实。

## 与 Agent、Harness 及产品的关系

`loushang.method` 对产品执行是可选的。

`loushang.coding` 等 Product 实现 Python 软件包以及未来的 `loushang.research`，`loushang.ppt`和 `loushang.cowork`，可以直接为轻量级轮次的调用 `loushang.harness`。他们还可以通过 `loushang.harnesswork` 直接写入或投影。

当产品需要结构化工作时使用 `method`：规划，阶段执行，评审关卡，方法特定约束或验收条件。不要用默认每产品轮次到方法的路由。

`cowork` 作为未来的产品行，与 `coding`，`research`和 `ppt` 平行处理；这不是共享工作或合作抽象的名称。

## 交付物边界

Method 定义了预期的交付物：结构化的工作流程或方法步骤应该产生什么。

`loushang.harnesswork` 记录实际交付物引用：哪些生产，在哪里生产，哪些运行或步骤生产，与预期的交付物有何关系。

Coding，Research，PPT 等产品型，Cowork 拥有具体交付物型，内容型，加载型，渲染型，校验型和物化。

因此，共享作品层应该更喜欢轻量级 `ArtifactRef` 而不是共享抽象 `Artifact` 基类。

## 能力边界

Method 资源可以描述一个不透明 Product 能力需求，但他们不选择一个 Harness 工具包，注册可执行文件工具或者授予运行时决定权。Product 工作准备器在领域中解释要求，并携带到运行特定 Work 契约中；的 Product 执行器，然后通过 Product 的允许的能力目录解决，然后引用 Harness。

`MethodApplicability.capabilities` 仍然是可适用性和匹配的事实。它决不能静默地变成一个运行时授权或 ToolPack 激活字段。仅应用消耗它的 Product/Work 投影来添加一个稳定的执行要求模式。

## 字段映射

工作契约定义映射当前方法数据对象如下：

| 契约轴 | Current 陈述 |
| --- | --- |
| 工作流程 | `MethodPlan.mode`、 `MethodPlan.steps`、 `MethodStep.constraint`、 `MethodStep.audit` |
| 什麽 | `MethodDescriptor.name`、 `description`、 `content`、 `element_type`、 `domain`、 `applicability` |
| 角色 | `MethodDescriptor.meta_role`、 `MethodStep.role_variant`、 `MethodProjection.meta_role` |
| 任务 | `MethodDescriptor.element_type="task"`、 `MethodApplicability.task_types`、 `MethodContext.task`、 `MethodPlan.task` |
| 阶段 | `MethodDescriptor.phase`、 `MethodPlan.phase`、 `MethodApplicability.lifecycle` |
| 约束 | `MethodStep.constraint`，预计策略元数据 |
| 关卡 | `MethodProjection.approval_gates`，目前大多为保留 |
| 技能 | `MethodProjection.allowed_skills`，目前为未来步骤本地技能绑定预留 |
| 工具 | `MethodProjection.suggested_tools`，现保留 |
| 交付物 | `MethodProjection.expected_artifacts`，现保留 |

## 工作方法、技能、工具、策略与工作事实

Method 应该组织一个工作班。它定义了角色，阶段，工作流程，约束，交付物和验收的期望。

Skill 应提供本地专门知识或能力指导。技能可以改编为兼容性的 `skill_backed` 方法，但如果两者都存在，方法资源应该拥有工作流程语义。

工具应执行具体动作。工具不是方法；方法可以暗示或限制工具的使用，但工具执行仍然受工具运行时和策略的支配。

策略应定义权限，审批和安全性边界。Method 元数据可以携带策略提示，但强制执行属于执行轮次的 domain/runtime 层。

Work 应拥有被接受的业务意图的真正执行权。汇编和定制的 `MethodPlan` 仍然是可重复使用的进程定义；产品绑定轮次它成为运行特定的法规清单，Work 拥有由此产生的计划和步骤事件，终态结果，事件，日志以及检查接口。

因此，Method 和 Work 是相关但可选的：

- Method 解答应如何进行一个类的工作。
- Work 解答了这个被接受的实例中发生的事情以及它是如何结束的。
- Work 可以存在而无需 Method；`MethodPlan` 在被接受和执行之前不会成为 Work。

Work 准入和动作审批是独立的决策。准入决定系统是否接受业务承诺。审批机制属于 Harness 和产品策略/UI；Work 只对应记录的事实及其业务副作用。

## SPEM 2.0 关系

Method 词汇参考了 [OMG SPEM 2.0](https://www.omg.org/spec/SPEM/2.0/PDF)，特别是其将 Method 内容从进程中分离出来以及其进程启用假想。LouShang 目前只声称 SPEM-aligned 术语和部分子集，而不是 SPEM 合规。

`loushang.method` 拥有定义，选择，编译和裁剪。`loushang.harnesswork` 是运行时执行层；它不是 SPEM `WorkDefinition`，不能复制 SPEM 元模型。参见 [HarnessWork](../harnesswork/README.md)。

## 元阶段与元角色

Current 运行时支持故意轻：

- `phase` 是一个从描述符到 plan/projection 的字符串提示。
- `meta_role` 是一个从描述符到步骤投影的字符串提示。
- `role_variant` 为步骤级可用。
- `MethodApplicability.lifecycle` 提供了额外的生命周期轴。

这些田地不是封闭的矿场。

## 演进规则

- 尽可能保持方法资源领域中性。
- 在 `loushang.coding` 中保留 Coding 特有的策略和会话行为。
- 在自动方法路由前优先使用明文方法选择。
- 存储与项目方法元数据执行前。
- 将 `MethodApplicability` 的结构视为稳定，但不要过早固定最终的本体定义。
- 绑定技能步骤未来局部而不是全局注入所有方法相关的技能。
- 界定持久化结果、制约因素、交付物、关卡和证据；保持模型特遣队规划，反射以及可替换的核查器舞蹈。
