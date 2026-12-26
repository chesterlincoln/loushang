# P01.2a · 工具、选项与预览

lane/gui@0ab5bc1c26d9 的 docs/internals/architecture/ai/loushang-ai-public-api-design.md 在 CallOptions、ProviderRequest、Protocol Adapter Boundary 和 Context And Capability Validation 中要求有效上下文、工具声明和配对、明确选项及静态能力检查。调用头和已解析的地址由提供方在适配前冻结。上游未规定 Rust 公开离线预览的行为。

在 AI10-I1 的独立工程用 data/lab.json 构造外部 Responses 绑定，通过公开 prepare 离线执行四项负向实验。首次观察来自 AI11 独立原型，随后在未加入任何 AI11 变更的独立 AI10-I1 工程重现。无网络、无真实凭证。预览成功不能证明服务端接受，预览和调用不一致会误导使用者。

| 节点 | 既有设计或现象 | 用户期望与复验范围 |
| --- | --- | --- |
| AI12 工具和静态选项 | 声明 stream=false 仍能预览流请求，toolUse=false 能准备含工具定义的报文，嵌套 schema 的非法类型同样未被拦住 | 内置适配器与 SDK 同样拒绝无效声明和不支持的能力。核对显式选择、工具历史与严格配对、可选修复的诊断、参数形状、schema 范围及副作用。保留已有工具可撤销的消费需求，历史中使用的工具不等于本次授权 |
| AI13 推理与生效参数 | 绑定允许 none 与 high，默认 none，调用方明确 Enabled 时 Responses 仍编码为 none | 启用不能静默变为关闭。以唯一非关闭档位为明确反例，复验三种协议、厂商特例、必需推理与不支持选项、有效默认值和自选 Adapter 的观察结果 |

还须逐项核对 CallOptions 中 header、凭证、缓存及 ProviderRequest 的实际覆盖。Rust 现有 API 允许显式适配器和绑定密钥，尚不能据此断言等价支持任意自定义请求头或厂商专用适配器。涉及认证与实际报文的部分联合 P01.2d 验证，不把扩展点本身当作产品能力。

受控实验的归档目录为 R2/AI12。previews.rs 的 SHA-256 是 41c0cf666bfd9084b3fe52f6919575d4547e3986da326080666fac4e432ecdee。ai10.log 的 SHA-256 是 4db630ffec90ceb59fdcb202ac4e99b36e2dc0752794fa38c3c95eae02dd3f54。可在 66c923826 的独立工程中将该文件作为 tests/previews.rs，运行 cargo test --frozen --test previews。以上四项失败不计入已通过的 138 项回归。
