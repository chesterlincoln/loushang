# Hosting 组件模型

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/component-model.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/component-model.md)（机器辅助翻译）

## 组件映射

| ID | 组件 | 负责的事项 | 不负责的事项 |
| --- | --- | --- | --- |
| `HOST-CMP-CONTRACT` | Hosting 契约 Model | 不可变 launch/session 请求，lease/observation 形状，稳定的失败分类学，需要并提供端口契约 | OS 调用、策略决策、协议载荷、持久化 |
| `HOST-CMP-PROCESS` | 进程生命周期宿主 | 容量预留，创建子进程附着，限值流，退出汇合，terminate/kill/close，进程树木开垦 | 可执行文件准入，Sandbox 意义，restart/adoption，领域停用 |
| `HOST-CMP-ENDPOINT` | 继承的对端端点宿主 | parent/child 端点 - pair 创建，准确的句柄继承材料，原始字节传输，对等闭合，端点清理 | 收听端点，接受循环，分帧，握手，RPC，Worker 语义 |
| `HOST-CMP-SESSION` | 子 Session 宿主 | 准备 + 端点 + 进程事务，原子发布，逆回滚，联合关闭 | Worker 监督，领域发布，持久化 Session 状态 |
| `HOST-CMP-PLATFORM` | 平台适配器套装 | POSIX/Windows 进程和端点原始，句柄允许列表，进程树信号，明确支持检测 | 调用方策略，无声回退，公共插件扩展 |

## 装配视图

```mermaid
flowchart TD
    ROOT["Hosting composition root"]
    CONTRACT["HOST-CMP-CONTRACT"]
    SESSION["HOST-CMP-SESSION"]
    PROCESS["HOST-CMP-PROCESS"]
    ENDPOINT["HOST-CMP-ENDPOINT"]
    PLATFORM["HOST-CMP-PLATFORM"]
    PREP["consumer Launch Preparation Port"]
    DIAG["consumer Observation Sink"]

    ROOT -->|constructs| PLATFORM
    ROOT -->|constructs with backend| PROCESS
    ROOT -->|constructs with backend| ENDPOINT
    ROOT -->|constructs with resource owners| SESSION
    CONTRACT -->|defines contracts for| PROCESS
    CONTRACT -->|defines contracts for| ENDPOINT
    CONTRACT -->|defines contracts for| SESSION
    SESSION -->|uses| PREP
    PROCESS -.->|emits optional observations| DIAG
    ENDPOINT -.->|emits optional observations| DIAG
    SESSION -.->|emits optional observations| DIAG
```

这是 construction/composition。这并不意味着资源负责方的契约模型调用或者观测结果 Sink 拥有它们。

## 预期依赖视图

```text
session -> contract
session -> process
session -> endpoint
process -> contract
process -> platform contract
endpoint -> contract
endpoint -> platform contract
platform adapters -> contract/private platform contracts

process -/-> session
endpoint -/-> session
platform -/-> process/session owners
hosting -/-> harness or any Product/domain scope
```

装配根可以将导入全部 Hosting 组件。叶平台适配器模块不使用导入的装配根或公用软件包外观接口。POSIX 和 Windows 适配器是相互的独立。

## 构成部分接口

H0 修正 [H0 · Hosting 核心接口与约束](contract-model-h0.md) 中的公共契约 Model 名称和字段。H1-H4 在私有具体类型后执行4个 resource/platform 角色，并限制公共装配入口。

### 契约模型

规定：

- 实现进程发出值和子项会话请求值；
- 进程租约，宿主字节端点和子项会话租约协议；
- 中性生命周期观测结果和稳定的失败类别；
- 发出准备和观测结果 Sink 需要端口协议。

它不携带 Plugin ID，能力图天体，工具请求，策略决定，审批记录，Sandbox 状态，Worker 帧或领域代次。

### 进程生命周期宿主

提供有界进程 Hosting 端口。它消耗一个精确的发出请求，一个准备租约和一个内部平台进程后端。它只在容量，准备，OS 创建，附着之后才发布租约，并立即完成创建子进程后检查。

它拥有进程，直到退出收尾和清理完成。使用方可观测到退出；它不能拆卸或转移生进程职责归属。

天然退出，显式接近，取消在一个状态机上汇合。调用方提供语义的停止期在 Hosting 之外过后，机制序列终止拥有的进程树，定界宽度，终止剩余拥有的树，收获，关闭句柄，并发布一个共享的原始退出结果。失败是总和的，而后期可达到的再生还工艺仍在继续。

### 继承的对端端点宿主

提供私用端点 - pair 操作至子会话宿主。它返回一个拥有的宿主侧加上单用途的子项继承材料。创建子进程转移结算后，子项材料消耗或关闭；它不能用于第二个进程。

宿主字节的端点暴露了被绑定的 read/write/close 原始人。它没有消息种类，关联标识，心跳或序列化选择。

### 子 Session 宿主

提供子会话 Hosting 端口。它是唯一允许加入端点创建的进程启动为返回的集合租约的负责方。

租约总量按有文件记载的顺序关闭协议独立资源，并报告独立进程，端点和准备失败。它不转换为领域停用成功。

### 平台适配器套装

提供私有进程和端点后端端口。每个适配器具体宣布精确的能力组；装配根拒绝缺失需要能力。该集没有动态第三方注册或 Plugin 加载接口。

## 关键交互：子会话成功建立

```text
trusted Harness adapter
  -> Child Session Host: start(exact request, preparation port)
  -> Child Session Host: reserve aggregate capacity
  -> Process Lifetime Host: reserve process capacity
  -> preparation port: prepare
  -> Inherited Peer Endpoint Host: create host/child pair
  -> preparation lease: verify_current at final safe point
  -> Process Lifetime Host: spawn with child-handle allowlist
  -> Platform Adapter: create process and attach owner
  -> Inherited Peer Endpoint Host: consume/close parent's child-side copy
  -> Child Session Host: publish process lease + host endpoint + observations
  -> Harness Worker Supervisor: perform protocol handshake
```

最后一个行在 Hosting 之外。Hosting 成功返回既不能证明是 Worker 握手，也不能证明是领域发布。

## 关键交互：失败或取消

```text
failure/cancellation at any step
  -> stop publication
  -> reclaim attached or still-settling process tree, if any
  -> close host and child endpoint resources, if any
  -> close preparation lease
  -> release process reservation
  -> settle cleanup observations
  -> propagate the primary failure/cancellation with cleanup context
```

准确的反向订单可能由资源收购订单专门化，但不会在更早的清理错误之后跳过清理。取消被延迟到拥有的清理结算。

## 错误边界

Hosting 至少区分了：

- 无效实现的请求；
- 宿主关闭或容量耗尽；
- 准备 rejected/stale/failed；
- 端点不可用或传输失败；
- 平台不支持；
- 创建子进程失败或子项在发布前退出；
- read/write 绑定超过或对等关闭；
- termination/process - 树木开垦失败；
- 聚合清理失败。

Harness 将这些中性分类映射到 Sandbox，Worker，Plugin，Product 以及用户-facing 诊断信息。Hosting 不崩溃，也不给这些更高层次的含义命名。

## 公共接口限制

公众软件包接口暴露契约模型值，provided/required 端口以及受约束的进程仅限和子项会话装配入口。具体宿主，后端，原始派生器，端点工厂，继承的句柄值，保留对象，清理协调员仍为私有。

Python 导入能见度不是敌对码安全边界。结构关卡防止意外交叉作用域依赖和作者 SDK 暴露；未信任的 Worker 代码受到外部的 Harness/Sandbox 边界的限制。
