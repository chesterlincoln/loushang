# Method · 编排和检查候选计划

[内部设计](01-definition.md) · [输入、错误和验收条件](../../proposals/method-definition.md) · [现状](../../baseline/method/definition.md) · [评审](../../reviews/method/definition.md)

使用 `loushang::method` 描述一项有明确产物、由独立角色检查的工作。适合在提交工作前查看阶段顺序、分工和验收要求。模块只依赖 Rust 标准库，不需要启动模型、注册工具或打开工作区。这里的支持项只说明产品可以提供什么，调用不会执行检查或授予权限。

## 从示例开始

在仓库根目录运行以下两个程序。只需本地构建环境，不需要模型凭证。

```sh
cargo run -p loushang --example method_definition
cargo run -p loushang --example method_revision
```

1. [只读分析与独立复核](../../../examples/method_definition.rs)先用两个只读角色整理和复核 `notes`。第一次准备缺少 `traceable` 对应的 `source-list` 证据支持。示例定位到声明阶段 1 的门槛 0，模拟重新查询到这种支持，再打印候选及其约束。真实产品须从受信装配获取支持声明。
2. [跨文件功能与测试](../../../examples/method_revision.rs)先独立声明补丁和测试，再要求检查两者。模板 v2 把测试设为实现的前置，顺序改为 `tests → implement → verify`。原 v1 仍可按 `implement → tests → verify` 审阅。

## 写自己的方法

- 明确适用任务，给 Method 填写 id、正整数 revision 和 purpose。给每个 Role 指定 id、职责说明和 Duty。Produce 产出，Review 检查。
- 每个 Stage 引用一个角色。after 填直接前置阶段 id，capabilities 填必需能力，constraints 填强制约束。生产阶段用 outputs 给出至少一个预期产物名。检查阶段用 gates 逐项指定上游产物和 Check 中的条件与证据类型。全部门槛都须满足。产物名在本方法内唯一，且每个产物都要被验收。
- 产品从自己的能力目录提供每个使用中角色的 Support。检查条件与证据成对支持，不能跨角色拼接。产品还须确认这些支持能同时提供。
- 用 `let plan = method.compile(&support)?;` 获得候选。通过 `plan.stages()` 查看顺序，多个阶段就绪时取原声明中靠前者。检查者要直接或间接依赖生产阶段，单靠声明顺序不能保证先后。用 `plan.definition()` 查看原始定义。修改模板可克隆该定义、提高修订，再调用 `plan.revise(&candidate, &support)`。

每个列表最多 128 项。标识区分大小写，长 1–64 个 ASCII 字节，首字符须为字母或数字，后续还可使用点、短横线和下划线。说明为无控制字符的非空白单行文本，最多 2048 UTF-8 字节。装载方须另限源数据规模。

## 编译失败时

Error 的 field 指向输入类别。index 是角色、阶段或支持声明在**原声明顺序**中的下标，整体错误为 0。item 在内层元素出错时给出该元素下标。两者均从 0 计数。每次只报告一处，修复后再编译。错误不含用户输入，定义和候选可能含敏感文本。

| problem | 处理 |
| --- | --- |
| Invalid、Limit、Duplicate | 检查值、列表大小及同范围重名 |
| Unknown、Cycle、Unordered | 核对引用及 after 路径。Cycle 的位置也可能指向被环阻塞的下游阶段 |
| WrongDuty、Unchecked | 核对分工与阶段内容，补齐所有产物的检查 |
| Unsupported | 核查该角色的支持项，尤其是条件与证据的完整配对。不得以删除强制要求代替核实 |
| Revision | 初版修订必须为正。修改时核对 id 不变且修订严格增加。改选其他方法用 compile |

候选没有受理、持久化或恢复能力。提交工作前产品须重新核对来源内容、要求版本、角色是否真正独立、授权和可用能力。同一 id 和修订不足以证明来源相同。模板更新不改变既有工作。具体工作证据、失败重规划和交付决定由后续业务层处理。
