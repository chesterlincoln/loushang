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

## 实现自评

Codex 通过 44 条路线的协议字段断言及三个协议各自的回环测试。普通用户可以用固定模型 ID 运行离线预览和显式联网的合成问候。传输地址与敏感头只保存在绑定内，禁止代理、重定向、底层重试；协议格式转换与事件装配分开。末尾用量、中文拆包、消息结束、断流、错误、取消后对端检测到断开均有回环证据。调用层沿用首次准备成功后记录的契约。真实模型只验证合成文本，Kimi 的生成因账户配额未完成。不得将本轮当作线上产品验收。当前限制是未覆盖所有厂商私有参数与每条绑定的在线可用性。

## AI03-Ia 送审清单（SHA-256）

```text
be73b358129ea45a9e9d1b277a2791f5c554cb280d101e15f6ed7088b46b2984  docs/proposals/ai-transport.md
fb39b285a19e2ef2fef4ea6e15d9ae3fafdc6b8b0428e101afdc04830722ff83  Cargo.toml
c5206221dc7436ba3b77064e87f53bd7dd0fd54b22a82cb184c401aa5e8f37c9  src/ai/http.rs
d8001c84be8f1f099b640fc205608d30893e3eba40d571e08506a47a5a93676d  src/ai/http/sse.rs
313201a365c37ccd83be985d6ad8ab866c9b0fe0c665366264272aee06c30ad3  /tmp/ls-ai03-default
1704bfdfeb3815e7c747c5450bbf6d8023f9d582f4eefec6419497dfdfb3382e  examples/live.rs
d69c85bf7d8fa653bcd6f69a694d6e15084183f27d9c12ddbced065705d0e6ce  examples/preview.rs
a497de9e1faf078740e5394184a9278a04735e715db211a2cadf5483d22be332  /tmp/ls-ai03-I.txt
```

## AI03-Ib 送审清单（SHA-256）

```text
0c52bfa560da628b7bd81c73457ad39c1286f2b9658c45e5cebff6d41f2284fa  src/ai/http/prepare.rs
4bf7621068756eee4dc431963dc5738016838ff7d2dbbb7bb518772df595cf70  tests/routes.rs
a497de9e1faf078740e5394184a9278a04735e715db211a2cadf5483d22be332  /tmp/ls-ai03-I.txt
```

## AI03-Ic 送审清单（SHA-256）

```text
664a406e04eafe8483c083997c67f08ce54d31d17e8645359bce1893f20d3c5b  src/ai/http/decode.rs
f73b9d22a222b2d72735175c227640f13edb66b6676959b6c78b035f87d644fb  src/ai/http/tests.rs
a497de9e1faf078740e5394184a9278a04735e715db211a2cadf5483d22be332  /tmp/ls-ai03-I.txt
```

## 修订与复核

- Ia 中 Kimi 超时。DeepSeek 指出二次包装的适配器可能替换正文，以及敏感头、在线示例风险。Codex 确认目录已有传输头白名单，仍在发送处再检查。运行时持有同一份不可变 Arc，HTTP 仅接受本次 Output 对应的原始引用，拒绝替换正文，新增篡改反例。live 为用户指定的合成实测入口，保留显式启用且默认零网络的行为，CI 不传参数。
- Ib 两方认为 Anthropic 仅接受内容块缓存标记。核对[官方自动缓存说明](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)可知官方服务支持顶层字段。为兼容其他端点选用显式末块标记，补 5 分钟、1 小时、拒绝分支。store 参数按协议显式隔离。补角色、推理、工具选择和缓存键断言。
- Ic 的 Kimi 返回 HTTP 500。DeepSeek 认可基本协议，提出工具参数末块冲突和计量问题。Codex 采纳重复参数终态比对和 Anthropic 非空初始输入的封闭处理。计量异常不阻断回复，缺失费用保持未知。新增矛盾参数拒绝测试。AI 集成命令 sh scripts/check-ai.sh 通过 55 项测试、五个示例入口和 Clippy。

## AI03-I2a 送审清单（SHA-256）

```text
d81aca34a9b3bbcc85819e6ac5eb0119a8d2a386fe7c6ba672a66db44349fa70  src/ai/http.rs
d8001c84be8f1f099b640fc205608d30893e3eba40d571e08506a47a5a93676d  src/ai/http/sse.rs
db0dd2948a56ee184cb9e337ad2d399725aacada0781dfb1562961c5b67e980b  /tmp/ls-ai03-freeze.txt
1704bfdfeb3815e7c747c5450bbf6d8023f9d582f4eefec6419497dfdfb3382e  examples/live.rs
d69c85bf7d8fa653bcd6f69a694d6e15084183f27d9c12ddbced065705d0e6ce  examples/preview.rs
ce561b54760d18263f8774a2a8b05ae46b296374c7ed033693d1e551eb5c5775  /tmp/ls-ai03-result.txt
```

## AI03-I2b 送审清单（SHA-256）

```text
5f5d936485d548778d7189a9d0297dc7bfbd1bcff405853cfb45a36337456fe3  /tmp/ls-ai03-option.txt
ce561b54760d18263f8774a2a8b05ae46b296374c7ed033693d1e551eb5c5775  /tmp/ls-ai03-result.txt
```

## AI03-I2c 送审清单（SHA-256）

```text
cbd2632ad5e5c3d49ce090122d74f3eef19a94d7b80a8571c8a4c3cdf22818a1  src/ai/http/decode.rs
70589fd829d36c1e5cd8cb98afe9f10a7be52c32f07db56d040d76131606c535  /tmp/ls-ai03-pair.txt
ce561b54760d18263f8774a2a8b05ae46b296374c7ed033693d1e551eb5c5775  /tmp/ls-ai03-result.txt
```

## AI03-I2d 送审清单（SHA-256）

```text
af48d24b6f47be0e2d28a36a5082975d235bdaf5e9767920ebeb2421e9db150b  src/ai/http/tests.rs
be73b358129ea45a9e9d1b277a2791f5c554cb280d101e15f6ed7088b46b2984  docs/proposals/ai-transport.md
ce561b54760d18263f8774a2a8b05ae46b296374c7ed033693d1e551eb5c5775  /tmp/ls-ai03-result.txt
```

I2b 的 DeepSeek 要求补按名执行输出以及 Chat/Responses 的 store 断言。此前发送的集成摘要筛选了路线名，漏掉了两个选项用例的名称。Codex 核实真实结果，新增两个协议的 false 断言并单跑 routes，附完整输出复验。

## AI03-I3b 送审清单（SHA-256）

```text
cf7eb828cfddea844156f38b851ae65f5af4ce694306524b66341e10a6e95be8  /tmp/ls-ai03-b3.txt
170f6dbe8b1f44d84572a2f5467b89cfa99e17c75f34d3b2e439790411107331  /tmp/ls-ai03-rerun.txt
```

I2a 双方确认冻结校验和分帧边界成立。I2b 的 Kimi 同样要求完整执行名称，I3b 两方均确认通过全部 6 项，缓存和 store 条件成立。I2c 的 DeepSeek 发现摘录截取函数边界不完整，补完整回环源文件和上游消费端 Assembly 证据及按名结果。Codex 核对编译通过，无嵌套测试。

## AI03-I3c 送审清单（SHA-256）

```text
af48d24b6f47be0e2d28a36a5082975d235bdaf5e9767920ebeb2421e9db150b  src/ai/http/tests.rs
b7530782f5880c45bcaa17c6997af8ba1801a75f3fa31c3aef32bafebe2adeff  /tmp/ls-ai03-assemblyproof.txt
```

## AI03-I3codec 送审清单（SHA-256）

```text
cbd2632ad5e5c3d49ce090122d74f3eef19a94d7b80a8571c8a4c3cdf22818a1  src/ai/http/decode.rs
ce561b54760d18263f8774a2a8b05ae46b296374c7ed033693d1e551eb5c5775  /tmp/ls-ai03-result.txt
```

I2c Kimi 超时，另送完整编解码文件和测试。I2d DeepSeek 基本认可，Kimi 要求补充大小限制、Responses 中断、5xx、并行工具和思考分支。Codex 采纳并补回环验证。单独运行模块，13 项内部、6 项公开测试、离线预览及定向 Clippy 均通过。

## AI03-I3d 送审清单（SHA-256）

```text
da76d5049b5cf3f8504918fa1875c3a503c5853ae06dcb2eee2508bd13a080dc  /tmp/ai03-extra.txt
93aa353e9d7dd8c20da5afa6aec501185a1aab86ef0f66e66424b249770e041e  /tmp/ls-http4.txt
```

I3c 双方均确认完整证据链。I3codec 中 DeepSeek 发现 Responses 完整输出遗漏 reasoning.content 及 Anthropic 重用已关闭索引的风险。Codex 采纳，完整与流式一致合并 summary 和 content，Anthropic 校验不重复索引与增量类型。15 项协议测试及 6 项路由测试、示例、Clippy 通过。

## AI03-I4codec 送审清单（SHA-256）

```text
2a3e86f7027f2b8d29440dc2dfc4e8ce5104be369113d7881bd68a08d9f9a576  /tmp/ls-03decode-final.txt
```

## 实现结论

I3d 和 I4codec 两方复核新增回环、推理等价和索引错配防护均无阻断。Codex 最终核实 17 项库测试（含目录 2 项）、11 项目录、21 项调用、6 项生命周期、6 项路线，合计 61 项。Agent 10 项与六个示例入口通过。两轮完成。此为本地协议与 SDK 验证，线上实测范围见[进度](../../STATUS.md)，不能推断 44 条线上兼容。延后连接池复用、随机分包压力和极端等值边界测试。公开配置缺任一必要能力时仍须显式拒绝。
