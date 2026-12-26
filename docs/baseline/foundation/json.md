# Foundation/F01 · 严格 JSON 值的来源与差距

核对 [lane/gui@0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f](https://github.com/zhnt/loushang/tree/0ab5bc1c26d96ef4d420b35e1fc5448f96c4e40f/docs/internals/architecture) 和 Rust `8cbda4bbac483e5a7b7a0100012e04e4340b0ee7`。编号属于[系统核查 S01](../system/upstream-scopes.md)，与历史 package-audit 中的同号工作区问题分开。

## 已知依据

- 上游 `docs/internals/architecture/subsystem.md` 第 77–89 行指定 Foundation 负责通用严格 JSON 值、校验、复制和编码。诊断容错不能扩展到任意协议。另有日志、运行身份和诊断职责，F01 不覆盖。
- 同目录 `channel/README.md` 的 Current Package Surface 规定严格载荷和单帧 JSONL 编解码，`appserver/README.md` 与 `appserver/app-protocol-v1.schema.json` 分别定义应用编解码器和请求约束。消息种类、版本、关联和授权仍由各消费端决定。
- 架构文档未给出值域、编码失败和复制的完整契约。仅为澄清这些问题，定向核对同一提交的 `src/loushang/foundation/json.py` 公共类型、入口与相应标量检查。公开 JSONPrimitive、JSONValue、JsonValueError、require_json_value、validate_json_value、require_json_mapping 和 dump_json_value。允许空、布尔、可编码整数、有限浮点、UTF-8 字符串、列表、字符串键对象，能校验、复制和要求对象根。公开清单未给出通用字节解码或统一精度和容量上限。未读取 Python 测试或示例，未运行 Python 产品，不推断候选实现的通用性。

## 为什么另设独立入口

本地能力清单、会话记录或工作回执若先被收进普通映射，解码后同名的键可能丢失。若把可代表不同修订的整数先转成浮点，也无法从结果还原原文。外部调用者需要在选择插件、记录审批或核对产物之前拒绝歧义，且错误不能泄露载荷。Rust 的 `src/harness/plugins.rs`、`src/harness/storage.rs` 和 `src/surface.rs` 各有自己的类型与解码路径，尚无通用受检值。此处说明风险，不断言这些入口均已实测接受冲突输入。

[AI19](../../design/ai/19-response-json.md) 的 `src/ai/response_json.rs` 已能在合并前按解码后键查重，根计入深度与值数，工具批次共享余额，外层和报告按来源分类错误，标量语义取决于构建。F01 先让独立 Rust 调用者使用[有界值契约](../../proposals/foundation-json.md)，不改变 AI、插件、会话或服务的现有行为。数字、预算、错误优先级与批次差异均须在替换前专项复验。协议、配置、磁盘格式及历史数据未做跨语言兼容承诺。

P01 复核批次和普通、流式嵌套 JSON，P03 核查持久输入来源，P04 核查清单和作用域，P07 核查消息关联与拒绝无副作用，P09 复核独立使用和升级。以上均需各真实消费者分别取证。F01 的设计和实现结论单列于[评审记录](../../reviews/foundation/json.md)。
