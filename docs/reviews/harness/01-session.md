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

D3a 的 Kimi 首次超时，原快照重试完成。D3a、D3b 三方确认 API、示例、状态机和测试支持进入正式实现。采纳补批次、失败结果、绑定、重启和游标。Receipt 是提交事实，复制它不会导致库内发生执行，消费式授权也不能防止持有执行器的受信宿主重复调用。保留回执查询语义，由 H02 独占执行和检查新鲜性。

## 实现自评

Codex 核对版本、序号、身份、锁、异常写入与授权。受限快照提交简化原子性，接受小会话按历史长度重写的成本。9 项测试、模拟两次真实重开示例、Clippy 通过。注入原子替换失败后原实例冻结，重开记录待核实，旧许可重放为假。未覆盖断电、恶意同 UID 程序或共享网络存储。

## H01-I 送审清单（SHA-256）

```text
8333dcba5ac707d4ef66ed96a39f3e7e43e577b7a640ea5ad6453a69ebc36fa6  docs/proposals/session.md
2735d33a8dba1d9086c8c2ab789089200e3ac9d45a93800d5c102e6e19d63ef5  src/harness/mod.rs
02d1b3d6dafae78e2c32b30f186056d5808b63d3e676dd951c2d4bc670c80fd4  src/harness/session.rs
b1ec4833767469f0efb3c31c78bba1fcef9474febdb125bab77f88a24b3d54be  src/harness/storage.rs
9ee8e697dfff021549457c3d69811a9b4438f8530f98db5dfe18e9a0f0fa2f09  tests/session.rs
670a9e8061ad9fb37398cf62e54b4a8d93083ebfee2856c53fb43708e600533f  examples/session.rs
807282535a52778127aa2223caa21159493406274111cf73e5d72c1304bc77cf  /tmp/ls-h01-i.txt
```

H01-I 的 Kimi 超时。DeepSeek 认为公开内存构造可能产生非持久许可，容量异常后不应再正常追加。Codex 认可，原型 memory 收为内部回放构造，正式公开 open 始终带独占锁、落实写盘，全部契约用真实私有目录重跑。容量失败只可追加收尾。新增目录权限、硬链接及超限后再次追加反例。11 项、示例与 Clippy 通过。按公开状态和存储分两份复核，同一源码与执行结果。存储故障实测覆盖替换失败，目录同步失败未独立注入。

## H01-I2a 送审清单（SHA-256）

```text
2735d33a8dba1d9086c8c2ab789089200e3ac9d45a93800d5c102e6e19d63ef5  src/harness/mod.rs
bbecb327978e19acadbf37bd606fa87400d70b7239d3f0fa94b48b1d8557e378  src/harness/session.rs
3da86f1e5c37f90020d0e0d1185ac53b2b78fe8b6bdb0355402cb1a88dd1d68c  /tmp/ls-h01-state.rs
670a9e8061ad9fb37398cf62e54b4a8d93083ebfee2856c53fb43708e600533f  examples/session.rs
c244d76fd4d74126316c836dbf5bd3a5bb8caa3bbe4ba5056c28b3caab57e113  /tmp/ls-h01-i2.txt
```

## H01-I2b 送审清单（SHA-256）

```text
3775cecee3569f62bb294267424d293a13d03b7079d10c3ce369d7b3737c5087  docs/proposals/session.md
b1ec4833767469f0efb3c31c78bba1fcef9474febdb125bab77f88a24b3d54be  src/harness/storage.rs
d627ef5df2ff584a7650e8d854e818dc14db089eb67792997eb157a1d47d9458  /tmp/ls-h01-io.rs
c244d76fd4d74126316c836dbf5bd3a5bb8caa3bbe4ba5056c28b3caab57e113  /tmp/ls-h01-i2.txt
```

I2a、I2b 的 DeepSeek 指出回拨重试、异构版本识别、重命名后同步失败未覆盖。Codex 采纳。宿主时钟仍由可信运行层提供，单次 Pending 观察过期后不可逆，重开后待批自动关闭。先读最小版本号再解码主体。以仅测试可见的开关注入同步前错误，原实例和重开后的许可均不可用。定向单测 1 项、契约 11 项、示例与 Clippy 通过。

## H01-I3 送审清单（SHA-256）

```text
f798f95aa04a3dd050a5ac1e9b49360024d335bb3a16e97a3ea3f9997cd15287  /tmp/h01-i3-state.rs
0a2169252778625ee408ff9f8ca9b35b3ba5bf07a69bce6ebe1b186034484d30  /tmp/h01-i3-save.rs
02df0528ff2a851d921b681bdb442273634a75769a4ab1969f48cd82a0d9ffe3  /tmp/h01-i3-test.rs
604ffa372862d605472eb91da1d1c71b6e62eaeb5955a47822ea66f26dd020e6  /tmp/ls-h01-i3.txt
```

I3 DeepSeek 指出故障注入缺少瞬时性、回拨测试未覆盖重启。Codex 核对实际重开无条件关闭 Pending，不需要另存过期标记。原逻辑未改，补模拟重开时钟回拨，在同一写者重试前撤销同步故障。受影响的三项通过。

## H01-I4 送审清单（SHA-256）

```text
05186903708d94842b3e3ff5355819264b4a8e4e1073b9aa9a7e9513d878f39d  /tmp/h01-i4.rs
825748c136056197d59222b596bc4f21f07ecf1c1081f4937de576d07867892d  /tmp/ls-h01-i4.txt
```

I2a 和 I2b 的 Kimi 均超时。需用最新实现重新核对状态机和存储，定向复核不代替完整实现评审。

## 正式实现拆分复核

Codex 对照提交 c602b21e9 的 hosting、e82402e17 的 harness 与 plugins 复查职责。针对超时，将同一实现按职责拆分，源码、测试与示例节选移除空行与行首缩进，附各模块真实日志要点。每份按实际内容记录摘要。原型与正式实现范围仍分开。额外复核未改变用户交付条件。

## H01-R-state 送审清单（SHA-256）

```text
341118046e4b289ac5d9d241d06f55ea9c581927296d2959277f3726bb60a21f  /tmp/ls-review-state
```

## H01-R-log 送审清单（SHA-256）

```text
669808f889e887940344c98428978eaeb75a7a955d8d020524ff338580433628  /tmp/ls-review-log
```

## H01-R-session 送审清单（SHA-256）

```text
b55b40379c84800f1a4968b54210896a144a13bc51f97422525b98547c36d297  /tmp/ls-review-session
```

## 结论

I3 Kimi 与 DeepSeek 均要求跨重启回拨证明。I4 两方复核回拨与瞬时同步故障，确认重启时作废未提交审批，意图已持久化但确认失败则进入待核实。正式实现拆分 state、log、session 三份均完成三方评审，状态机、存储与公开用法无剩余阻断。共 12 项集成用例、替换后故障单测和 session 示例通过。保留界面层待核实提示与禁重试验收。见[正式设计](../../design/harness/01-session.md)。
