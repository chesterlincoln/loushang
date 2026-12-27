# 在应用外使用 AI SDK

[外部契约](../../proposals/ai-package.md) · [完整调用示例](../../../examples/sdk.rs) · [切换与摘录测试](../../../tests/sdk.rs) · [历史能力对照](../../baseline/ai/package.md) · [联合评审](../../reviews/ai/26-package.md)

## 从选择到再次确认

在 Linux 上安装支持 Rust 2024 的稳定工具链、rustfmt、Clippy、C 编译器、pkg-config 与 OpenSSL 开发库。独立检查另需 Python 3.11 以上的标准库读取 Cargo.lock。在仓库根目录执行下列命令。首次获取依赖后可以断网运行。

```sh
cargo fetch --locked
cargo run --frozen --example sdk
cargo test --frozen --test sdk
sh scripts/check-ai.sh --isolated
```

示例先显示模型预览，接着拒绝地址变化的项目覆盖，最后确认移除覆盖已恢复用户配置。它使用固定的 lab 样本和本地模拟回复。示例内对 User 来源的判断只对这组输入有意义。实际宿主应核对具体目的地、账号、工作区、当前授权和将要发送的内容。配置来自用户目录本身不能授予发送权限。

1. 给 CatalogLayers 传入允许读取的配置。先 build 新快照，成功后再替换。用 resolve 处理用户输入，用 get 精确恢复三段身份。记录身份和批准时的绑定，不能只存显示名称。
2. 用通过核对的 Model、Context 和 CallOptions 调用 stream。流中收到的文本和工具参数只能预览。用 finish 确认结果，再检查 Stop。Length 代表截断，ToolUse 交由执行方另行审批。遇到 [OutcomeUnknown](15-retry.md) 要查证原始结果，不能把请求当作从未发送。
3. 目录刷新不影响已经发起的调用。reply.origin() 可帮助定位原模型，无法证明新快照指向相同服务。配置变化后先停下，重新授权并绑定适配器。原 HttpAdapter 拒绝为不同的 Model 准备请求。即使模型相同，换账号也要重新核对许可。
4. 跨绑定时重建上下文。只向明确支持 [AssistantText](11-excerpts.md) 的目标转交重新获准的可见摘录。旧推理、工具输入输出和用户内容都不能自动跟随。SDK 不代管账号、撤销授权、恢复会话或执行工具。

需要阻止撤权后的重试再次读取历史时，参阅[受信宿主的回调许可](34-attempt-guard.md)。示例分别核对新回调准入、取消确认和本地借用释放。

## 验证可独立使用

当前库路径为 loushang::ai，暂未单发 crate。日常运行 `sh scripts/check-ai.sh`。独立检查用同一份目标清单，在新临时目录只导出 ai，复制三份声明数据和 SDK 源码，按当前 Cargo.toml 的单行声明选取直接依赖并裁剪 Tokio 特性。新目标目录不复用主工程的构建结果。首次离线解析只允许删去无关包，随后冻结临时锁。检查结束清理临时工程。若包清单布局或目标变化，须更新脚本和覆盖清单。

两种检查均运行格式、Clippy、库内测试、公开契约测试与示例。HTTP 测试使用受控本机回环。live 不带参数时提示用法，未发送请求。只有在明确选择真实服务后才按[传输说明](03-transport.md)单独调用。真实项目和四端按[产品验收](../../acceptance/product.md)另行取证。
