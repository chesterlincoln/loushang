# PL10 · 换代后还能完成哪一步

[产品清单](../../PRODUCT.md)的 P04、[覆盖清单](../../reviews/coverage.md)的 P04.1 和[验收任务 C](../../acceptance/product.md)要求插件冲突可解释、撤下后不能再调、已经做的工作可核实。本节点只研究 H-06 中可复制的只读统计。阅读室查八个馆藏标签，用户开始后管理员替换查询和它依赖的词表。执行者要算完原查询，同一批里尚未启动的批准不能再用，旧实例也不应被一张闲置的票一直占用。

## 现行依据

核对指定 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals)，与 R2 起点同版。仅查公开设计和协议。以下路径相对 docs/internals。

- strategy/strategy.md、glossary/loushang-product.md 的生命周期、architecture/architecture-overview.md 与 architecture/subsystem.md 区分产品装配、通用运行治理与客户端职责。查询属于产品，运行时维护会话能力。客户端无装配权。
- architecture/harness/plugin/plugin-lifecycle-plc6-contract.md 第 51–66 行要求贡献由确切所有者发布和退役，产品请求不能绕过停用。plugin-execution-trust-plc3-contract.md 第 53–85 行区分授权主体、作用域和一次启动。Rust 这里只依赖已认证宿主，不实现上游审批日志、可执行插件或跨进程许可。
- architecture/harness/capability-dependency-and-mount-lifecycle.md 第 233–283 行的目标设计要求可重用项有完整绑定依据，提交前失败回收新项。当前 v1 没有工厂、配置和依赖闭包的完整指纹。单凭清单摘要不能保留执行权，即使前后标签相同也整组换代。未查 Python 实现、测试或示例。

## Rust 现状与反例

基准为 Rust `5ae36e8cb4d321f9775c2396ab8f788a0bedaab2`。[PL01](../../design/harness/04-plugins.md) 负责显式发现与冻结，[PL02](../../design/plugins/02-assembly.md) 管理整组声明和一次性发布许可。[PL03](../../design/plugins/04-instances.md) 的 [Runtime](../../../src/harness/plugins/instances.rs) 在同一独占调用内发布注册和同步实例，逐次解析原句柄。实例必须同步结束，不得把资源、运行权或未完成任务交给后台。

[PL08](../../proposals/plugin-generation.md) 的 Owner 独立模拟在途持有不可复制索引。若和 Registry 各自提交，前者成功后后者拒绝就可能用旧路由访问新数据。反向提交同样可能在撤下后误用旧索引。用同一摘要标识两份表又无法区分相同内容的重新启用。[CP01](../../proposals/coding-publish.md) 研究工具表预算，[CP04](../../proposals/shared-contribution.md) 研究两个产品分开装配。三者均只作待审方案对照，本节点不调用它们，也不变更 PL03 的生命周期。

PL10 的验收反例是实际目录更新失败损及旧组、旧批准在同内容重装后生效、原查询偷偷读到新页、撤销时查询副本延长实例寿命、连续换代绕过容量和撤权后仍交付。对照本地与内置来源，检查真实注册表、构造和逆序析构、原票启动及两段计数。若执行端需要继续访问旧实例或支持可失败的清理，必须回到资源所有者另审。H-03 真实核权、C-01 模型预算、异步资源、跨端接管、重启和完整任务 C 保持开放。

## PL10-D2　怎样识别读错后页

原样例的 0xB9 和 0x0A 在后四位都命中两项，未标记的原后页也是两项。首轮用例能看出换代前后的首页变化，却无法判别收尾时读了哪一代。实际把总数改成首页加常量 2，或在收尾时读取本宿主最近一次成功发布的查询位图，原八项契约在本地、内置两种来源均未报错。保留原样例验证旧票失效。新增用例限定相同的首页，旁证原资源全部释放后两项任务仍各自算出不同后页的合计。这个判据只能识别影响可观察计数的错误，无法区分相同计数的不同排列。
