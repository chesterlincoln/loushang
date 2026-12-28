# 13 Method 工作方法

Method 描述一类任务的适用条件、角色、步骤、约束和交付要求。例如，修复缺陷时要能复现问题，修复后还要按原测试范围和环境复验。至于先阅读哪份文件、如何定位原因，可以由执行者根据现场信息决定。

## 从方法定义到执行

| 对象 | 内容 | 使用方式 |
| --- | --- | --- |
| MethodDescriptor | 名称、领域、任务类型、适用条件、阶段和角色 | 筛选与本次任务有关的方法 |
| MethodContext | 本次任务的条件和上下文 | 判断方法是否适用，编译时裁剪步骤 |
| MethodPlan | 选定的模式、步骤和约束 | 由产品固定本次采用的计划 |
| MethodProjection | 从计划提取的角色、约束等信息 | 提供给特定步骤的执行者 |

方法选择与编译可以独立进行。产品决定是否使用编译结果，以及怎样将步骤绑定到执行器。计划存在并不能证明步骤已执行。

## 示例：失败用例修复

| 步骤 | 必须保留的依据 | 可以自由选择的做法 |
| --- | --- | --- |
| 复现 | 代码版本、测试范围、失败输出 | 先查日志或先读代码 |
| 修复 | 变更内容及其与失败原因的关系 | 修改实现或在有依据时修订错误的测试 |
| 复验 | 新版本、对应的用例结果、仍未覆盖的范围 | 选择合适的测试入口 |

若复验更换了用例范围，产品必须解释新证据能否覆盖原要求。

## 声明的效力

方法中写入建议工具不代表该工具已得到授权。Python 基准中 `MethodProjection` 的部分审批关卡、允许的技能、建议工具和预期交付物字段仍为预留项。Work 也可以不使用 Method。产品在执行时仍需通过授权检查，在验收时核对实际交付物。真实执行结果由 [HarnessWork 与 Goal](14_harnesswork.md) 管理。

**设计依据**　[Method](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/method/README.md) · [方法事实接口](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/coding/method-facts-contract.md)

---

[← Coding 产品架构](12_coding.md)　·　[目录](00_index.md)　·　[HarnessWork 与 Goal →](14_harnesswork.md)
