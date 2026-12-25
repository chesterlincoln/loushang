# P01 · 声明式扩展评审

## 设计自评

Codex 核对用户安装、授权、停用和更新路径。受信宿主按操作授权，声明只能引用，不能发放权限。单会话索引、批量启用前置核查、代际句柄可表达生命周期。读者可按示例从声明找到实际宿主操作。原型三项通过。正式实现要限制条目数、描述和总注册量，提供安全文件加载及依赖预览，验证未知版本、畸形输入、循环依赖不启用。真实调用与释放在产品集成验收。

## P01-D 送审清单（SHA-256）

```text
e8b8bf3edc85869782fd3a43bd65e541dce40cf94c380827afe19456d588135a  docs/proposals/capabilities.md
096fc89e9a5e5f7b741e02149e6e1c2f111246c02510b5dd0e6bfa54cdc90a9e  src/harness/plugins.rs
9c3dfacb4a519eb9b51eb8b9ff8395dbac5c7d59010aadf3b894b1313ee07fe4  tests/plugins.rs
9b1c5f01ddf22e7ce7d835a4c8f94d3d876b1311b1686b1e7aa5dfa32a297cbc  examples/plugin.rs
55faeba3c0288a8a3af9febd07bb7aa943b8ffab6f0168f3c04ba29d66a086eb  data/inspect.json
af369601134cecc339a8fa2141288e65ec5fdcf6200e4a0d250fee5ff3c152af  /tmp/ls-p01-d.txt
```

DeepSeek 确认无阻断，建议增加覆盖宿主名、启用后删除、依赖和多余授权。Kimi 首轮超时，原快照重试确认生命周期与权限，建议增加用户确认及异常路径。三方确认进入文件实现。采纳上述测试与授权提示，最终客户端单独验证。

## 正式实现自评

Codex 核查真实声明读取、输入边界、稳定版本及激活语义。文件选择发生在可信一侧，注册表拒绝末端链接，变更不热加载，摘要基于已安装内容。示例主动核对依赖、权限、启停与清理。6 项及示例、Clippy 通过。操作映射在产品层验收，依赖不会获得传递权限。

## P01-I 送审清单（SHA-256）

```text
4ebbd21ace3fe02fea1872a9462a3cc298c756a0a97e5e46a264240dd1a09c18  docs/proposals/capabilities.md
6d35738a983621c9ac98cd42179c4a43284124151a57a7b243c389c3dd35cca1  src/harness/plugins.rs
657902923d5104425f58fa76643573d45fd81673d1145fb891bb13e3464c82b0  tests/plugins.rs
05da4f661b3f54176ab2f2b9bfb849a2b1bb6e9e01c1d26efdb6e24544053bda  examples/plugin.rs
55faeba3c0288a8a3af9febd07bb7aa943b8ffab6f0168f3c04ba29d66a086eb  data/inspect.json
039ec4578bb189497bed1c6047031e32bbe5d39b9c863e3022c16edd201c2881  /tmp/ls-p01-i.txt
```

I 轮 DeepSeek 同意当前实现，建议补硬链接与容量边界。Kimi 首轮和原快照重试均超时，需补齐实现评审。

## 正式实现拆分复核

Codex 对照提交 c602b21e9 的 hosting、e82402e17 的 harness 与 plugins 复查职责。针对超时，将同一实现按职责拆分，源码、测试与示例节选移除空行与行首缩进，附各模块真实日志要点。每份按实际内容记录摘要。原型与正式实现范围仍分开。额外复核未改变用户交付条件。

## P01-R-manifest 送审清单（SHA-256）

```text
e83e8c424b8290db39051eaf750dc76b69f62f69ee651725943f86f7097da3a2  /tmp/ls-review-manifest
```

## P01-R-plugins 送审清单（SHA-256）

```text
f1b4b969b64c2d30a1b9c5e2055e069c5777f939036c523648beebba08dc657e  /tmp/ls-review-plugins
```

## 结论

manifest 轮 Kimi 确认文件、摘要与声明边界，DeepSeek 认为缺少路由实现和其余测试。拆分的 plugins 轮已完整附上所缺路由、生命周期和测试，DeepSeek 确认，Kimi 首次超时后按原快照复核确认。结合首轮 DeepSeek 的全量审查，代码与测试均已覆盖，三方无剩余阻断。操作许可不是执行许可，用户确认与实际调用另验。见[正式设计](../../design/production/01-capabilities.md)。
