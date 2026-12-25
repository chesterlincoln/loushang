# M01 · MCP 模型验收

## Codex 设计自评

用户要求研发及两家模型实测均走 MCP，保留三协议与产品权限。采用受信服务配置、单次文本建议和原有 Agent 循环。比直连相同网关可核实 MCP 身份，比让问答服务控制工作区更好地保留用户审批。预演通过提案、拒绝反馈、工具错误、多块及 ID 错配，独立示例能生成配置。正式实现须在发出问题前核实工具，验证配置及密钥隔离、范围和取消，禁止凭证兜底读取和历史会话串用。完整模式无流式增量，需实测用户看到最终结果。原型不证明真实兼容，必须复验同一夹具和两家真实修复。

## M01-design 送审清单（SHA-256）

```text
03046dfeaa5a0fe65fe8fb63297327b03a244ce2da283b5bce7afe7161c7c7e2  docs/proposals/mcp.md
97955d477c074e28c8c5f17a0b99e9e8bb240ccb16cd29da2b177a1abe63c37e  docs/baseline/apphost/README.md
52f146aeac5f73d94635598833d6a2ab1ac566293de01f6d99ef66d6c363db9d  docs/V1.md
c474418543f6af5ec002a683bd4657aae2059971280155da1ab8e3c570be399b  prototypes/mcp/contract.py
53e02704f2fbd76621bba10aabdf4ea071b48516c9e268449d922aeb482e9630  prototypes/mcp/example.py
97c29a89ba5fd44d82b70a90cbaf545bdffb9517b426935c3f126e991029ec48  prototypes/mcp/server.py
291602074c986aee69ab5452494867c8bab3d9794d38b1b1d6f640b020693bec  prototypes/mcp/README.md
2534cbc3df47e6b685df29856693cb2fa6bcabba684189e480a3e3c8fbe30304  /tmp/ls-mcp-first.log
```

DeepSeek MCP 未见技术阻断，要求取得两方独立 MCP 意见后方可实现。两方已各自收到同一送审包并独立回复，没有共享双方意见。Kimi MCP 同意进入实现，要求正式验证顺序握手、拒绝与过期、配置更换、清理及四端。采纳两方要求。额外向两台本地服务实际发起无凭证 initialize 和 tools/list，均协商 2025-06-18 并声明仅需字符串 question，服务名与工具名匹配，关闭 stdin 后均退出 0。允许正式实现，尚不能据此验收。
