# 23 Skill 与资源发现

Skill 为特定工作提供可复用的说明和经验。用户选择一个技能后，系统要能说明它来自哪里、为什么选中了这一份、加载正文时来源是否仍然有效。技能建议使用某个工具，调用时仍需检查权限，策略要求审批时再向用户申请。

## 发现范围

| 位置 | Python 基准中的默认目录 |
| --- | --- |
| 项目 | `.agents/skills`、`.loushang/skills` |
| 用户 | `~/.agents/skills`、`$LOUSHANG_HOME/skills` |

从工作目录向上查找时，在最近的 Git 根目录或宿主明确指定的边界停止，以先到的为准。非 Git 目录未设置边界时只使用当前工作目录。发现上级目录中的技能不会导入上级配置。项目下的 `skills/` 已退出默认范围，提示迁移时不自动移动文件。

## 搜索怎样停止

原生技能搜索采用广度优先遍历，根目录深度为 0，默认最大深度为 6。遇到 `SKILL.md` 后停止向该目录内部继续搜索。深度界限之外的内容不参与发现。扫描的条目数、读取的字节数和处理忽略规则的开销也各有限制。

## 同名技能与刷新失败

假设优先级较高的可选目录只读到一部分。系统不能确定其中是否存在同名技能，直接选中较低优先级的副本就可能改变行为。未完整读取的目录不提供候选项，并保守地限制同级和更低优先级的选择。更高优先级的完整来源仍可使用。

刷新必须完整成功后才能替换已发布结果。取消、授权不通过或来源标识变化时，拒绝受影响的加载。如果用户明确选定的技能不可用，在请求模型前返回具体原因。正文读取时仍要核对绑定的来源和内容证据。

**设计依据**　[Skill 发现](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-021-bounded-skill-discovery.md) · [资源目录](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/platform-resource-layout-boundary.md) · [来源](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/resource-provenance-boundary.md) · [元数据](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/resource-frontmatter-boundary.md) · [资源刷新](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/session-resource-refresh-boundary.md)

---

[← Plugin 与 Extension](22_plugin_extension.md)　·　[目录](00_index.md)　·　[数据归属与存储布局 →](24_storage.md)
