# ARD-002：Hosting 的顶层位置及职责范围

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/decisions/ARD-002-hosting-top-level-placement.md)

## 背景

Harness 当前包含可复用的本地进程机制，以及使用这些机制的 Policy、Approval、Authorization、Sandbox、Worker、Plugin、Capability 和产品适配器语义。PLC9C1–PLC9C4 使这种区分更加清晰：进程生命周期、继承式对等端点生命周期、Worker 协议生命周期及领域发布生命周期分别拥有独立的权威职责。

将所有面向操作系统的机制保留在 Harness 中，对于当前唯一的消费方而言是可行的，但这使中立机制看起来负责 Harness 的安全及领域含义，也使未来可信的宿主仅为了一个进程或 IPC 基础构件而依赖 Harness。若将它移至 Foundation，则会把有状态的操作系统副作用放进本应提供小型纯粹基础能力的包中。

本决策必须区分三个问题：

1. 哪个架构范围负责该机制？
2. 由哪个 Python 导入包承载？
3. 如果需要成为独立分发的项目，应在何时进行？

## 设计决策

### 1. 将 `hosting` 建立为顶层架构范围

Hosting 负责有界的本地进程、继承式对等端点及组合子会话的生命周期。它是同级范围，最初由 Harness 使用：

```text
Harness -> Hosting -> local OS
Hosting -/-> Harness
```

该范围符合提升为顶层模块的条件，因为它具有独立的生命周期、状态、可移植性、信任边界机制、失败语义、所需及所提供的端口、多个稳定组件，以及独立的符合性检验接口。

### 2. 使用导入包名 `loushang.hosting`

`hosting` 能表达其职责，而不暗示进程是唯一资源或它负责 Product 运行时语义。

不使用 `loushang.plugin`、`loushang.process` 及 `loushang.runtime` 名称：

- `plugin` 会混淆操作系统托管机制与 Plugin 声明、开发者 SDK 和领域发布；
- 纳入继承式对等端点及原子子会话职责后，`process` 的范围过窄；
- `runtime` 与多个现有运行时职责方冲突，并暗示它是通用内核。

### 3. 初期保留单一分发包

H0 为现有 `loushang` 分发包增加一个顶层导入包。不将 `loushang-hosting` 作为单独的分发包发布。

独立分发必须具备第二个真实而独立的消费方、稳定的公开规范、依赖和版本管理证据，以及单独的打包 ARD。假设中的未来消费方不构成充分依据。

### 4. 安全及领域权威职责留在 Hosting 之外

Hosting 执行最终的本地操作系统操作，但不决定操作是否获准。Harness 保留 Policy、Approval、Authorization、Sandbox 语义、Worker 协议及监督、Plugin/Capability 准入及领域发布职责。Hosting 接收精确的输入材料及狭窄的准备租约；其观测结果绝不证明调用方负责的那些语义成立。

### 5. 将进程及继承式对等端点作为一个原子的可选聚合体

进程托管仍可独立使用。需要时，Child Session Host 将进程与继承式对等端点组合起来，要么两者都返回，要么两者都不返回。Worker 协议是该字节通道的消费方，而非 Hosting 组件。

### 6. 通过兼容外观进行迁移

在中立机制按依赖安全的功能切片迁移时，现有 Harness 进程契约及行为保持原状。原生 Worker 启用属于后续的独立变更；仅仅抽取机制不能移除 PLC9C 默认不启用的保护措施。

## 影响与取舍

### 收益

- 操作系统资源事实获得唯一明确的中立职责方。
- Harness 在复用更小的机制时，仍保持其权威职责明确。
- 进程、端点、协议及领域生命周期可以独立失败，而不伪造彼此的证据。
- 平台符合性与取消后的清理可以独立测试。
- 未来可信的宿主可以在不导入 Harness 的情况下复用该基础层。

### 成本与风险

- 迁移暂时需要兼容外观，以及分别记录现状（Current）和目标（Target）的两个位置。
- 过早公开接口可能固化平台细节，因此具体后端及原始句柄必须保持私有。
- 当前只有 Harness 使用这些机制；已接受的范围必须继续用生命周期和符合性证据证明边界合理性，而不是依靠推测的复用需求。
- Hosting 自身无法执行 Harness 策略。安全声明仅在 Harness 装配边界成立，并且必须具备各自的验证关卡。
