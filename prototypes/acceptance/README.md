# 真实模型验收入口契约

按[基线 1.3](../../docs/V1.md)和[目录身份](../../docs/design/ai/01-catalog.md)选择模型。受测 Rust 产品与模型目录保持不变。仅调整验收驱动，旧的两个厂商快捷参数退出，不能静默改用其它模型。

- `python3 scripts/acceptance/cli.py exercise` 本地练习，拒绝 --model。
- `python3 scripts/acceptance/cli.py live --model "$MODEL_ID"` 仅传完整的 provider:endpoint:model。各段是非空 ASCII 字母、数字、点、下划线或连字符。只向 Rust 启动器传 ID，目录存在性、工具支持和凭证由产品判定。真实模式会产生 API 费用，只能使用获授权的配置。启动失败、任务中断、复验不通过都不得输出 PASS。
- 每次使用全新合成目录，读取源文件和测试，复现失败，先拒绝写入且核对原文，核对新提案差异后批准一次，复测原断言并重开日志。以 check.py 独立比对实际文件和前后测试。练习沿用原脚本单文件读取，不能代替真实模型证据。
- 运行 `python3 scripts/acceptance/selection_test.py prototypes/acceptance/cli.py`，同一测试去掉路径即可复验正式驱动。原型只演示参数选择，必须在测试中运行，测试替换进程启动，不能证明模型响应或真实产品行为。旧日志需核对同版程序、脱敏前后内容和独立产物。
