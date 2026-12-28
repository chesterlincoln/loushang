# 06 总体架构设计

Loushang 采用模块化单体架构。产品选择领域规则和能力组合，通用执行机制驱动模型与工具运行。需要持续跟踪交付时，产品再装配工作方法、工作记录和目标控制。进程如何部署见 [运行方式与部署拓扑](27_deployment.md)。

## 一次请求如何进入系统

```mermaid
flowchart TD
    U["用户或调用方"] -->|本地入口| P["Product 适配器"]
    U -->|托管客户端| AS["AppServer"]
    AS -->|调用服务接口| SV["AppService"]
    SV -->|通过已绑定的产品接口| P
    H["AppHost"] -.->|按指定产品绑定实例| P
    P -->|准备会话和运行| R["Harness"]
    R -->|发起运行| A["Agent"]
    A -->|请求推理| M["AI"]
    A -->|提出工具调用| T["受控工具执行"]
    R -.->|提供策略与执行边界| T
```

实线表示请求或运行路径，虚线表示装配与约束。AppServer 定义服务端口，AppService 实现这些端口。图中的请求方向不能直接当作代码依赖方向。

## 从解释失败到交付复验报告

假设用户先询问失败原因，再要求修复并提交复验报告。前一项请求可以在会话中完成。后一项请求需要解释报告应包含什么、什么结果算通过，以及验证失败时是否继续修复。

| 要回答的问题 | 对应职责 |
| --- | --- |
| 什么样的报告符合要求 | Product 给出领域标准，Method 描述所选方法要求的步骤和证据 |
| 谁执行修改与验证 | 产品绑定执行器，可复用 Harness 管理的会话和 Agent |
| 每一步实际发生了什么 | HarnessWork 记录每项 Work 的执行事实 |
| 当前证据是否足以结束目标 | Product 核验证据含义，Goal 校验当前要求并提交完成决定 |

## 设计边界

本地 SDK 调用不必先启动网络服务。本机可分离托管支持在服务仍运行时重新连接。前台 stdio 模式不承诺断开重连。服务重启后，启用持久化的宿主可按保存的成员关系重新打开会话，无法自动接续未完成的回合。能查看历史、能继续执行、已满足交付要求，这三件事要分别判断。

**设计依据**　[断开与重连](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/appserver/detachable-local-workspace-g16.md) · [架构总览](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/architecture-overview.md) · [AppHost 决策](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/ARD-003-apphost-top-level-placement.md) · [子系统关系](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/subsystem-diagram.md) · [目标与工作](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/goal-method-work/minimum-loop-architecture.md) · [Harness](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/README.md)

---

[← 架构设计原则](05_architecture_principles.md)　·　[目录](00_index.md)　·　[子系统职责与依赖关系 →](07_subsystems.md)
