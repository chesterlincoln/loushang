# R26-A · 采样前核算完整请求

[现状](../../baseline/harness/r26.md) · [契约 D1–4](../../proposals/r26.md) · [示例](../../../examples/context_window.rs) · [契约测试](../../../tests/context_window.rs)

## D1　换用小窗口时先查余量

运行 `cargo run --frozen --example context_window`。未选模型时显示未知。选定模型后，宿主先核对路由、来源、完整性和权限，填写这次请求的 `generation.max_output_tokens`。从 `loushang::harness::context::window` 引入 `Window`、`estimate_text` 和 `Balance`，调用 `Window { percent: 80, ceiling: None }.assess(&request, estimate_text)`。

[目录](../../../src/ai/catalog/load.rs)已拒绝配置窗口超过模型声明。缺配置时使用声明，再用正的任务上限收窄。[核算](../../../src/harness/context/window.rs)先拒无效策略、缺省输出上限和超过本次窗口的预留。[严格预检](../../../src/ai/invoke/validate.rs)再核零输出、模型输出能力、工具配对和内容。[Budget](15-context.md)取比例向下取整与扣除输出后余额的较小值。窗口 4096，80% 得 3276，预留 512 后剩 3584，可用输入为 3276。

判断结果时检查 `Room.balance`。仅 `Available(n)` 满足本地预算，零表示恰好装满。`Short(n)` 表示还差 n，须拒绝本次发送。示例把窗口缩到 512，输出占满窗口，有输入就放不下。`Invalid` 要纠正策略或请求，`MissingOutputLimit` 要补填输出上限，`OutputTooLarge` 要调整预留或窗口，`UnknownInput` 要取得可信计量。任何错误都应停下。

## D2　选择计量来源

计量函数在上述检查通过后同步调用一次，只借用本次请求。仅允许受信本地函数，禁止外发、保存正文、记录投影或重入。读数与错误也按权限展示。只接收经过大小检查的资料和可信 schema。预检会编译 schema，宿主应把整个调用放在并发受限的工作线程，返回后重新检查取消。

- `estimate_text` 复用[私有逻辑投影](18-model-input.md)，逐 UTF-8 字节估算，含系统、选项、工具定义、调用参数、结果、历史和已授权文字。沿用列表、深度与节点上限，以 null 占一个准备体节点。临时逻辑编码最多 32 MiB，只返回长度，随后释放。遇到图像、附件或投影失败返回未知。单独调用该函数不会预检。
- 模板和分词差异可能导致误拒或低估。要求准确计量时，用同一签名传入对应模型的整份测量函数，返回 `Count::Measured(n)`。无法确认就返回 `Count::Unknown`，零也按未知处理。混合前缀观测与尾段估算时用 `Bundle::usage` 保留明细，整份只标 `Count::Estimated`。不要拿上次计费量抵扣本次输入。

## D3　拒发后保留完整工具对

不修改请求，不裁历史，不消耗或重置原任务余额。宿主可调整输出、按整组重选可选资料或发起压缩，之后重新授权并重新核算。每次重试和工具续轮都要在已有受信记录器的 `record_attempt` 内复查。仍须核准实际载荷、写权与归档，不得用示例替换原记录器。R26-B 联 R14、R25、R28 复验长期任务。K11、K12 负责真实提示与资源，U16、J10 负责四端。

## D4　独立复核

运行 [sh scripts/check-window.sh](../../../scripts/check-window.sh)。隔离 SDK 只含 Harness 及依赖。下游用本地合成适配器核实首次发送、缩窗拒发、放宽后重试的累计发送数为 1、1、2。多媒体测量回调用固定值验证替换时机。这里没有真实模型计量、网络发送或持久恢复结论。
