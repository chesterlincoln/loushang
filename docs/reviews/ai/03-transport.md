# AI 03 传输评审

## 黑盒自评

Codex 从使用者角度运行 preview，不依赖账号，能看到三套协议的字段差异。产品预期是统一调用和明确认证错误。API 复用适配器，默认环境取值仅对内置白名单生效，定制源与 OAuth 显式绑定。Rust 原型不保存密钥，未实现网络。测试使用虚构凭证、主动中断记录检查 44 条路线，另证改址、认证错配及非法凭证拒绝。剩余风险包括环境来源、发送的实字节、SSE 拆分、末尾用量、取消与重定向。正式实现需在本地服务复验。

## AI03-D 送审清单（SHA-256）

```text
6f0626f45d06d8ca3ef4d9ed0da922c89be6497443f266dd6f443ac6e8d692b0  docs/proposals/ai-transport.md
adaa6f841dcaf4b7cb95ffa32b03f7031e74407ad230d295365c145bc1b7243e  src/ai/http.rs
f567c38de770ba02973c8fa7ec76d1b55aa8d465b7a76a03ddf1fb99ba44a537  tests/routes.rs
cde5b12030e0b34bce579a9bf64c3662064d93e48e3dc911b41a1b66bd42bad5  examples/preview.rs
1454f65461fc80761f67d8a6330fe9eb1c946f3166888bfa34b7ea03d3f80c03  /tmp/ls-D03.txt
```

DeepSeek 要求验证绑定真实持有凭证、选项分歧、协议头、工具与系统角色，Kimi 认为首版足以覆盖原型任务，建议预览明确标注未发送。Codex 判断原断言不足以发现选择了错误的协议，采纳补强。新增内部凭证持有断言和三种协议的 18、16、10 条路线矩阵。地址错配此前已覆盖，保留。4 项公开测试、1 项内部测试、示例和 Clippy 通过。发送、解析、复杂对话往返归正式实现。

## AI03-D2 送审清单（SHA-256）

```text
6f0626f45d06d8ca3ef4d9ed0da922c89be6497443f266dd6f443ac6e8d692b0  docs/proposals/ai-transport.md
a917d7864b5070c4c1994289ef86a03602cd0f1996a89bcc45d23075acfec84c  src/ai/http.rs
4bf7621068756eee4dc431963dc5738016838ff7d2dbbb7bb518772df595cf70  tests/routes.rs
d69c85bf7d8fa653bcd6f69a694d6e15084183f27d9c12ddbced065705d0e6ce  examples/preview.rs
a03f716533a724e88ecd06a26d29f861275c88b5fc971a4a2b2625bb9ba09bb1  /tmp/ls-D03b.txt
```

AI03-D2 两方确认设计轮无阻断。采纳角色顺序、认证默认拒绝和回环核对建议。Codex 核对三协议请求形状、44 条路线和五项测试后同意进入正式实现。此阶段对传输行为没有线上结论。
