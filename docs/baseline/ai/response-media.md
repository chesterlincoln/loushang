# AI17 · 输出分块和可复用媒体

lane/gui@0ab5bc1c26d9，docs/internals/architecture/ai/loushang-ai-raw-part-design-v1.md 规定归一的图片和文本片段以及提供商边界，loushang-ai-public-api-design.md 规定基于生效模型检查能力和唯一终态。上游没有为 Rust 规定具体的图片类型语法，也不能从 image_part 的存在推断内置服务都能生成图片。本节点检查独立 SDK 自选适配器的实际输出边界，内置编解码与上层展示仍属于 P01.2d、P02 和 P08。

079808884 加 AI14 和 AI15 的测试树，输入按 AI10 在进入扩展前核对媒体类型和非空字节。输出由 src/ai/invoke/assemble.rs 接受 Part::Image，再在 finish 核对模型输出模态。两个风险需要通过公开调用核实。

1. 调用者消费 Event 时可能已经看到目录不支持的媒体。末尾失败不能撤销已展示的增量。
2. 空载荷或任意声明类型的图片如果被报告为成功，可能在下一轮把已确认回复投回上下文时才发现不符合输入契约。需要分清媒体结构有效与目标是否接受该模态，两次调用可以使用不同模型。

继续遵守有界传输，不能引入通用媒体解码器，不能将声明为 image/png 的任意数据视作已验证图片。图像内容解码、缩放、展示隔离与防止资源耗尽仍是消费端义务。另行核对私有推理和工具参数、结构化输出、费用及供应商协议。

正式提交 ffc5f1e75 对应上述基准，AI17/baseline.sha256 核对实际源文件。独立工程执行 cargo test --frozen --test response_media。文本专用绑定收到图片、图片专用绑定收到文本，两者均在 finish 返回 Protocol，但事件已发布。图片专用模型发出 text/plain 或空载荷时均成功并对外展示。4 项反例全部失败，见 AI17/before.rs 和 red.log。
