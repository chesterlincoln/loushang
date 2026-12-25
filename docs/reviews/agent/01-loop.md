# Agent 01 循环评审

## 设计自评

Codex 用外部调用者的借阅场景验证独立 SDK，两轮完成一次查时，未引入领域工具依赖。产品需要拒绝可继续、未知停止和提交前不执行。宿主持有全部可恢复状态，借用式 run 避免并发重入。原型只用完整调用和两轮，3 项契约测试及示例通过。正式实现须验证流式错误、批次去重、取消与退出收尾，Host 在持久层承担会话范围去重，后续与 Harness 集成实测。

## Agent01-D 送审清单（SHA-256）

```text
c4ea41164718345853dbccfd16fee61f7fa5d8c8f1d4fdd3bdb3f2db856408d7  docs/proposals/agent-loop.md
bb0ff27f230cb34e7b3b7749cf2edee1a01d2bc931b43b485c013af315feae33  src/agent/mod.rs
67903fc27e3c4cf9c1d630548c33f95852fc3a6d3a826444ffc3ea3e146aace4  src/agent/prototype.rs
7a9a3a5f9106cba270cebc77b1be048999da25171e086a5c3aa66be2c62e2fe3  examples/agent.rs
efa633ad098f1f0ef417a0caafcd5af52b4a24babffd403a2685907a450ff72c  tests/agent.rs
aa078df7668c8814e10629852cbfd200e4c2f8bc5c59272de8b45387adeb3881  /tmp/ls-agent-D.txt
```

DeepSeek、Kimi 均确认两轮原型的整批预算、提交顺序、失败即停、计数及拒绝回传符合目标。Codex 同意，正式实现复验这三项并扩展流式、重复 ID、取消与异常测试。通过设计轮。
