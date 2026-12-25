# H01 会话日志评审

## 原型自评

Codex 核对了受信宿主和公开客户端边界，记录已接受动作并只给新鲜批准一次许可，按序重放不会自动创建执行。示例使用独立笔记产品，模拟意图后中断核实。定向 4 项测试与示例、Clippy 通过。原型未实现磁盘，不具备持久化和多进程证明。宿主须提供真实时钟、身份与版本，禁止客户端直接选择动作。正式阶段需验证拒绝伪造版本、操作重放、容量、重启与落盘失败。

## H01-D 送审清单（SHA-256）

```text
919e2eb428371258e60813cd6b7582c2e4e6d7bd9137aeda2a8bd82781b999be  docs/proposals/session.md
7d355680de78b5f99b18283d49e8b0bf91954ac69fae61fc419b99f929b3d135  src/harness/mod.rs
05b52c0ff9c8a4ddfc39630939d4ae41833ec6bc5a96d8010cc27886e1428778  src/harness/prototype.rs
3f00e9b9b79b607611ab4a0e8da953e0a6fe357564339c865ef3ed8d0cdefc35  tests/session.rs
8f90c4896ed8d1e083d697dbb1865ce9138fe04aeb3b645f706d5868428a2ade  examples/session.rs
9aac3e445ff9a35cba87484f77b466a3bd1a3cb94ec661b3974bd404998365cd  /tmp/ls-h01-d.txt
```

D1 的 DeepSeek 将独立宿主 SDK 与不受信客户端视作相同权限主体，要求隐藏全部写入 API。Codex 复查系统契约，外部调用方可以编写自己的受信宿主，客户端只能调用 AppHost。选择明确威胁边界，保留宿主 SDK 公开可用。采纳连续两次中断示例，另补拒绝回执不代表执行许可的独立断言。5 项及示例通过。

## H01-D2 送审清单（SHA-256）

```text
38de742ddc9e2ab237c64b7fffa200731e5133dd4e235abb16e5f06212425574  docs/proposals/session.md
a50ba84ab07e059256b3ada2308d6604b9b28546b8a015540f0c3a1da4abe420  src/harness/mod.rs
94cafea864e921124b2dc46eaa17faa2fa86be32c23d30481761bfefdb9fb5c5  src/harness/prototype.rs
ed8be9dbb30524005a9ff1e839e8e2a5e30d9e19c57e8623767777e6285d3609  tests/session.rs
3aea74191d29e798ca6d0478c83d53dea2c0ee75c57109a288e590b7607bcc01  examples/session.rs
33d6e1977a7ac23a656488d66cb0883749c1fbc3e440a81d7df96f48ff357545  /tmp/ls-h01-d2.txt
```

H01-D2 的 DeepSeek 同意进入持久化阶段，建议补充正常结束、只读结果和绑定校验。H01-D 和 D2 的 Kimi 均超时，D2 同材料重试也超时。拆分 API 契约与实现、测试后复核，未获全套结论前不开始持久化。

## H01-D3a 送审清单（SHA-256）

```text
38de742ddc9e2ab237c64b7fffa200731e5133dd4e235abb16e5f06212425574  docs/proposals/session.md
a50ba84ab07e059256b3ada2308d6604b9b28546b8a015540f0c3a1da4abe420  src/harness/mod.rs
3aea74191d29e798ca6d0478c83d53dea2c0ee75c57109a288e590b7607bcc01  examples/session.rs
33d6e1977a7ac23a656488d66cb0883749c1fbc3e440a81d7df96f48ff357545  /tmp/ls-h01-d2.txt
```

## H01-D3b 送审清单（SHA-256）

```text
94cafea864e921124b2dc46eaa17faa2fa86be32c23d30481761bfefdb9fb5c5  src/harness/prototype.rs
ed8be9dbb30524005a9ff1e839e8e2a5e30d9e19c57e8623767777e6285d3609  tests/session.rs
33d6e1977a7ac23a656488d66cb0883749c1fbc3e440a81d7df96f48ff357545  /tmp/ls-h01-d2.txt
```
