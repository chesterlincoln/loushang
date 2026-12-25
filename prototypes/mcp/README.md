# 问答工具原型

执行 `python3 -B prototypes/mcp/contract.py` 检查本地协议预演。原型一次写入整组消息，只对夹具有效。正式客户端须等前一项验证通过才能发下一项。无线上通信。

从仓库根运行以下示例，使用离线 MCP 夹具通过公开 CLI 请求一次验证。看到提案后输入 `:no 序号`，预期显示已收到拒绝。输入 `:quit` 退出。

```sh
profile=$(python3 prototypes/mcp/example.py)
d=$(mktemp -d)
bin=target/debug/loushang
"$bin" sample --root "$d/project"
LAB_API_KEY=lab-fixture-123 "$bin" cli --mcp "$profile" --root "$d/project" --state "$d/state" --read addition.py --check /usr/bin/true
```
