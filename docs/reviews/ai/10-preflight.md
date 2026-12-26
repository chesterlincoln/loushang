# AI10 · P01.2a 正文与媒体输入

基线 rust/main@cb6be2aa0，lane/gui@0ab5bc1c26d9。各版同题分别经两个评审 MCP 发送。档案 R2/<轮次>/ 下有 request.txt、attempts、回执、结果与补丁。记录时间为客户端 UTC。仅审正文及媒体，工具配对、schema、恢复表示、输出和实发另行核对。

## 设计 D1

Codex 送审前自评通过。产品上，图文任务保留材料供重新选择，不能自行删减。架构上，检查目的绑定和角色，允许扩展处理内置协议不能表示的图片。Rust 原型在去除上层的工程中汇总引用，正式实现应单次借用、按剩余预算扣减、移除重复规则。两项旧反例和四组新矩阵覆盖三协议、三调用与自选适配器。额外验证文本计费、历史限额和真实回传图片可加强实现证据。示例只访问公开接口，清楚区分成功预览与确认发送。restored_text 警告归下一节点。

原型用 AI09-I1 的 ai-only.sh 生成的独立工程，src/ai 在应用 patch.diff 和新增 prototype.rs 前与基线逐文件相同。运行 cargo test --frozen --test preflight 和 cargo run --frozen --example media_preview。before.log 为主工程仅运行原两项反例时的日志，工作路径已替换。

```text
deepseek | 2026-12-26 02:03:31 UTC | 2026-12-26 02:05:06 UTC | returned
kimi | 2026-12-26 02:03:31 UTC | 2026-12-26 02:06:37 UTC | returned
4dcc800a9b30cc24ea478486a3852b21fdd7cd13878d89c8a8404661433cce10  docs/baseline/ai/preflight.md
21b8b890598184ae6efe7be38b0dc907046dc4a675c55d859b0788c6a713a44e  tests/preflight.rs
488eed004b89982e3ad508edd52558fed085c64e2aeec8a847e4643a0813f93f  examples/media_preview.rs
3fe69b9cf26a5d787c5ae38fe2ca788717d1410bc2d613aed16a835cefb80ab6  docs/proposals/ai-preflight.md
d1c2a94af931c9744a8f90d992f16494f2633862851f860b76bd2541a5af170e  request.txt
eef89e416c491a1ab243f89ce36c17443a8ed72c02628c61c72b5fab1dc28996  deepseek.md
8392f51603ffe7add0b22ea320aed820323250e3366ea25d35c7fbf011c45177  kimi.md
5e82c780a4d5f236d630610767bfcf4502af8962a1a170ad1b2d7151fa69ea9b  results.txt
f3427a302e1bff06655640c3fe31845848b15a4a4515b5acf9c6e7626a35e99a  prototype.rs
e967d82f7cbd0dc4610f4ba8c311667dce9de4434da97cf4cc9157036deb0fd0  patch.diff
03639259f74989227ba7b24d1151ef6a6e416a0dfdb7f46823198acc8c73ba0c  before.log
```

两方收到尾标，五视角明确通过 D1 原型，均未批准直接合入。DeepSeek 要求明确工具失败的自动前缀。Kimi 要求去除暂存和双遍历、检查扣减、补工具、空白、Unicode、单一角色内容测试并做回归。均采纳。单独添加空失败结果反例，原型在仅图片输入的 Chat 仍生成文字。补充这项协议边界后按 D2 复审。

## 设计 D2

Codex 送审前自评通过。产品与使用者保留原选择和明示错误，协议生成的失败提示单独约束，避免破坏扩展使用布尔值的能力。原型的额外遍历只适用于验证，正式在角色编码分支做 O(1) 检查。十项离线契约测试及示例通过，新测试覆盖仅调用、仅图片、失败标志、仅助手正文越界、空白与 Unicode 合计。red.log 是 D1 添加失败标志反例的失败输出。

```text
deepseek | 2026-12-26 02:07:06 UTC | 2026-12-26 02:07:22 UTC | error
kimi | 2026-12-26 02:07:06 UTC | 2026-12-26 02:07:23 UTC | error
4dcc800a9b30cc24ea478486a3852b21fdd7cd13878d89c8a8404661433cce10  docs/baseline/ai/preflight.md
c8ded61f1ded01686dd96fac9128101c0f44f7cb2e615eb318c480f9b9653b9d  tests/preflight.rs
488eed004b89982e3ad508edd52558fed085c64e2aeec8a847e4643a0813f93f  examples/media_preview.rs
f06e327abe45804b58ad5a269beef34dc4a7ff81527a1cc482dc6035e26f9dad  docs/proposals/ai-preflight.md
074c419fb0ecf3100066105bfbcb04de8c4cc798351c8219972b853ce03e3a2e  request.txt
80b6e44fe1ab0472ba04e5387eb33d50f65eae8e85f9cf86293c3713e01a4e03  deepseek.md
fad5e71b72a96df677a22249d0569f38f894eca1a5354ca183ed9a00c3cdca9b  kimi.md
64560b3816129538f3db9645750dba87f263e73c9a59db7fee01d5764ea940f4  results.txt
f3427a302e1bff06655640c3fe31845848b15a4a4515b5acf9c6e7626a35e99a  prototype.rs
ac210546cdd7ac43fd0f090c34094bfe1a25900f14efc1e313f7f12090d73c30  patch.diff
f563883924ab8d6540066573d974196af25cedd9cd9784b53f5c230391f10aa4  red.log
```

两方均返回请求超时，未通过，原材料重试。

## AI10-D2a 重试

材料与 AI10-D2 相同，仅替换请求标识和尾标，Codex 复核同版自评不变。

```text
deepseek | 2026-12-26 02:07:44 UTC | 2026-12-26 02:07:57 UTC | error
kimi | 2026-12-26 02:07:44 UTC | 2026-12-26 02:08:01 UTC | error
4dcc800a9b30cc24ea478486a3852b21fdd7cd13878d89c8a8404661433cce10  docs/baseline/ai/preflight.md
c8ded61f1ded01686dd96fac9128101c0f44f7cb2e615eb318c480f9b9653b9d  tests/preflight.rs
488eed004b89982e3ad508edd52558fed085c64e2aeec8a847e4643a0813f93f  examples/media_preview.rs
f06e327abe45804b58ad5a269beef34dc4a7ff81527a1cc482dc6035e26f9dad  docs/proposals/ai-preflight.md
34b8f17f4e76d4345d6b1de069625d11ab010fde141b2d09cf29ed55418aad81  request.txt
80b6e44fe1ab0472ba04e5387eb33d50f65eae8e85f9cf86293c3713e01a4e03  deepseek.md
fad5e71b72a96df677a22249d0569f38f894eca1a5354ca183ed9a00c3cdca9b  kimi.md
64560b3816129538f3db9645750dba87f263e73c9a59db7fee01d5764ea940f4  results.txt
f3427a302e1bff06655640c3fe31845848b15a4a4515b5acf9c6e7626a35e99a  prototype.rs
ac210546cdd7ac43fd0f090c34094bfe1a25900f14efc1e313f7f12090d73c30  patch.diff
f563883924ab8d6540066573d974196af25cedd9cd9784b53f5c230391f10aa4  red.log
```

两方再次请求超时，未通过。两次均未取得任何审查内容。

## AI10-D2b 同版增量与合并核对

改用已审原件与增量核对。paths.txt 校验 D1 的正文契约、原型主体、前六项测试在 D2 保留。D1 的上游基准、公开入口、原六项测试和示例原件由 D1 覆盖。D2b 送出合并契约、完整原型、插入点补丁、工具编码、拒绝辅助、四项追加测试、原示例、失败和合并复验。Codex 已逐段核对，自评通过。上一版两次失败记录保留。

```text
kimi | 2026-12-26 02:08:25 UTC | 2026-12-26 02:08:41 UTC | error
deepseek | 2026-12-26 02:08:25 UTC | 2026-12-26 02:08:41 UTC | error
4dcc800a9b30cc24ea478486a3852b21fdd7cd13878d89c8a8404661433cce10  docs/baseline/ai/preflight.md
c8ded61f1ded01686dd96fac9128101c0f44f7cb2e615eb318c480f9b9653b9d  tests/preflight.rs
488eed004b89982e3ad508edd52558fed085c64e2aeec8a847e4643a0813f93f  examples/media_preview.rs
f06e327abe45804b58ad5a269beef34dc4a7ff81527a1cc482dc6035e26f9dad  docs/proposals/ai-preflight.md
7a05f908f7217b6f5f17bcd70bb858f3e6dfcb07bea669cb7909e9ec3bf3dbac  request.txt
80b6e44fe1ab0472ba04e5387eb33d50f65eae8e85f9cf86293c3713e01a4e03  deepseek.md
fad5e71b72a96df677a22249d0569f38f894eca1a5354ca183ed9a00c3cdca9b  kimi.md
64560b3816129538f3db9645750dba87f263e73c9a59db7fee01d5764ea940f4  results.txt
f3427a302e1bff06655640c3fe31845848b15a4a4515b5acf9c6e7626a35e99a  prototype.rs
ac210546cdd7ac43fd0f090c34094bfe1a25900f14efc1e313f7f12090d73c30  patch.diff
f563883924ab8d6540066573d974196af25cedd9cd9784b53f5c230391f10aa4  red.log
c4b668c1ec7c38b0e508a4bbfd41ff8349b2e191f0bd3cac46b39dd8d0871f53  paths.txt
916d535d018ae9da62a7e589f3797ce10196fb608f1de9a3f7d2588b0a136e2c  more.rs
```

D2b 两方均超时。约 22 KiB 输入仍在约 16 秒内失败，不能据此认定是输入长度所致。

## AI10-D2c 聚焦唯一增量和整合

缩至独立原件 D1 之外的新增规则、原型新增行、工具编码、全部四项新用例与整合测试、示例结果，同一快照依次调用，核对服务是否可用。Codex 自评不变。

AI10-D2c-r1 为 deepseek 对 AI10-D2c 原始请求的重试，正文和标识均不变。Codex 核对原件无变化。

```text
deepseek | 2026-12-26 02:09:06 UTC | 2026-12-26 02:09:20 UTC | error
kimi | 2026-12-26 02:09:20 UTC | 2026-12-26 02:10:35 UTC | returned
4dcc800a9b30cc24ea478486a3852b21fdd7cd13878d89c8a8404661433cce10  docs/baseline/ai/preflight.md
c8ded61f1ded01686dd96fac9128101c0f44f7cb2e615eb318c480f9b9653b9d  tests/preflight.rs
488eed004b89982e3ad508edd52558fed085c64e2aeec8a847e4643a0813f93f  examples/media_preview.rs
f06e327abe45804b58ad5a269beef34dc4a7ff81527a1cc482dc6035e26f9dad  docs/proposals/ai-preflight.md
a1a0772e05cc37a80bd4a405ead40cff18fbd3fce462e59258e2d7470342a598  request.txt
80b6e44fe1ab0472ba04e5387eb33d50f65eae8e85f9cf86293c3713e01a4e03  deepseek.md
9cb50854636d8ae6cffaea35af8b0eccc699a93548523f74bf516c64f8634aa8  kimi.md
64560b3816129538f3db9645750dba87f263e73c9a59db7fee01d5764ea940f4  results.txt
f3427a302e1bff06655640c3fe31845848b15a4a4515b5acf9c6e7626a35e99a  prototype.rs
ac210546cdd7ac43fd0f090c34094bfe1a25900f14efc1e313f7f12090d73c30  patch.diff
f563883924ab8d6540066573d974196af25cedd9cd9784b53f5c230391f10aa4  red.log
c4b668c1ec7c38b0e508a4bbfd41ff8349b2e191f0bd3cac46b39dd8d0871f53  paths.txt
916d535d018ae9da62a7e589f3797ce10196fb608f1de9a3f7d2588b0a136e2c  more.rs
```

```text
deepseek | 2026-12-26 02:10:00 UTC | 2026-12-26 02:10:13 UTC | returned
a1a0772e05cc37a80bd4a405ead40cff18fbd3fce462e59258e2d7470342a598  request.txt
f5308b7b0fe483d19ab835cdd37c35ae26afac1b2bd770553cdd42cb8edc9aa2  deepseek.md
```

D2c 首次 DeepSeek 超时。Kimi 正常返回，DeepSeek 复用相同字节原件重试后返回。两者均确认尾标，均从五个视角明确通过，未留设计阻断。D1 基线与 D2c 新增四项及交叉影响的并集覆盖完整设计。仅据此进入实现。

## 实现 I1

Codex 送审前自评通过。调用者无需更改签名，公开示例按错误分支保留原输入。两入口复用相同约束，适配编码在检查模型之后执行。以 checked_sub 限制合计量，单次只读扫描不收集中间数组，配对修复无新增正文。HTTP 内置调用会在两道入口各扫描一次，协议生成的前缀只在 OpenAI 两编码生效。失败与成功矩阵、上层回归和独立包复验均符合预期。仅声明检查，不检验媒体真实性。

主工程执行 scripts/check-ai.sh 通过 138 项及 11 个示例入口，Agent 和治理另 19 项及 run、governance 示例通过。独立工程用 ai-only.sh 再验同一套 138 项及 11 个示例，保留 restored_text 未使用警告。live 无参数不联网。results.txt 摘取相关结果，module.log 和 ai-only.log 归档全日志。

```text
deepseek | 2026-12-26 02:12:12 UTC | 2026-12-26 02:12:51 UTC | returned
kimi | 2026-12-26 02:12:12 UTC | 2026-12-26 02:13:55 UTC | returned
e8f60bd5c51f2204ed92186c7c30cd529d31f2681bb6de4220068ce87fb3b262  src/ai/http.rs
ef0ad83c5b1bfeb59268ebc2e436ac25c93a9c6819a5dbf39857b523c5397c26  src/ai/http/prepare.rs
940c6a466fd2296b5359af6a976293d745ee80a75e3ea02aabd88a4b8138ece9  src/ai/invoke/mod.rs
b20d42ce5d729afedbdd4186ea61180cda0896d265b481526274b08ef1f59ed9  src/ai/invoke/validate.rs
c2e54db12c0d8ecbf6f8c284acda4164fedc685447b2fb1f7803a7859428f598  src/ai/invoke/content.rs
3218861943946a63e8220f5bafc5ae0059f59526375822dc4deddf9d898f11ba  scripts/check-ai.sh
4dcc800a9b30cc24ea478486a3852b21fdd7cd13878d89c8a8404661433cce10  docs/baseline/ai/preflight.md
c8ded61f1ded01686dd96fac9128101c0f44f7cb2e615eb318c480f9b9653b9d  tests/preflight.rs
488eed004b89982e3ad508edd52558fed085c64e2aeec8a847e4643a0813f93f  examples/media_preview.rs
f49eeb15a367d88959984f4d6372d43c0155c6fa026aa8b02e9c53f18392bd20  docs/design/ai/10-preflight.md
73c17308caa509e536823a853f37413d642bd26f5555c88a0c78cd57107d8079  docs/design/ai/README.md
16d50ee6905ad23468beaee50cf89605ec07f48c1bcc4503efe6301f226b8b67  request.txt
58da81032f89d4e98f583cc6cfd4d9a1c09ca370bd9799a6f931c56c5bfe32ea  deepseek.md
09f7ba00965d6b62ec952b3e80987ad72af538e85a28e21f4e86f067f36ebe80  kimi.md
5729fc169cb5e38c20f7e57cb8826a1a92efc441fba8b9da56c0f808e61f4491  results.txt
0be79fcc0b0e44420ec1e876b39d33e00e7b72ab58ce1eb804ce43a42c2d5132  patch.diff
618b7294a3e4c46584848411060c46bbb4591e99e0f04a0d6475394e98a66d34  ai-only.sh
e8493ec152d814e33a37d601c4dfb0a79a3e9d4b11e5405f900a7e1616d48dcc  ai-only.log
9b55b312523c0c74304366eacdadbd036e0abb2dd630ee9ec25261f9c90df81d  module.log
```

DeepSeek 与 Kimi 均确认完整尾标，五视角明确通过。双方核对了共享检查、协议限制、失败前缀、预算及无副作用矩阵，未留本节点阻断。两轮通过仅限[正文与媒体输入](../../design/ai/10-preflight.md)。后续不得将预览成功等同于协议实发或历史分享授权。
