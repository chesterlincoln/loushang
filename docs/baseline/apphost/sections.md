# U03-C · 找到调用处后核对上下文

[实施清单](../../work/03-app.md) · [行段读取](../../design/hosting/05-discovery.md) · [交互提案](../../proposals/sections.md)

北京时间 2026 年 12 月 28 日核对 zhnt/loushang 的 lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f。仅核以下 docs/internals/architecture 下的现行设计，所查文件无本地变更。未读 Python 实现、测试或示例。

- harness/workspace-tool-pack-boundary.md 5–27，harness/workspace-operation-boundary.md 7–25。列举、查找和读取是可复用的工作区操作。权限策略与本地适配器分工。沿用 Rust R35 的受管发现和选段，不在终端复制路径选择、权限与文件读取逻辑。
- gui-web-host-interface.md 78–85。连接与打开项目区分，关闭工作区不删除历史。CLI 的定位只活在这一次已批准的浏览里。上述段落没有指定终端键位、窗口长度或相同文件的续读规则。

核对 rust/main@9391757df。[现行入口](../../../src/launcher/browse.rs)只能读列表开头或首次命中起的六行，提示还有内容后无法就地续读。用户需要看条件前文和后续的返回值。列表建立时没有不可变正文，若每次把同名路径或同一编号当成相同内容，可能把不同保存版本拼成一份判断。R35 已支持原候选重读和整份摘要，CLI 可直接消费。保留本机单操作人和明确整范围批准，不改变模型工具和会话策略。
