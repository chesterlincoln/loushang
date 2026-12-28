# 04 领域模型与生命周期

识别领域对象时，首先要问它何时产生、谁能改变它、它结束时哪些信息仍需保留。一次用户请求可能经历多个模型回合，一项交付也可能跨多次执行。不能用消息条数计算工作进度。

## 对象关系

```mermaid
flowchart TD
    P["Product"] -->|定义领域策略| S["产品会话"]
    S -->|组织执行| A["Agent 运行"]
    S -->|保留交互| T["Transcript"]
    A -->|按需委派| C["子 Agent 运行"]
    G["Goal"] -->|按需推进多项| W["Work"]
    W -->|经产品绑定执行| A
    W -->|引用| E["交付物与证据"]
    W -.->|按需引用已提交记录| T
```

实线表示对象间的业务关系，虚线表示受访问与留存规则限制的记录引用。Work 用记录标识定位片段，不能根据对话文本推断工作状态。产品还可以为 Work 选择其他执行器。独立的会话交互不要求预先创建 Work，单项 Work 也可以独立于 Goal 存在。

## 生命周期

| 对象 | 何时建立 | 何时结束或发生变化 |
| --- | --- | --- |
| Workspace | 调用方选择或登记工作范围 | 路径、挂载或授权变化后，重新检查可执行范围 |
| 产品会话 | 宿主按明确的产品标识建立绑定 | 关闭运行时后仍可保留历史，恢复时重新判断是否允许执行 |
| Agent 运行 | Harness 准备输入、工具和控制条件后发起 | 产生结果、失败或取消，所属会话可继续接收输入 |
| Work | 执行请求通过受理检查 | 以工作记录中的终态为准，保留对应结果和证据 |
| Goal | 获得目标及相应的要求版本 | 按批次推进，要求变化时重新检查证据是否适用 |

## 同一会话中的两次验证

第一次验证发现三个用例失败。用户随后要求补测另一个组件。系统可以沿用会话和对话历史，但应保留两次验证各自的工作标识及适用范围。第一次验证的记录仍只覆盖原来的要求。

交付物也有类似边界。路径只能帮助找到文件，判断一份报告是否对应某次执行还需要版本或其他可核对的来源信息。

**设计依据**　[稳定引用](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/key-designs/transcript-references.md) · [会话记录](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/conversation-persistence-refactor.md) · [Session 能力](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-capability-boundary.md) · [Work](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/README.md) · [Goal](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harnesswork/goal/README.md) · [产品会话](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/glossary/loushang-product.md) · [记录共享](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md) · [子会话](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/multiagent/README.md)

---

[← 术语与概念定义](03_glossary.md)　·　[目录](00_index.md)　·　[架构设计原则 →](05_architecture_principles.md)
