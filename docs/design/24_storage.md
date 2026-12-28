# 24 数据归属与存储布局

判断文件应该存在哪里，先看它由谁写入、丢失后能否重建、需要保留多久。用户的会话与一次运行的临时快照可能包含相似内容，但清理条件完全不同。

## 本机数据的生命周期

| 类别 | 默认位置或解析入口 | 使用规则 |
| --- | --- | --- |
| 持久用户数据 | `$LOUSHANG_HOME/data` | 保存会话和用户索引，兼容目录仅供只读发现 |
| 机器状态 | `$LOUSHANG_HOME/state` | 日志、追踪和诊断输入由生成它们的服务维护 |
| 可重建缓存 | `$LOUSHANG_HOME/cache` | 清除后能够重新下载或生成 |
| 运行期资源 | `$LOUSHANG_RUNTIME_DIR/runs/<run_id>` | 每次应用运行持有独立租约，保护在用的草稿和快照 |
| 一次性文件 | `$LOUSHANG_TMPDIR` | 仅用于中间写入，持久记录不得引用这些路径 |

`LOUSHANG_HOME` 默认为 `~/.loushang`。运行时根目录优先采用显式配置，其次使用 `$XDG_RUNTIME_DIR/loushang`，最后使用系统临时目录下的用户专属目录。装配时统一解析位置并传给子组件，运行中不重复读取环境变量。实际创建和访问由资源管理方负责，清理前先确认不再有活动租约。

## 哪份记录可以作为依据

Transcript 保存会话正文及模型输入，Work 日志保存工作执行事实，Goal 记录要求版本与推进决定。本体投影保留所用来源和版本。遇到状态不一致时，先回到相应记录核对，避免用缓存或诊断日志覆盖原始数据。

## 应用配置和用户配置

部署方决定实例根目录和允许使用的功能，产品定义可配置字段和默认行为，用户与工作区设置只在允许的范围内生效。[lmux 本机受管部署](27_deployment.md) 的 Linux 配置可显式采用 `$LOUSHANG_HOME/lmux/machines/<machine>`，普通 CLI 的默认路径保持不变。

多账号部署还需要为不同账号隔离会话、设置和可写数据。上述路径描述本机布局，不足以证明不同软件账号已经隔离。集中部署时应单独确认身份与物理目录的映射。

**设计依据**　[运行时存储](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/machine-local-runtime-storage.md) · [事实分类](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/architecture-overview.md) · [配置](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/harness/product-configuration-runtime-boundary.md) · [升级兼容](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-008-workspace-upgrade-compatibility.md) · [工作留存](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/decisions/accepted/ARD-019-work-facts-and-transcript-sharing.md) · [受管布局](https://github.com/chesterlincoln/loushang/blob/5a39d82bdc32139fb13546cba4981c217fc2687a/docs/references/loushang-python/docs/internals/architecture/apphost/lmux-contract-m0.md)

---

[← Skill 与资源发现](23_skills_resources.md)　·　[目录](00_index.md)　·　[会话历史、上下文与恢复 →](25_continuity.md)
