# 插件设计与使用

1. [本地声明发现与预检](../harness/04-plugins.md) 说明如何限制文件选择并核对来源。示例中的来源信息仅供获授权的本地操作者检查，不要转写到日志。
2. [发布整组工具及换代](02-assembly.md) · [实现评审](../../reviews/plugins/assembly.md) · [装配](../../../examples/plugin_assembly.rs) · [重载与卸载](../../../examples/plugin_reload.rs)
3. [嵌入式 Coding 只读别名](03-host.md) · [评审](../../reviews/plugins/host.md) · [示例](../../../examples/plugin_host.rs) · [测试](../../../tests/plugin_host.rs)

4. [受信同步实例](04-instances.md) · [评审](../../reviews/plugins/instances.md) · [示例](../../../examples/plugin_instances.rs) · [测试](../../../tests/plugin_instances.rs)

P04 尚需在宿主和产品接入真实授权、消费和撤销，另验异步资源回收、失败清理与跨端接管。

- [按用途核准提示和 Skill 正文](05-resources.md) · [评审](../../reviews/plugins/resources.md) · [示例](../../../examples/plugin_resources.rs) · [测试](../../../tests/plugin_resources.rs)

- [从指定根发现原生 Skill](06-skills.md) · [评审](../../reviews/plugins/skills.md) · [示例](../../../examples/plugin_skills.rs) · [测试](../../../tests/plugin_skills.rs)

- [逐根核准 Skill 来源](07-skill-roots.md) · [评审](../../reviews/plugins/skill-roots.md) · [示例](../../../examples/plugin_skill_roots.rs) · [测试](../../../tests/plugin_skill_roots.rs)

- [离线核对插件包与独立保管的预期](08-verify.md) · [收件示例](../../../examples/plugin_verify.rs) · [契约测试](../../../tests/plugin_verify.rs)

- [离线生成插件包](09-pack.md) · [制包示例](../../../examples/plugin_pack.rs) · [契约测试](../../../tests/plugin_pack.rs)

- [在工作区保管和恢复安装](10-local.md) · [安装与重查](../../../examples/plugin_local.rs) · [契约测试](../../../tests/plugin_local.rs)

- [预检完整能力组合](11-composition.md) · [书目与索引](../../../examples/plugin_composition.rs) · [契约测试](../../../tests/plugin_composition.rs)
