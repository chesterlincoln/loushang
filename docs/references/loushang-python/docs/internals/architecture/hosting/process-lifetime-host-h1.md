# H1 · 进程生命周期管理

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/hosting/process-lifetime-host-h1.md) · [译前摘编](https://github.com/chesterlincoln/loushang/blob/56a962d392b1cec9377d11419e1b65ee030e8490/docs/references/loushang-python/docs/internals/architecture/hosting/process-lifetime-host-h1.md)（机器辅助翻译）

## 用途与交付边界

H1 将 `HOST-CMP-PROCESS` 作为私有和假背负的进程生命周期负责方执行。它独立于操作系统创建细节来证明职责归属和并发。实现为 `_process_host.py`；其要求的平台扩展接口为 `_process_backend.py`。`loushang.hosting` 导出也没有，因此 H1 没有为 H0 公共接口添加未经证实的后端 SPI 或建造承诺。

H1 不迁移 Current Harness 进程负责方，添加一个 Harness 适配器或选择一个真正的平台后端。它不执行 H3 继承的端点或 H4 子项会话。PID 值，原生句柄，产物，保留物，后端注册仍然不在公共契约中。

## 职责归属事务

一个起始部分有一个任务负责的预留，如下：

```text
capacity -> preparation -> verify -> spawn/attach -> publication
```

能力涵盖待决保留和公布的租约两种情况。在调用调用方准备之前，保留该词。返回的准备租约变为 Hosting 负责，供给准确的请求，在最后的安全点进行验证，并在进程安顿下来或开始回滚后完全关闭一次。

私有创建子进程契约必须在取消点之前同步将新创建的进程附加到保留上。一个成功的开始只在宿主仍然开放且子项尚未退出后才会发布一个不透明进程租约。失败，早期的退出，宿主关闭的栅栏或取消在宣传前不发表任何内容并执行自有的回滚。

## 进程租约状态和趋同

自然退出有一个后端等待负责方。它存储一个不可变生 `ProcessExit`，将 `wait` 和终止观察者全部从这个结果中唤醒，应要求排出绑定的 stderr 尾巴，关闭后端拥有的流程手柄，关闭准备租约，然后只返回主机容量。

明确关闭和终止每架操作层面共用一架任务。并发调用方观察到任务；已取消的调用方通过屏蔽延迟到负责方任务结算。一个失败的负责方任务没有像清理成功一样被缓存：准确的租约仍然被注册，后来的关闭开始一个新的重试事务，只为未解决的负责方。清理如下：

```text
terminate -> bounded grace -> kill -> reap -> close handles
```

stdin 关闭前要求树终止，所以一个被屏蔽的写入方不能隔离标记控制路径；stdin 关闭仍然在受限的恩典等待之前。stdin 中的失败在关闭，终止，终止，收获，stderr 排水，句柄关闭或准备关闭被记录在一个有类型的私有集合中，不会跳过一个后期可达到的步骤。失败观测结果只包含稳定的公共类别，从不包含异常消息或后端载荷。树职责归属有一个单独的已结算的批次，无法从最终确定器完成或成功句柄闭合中推断出来。进程句柄和准备清理的标记只有在成功后才能确定；加入的准备不在树收尾之前发布。宿主不关闭其后端，也不输入已关闭的状态，而已公布的租约或回滚保留仍然拥有这种债务。

## 固定边界

不可变宿主限制：

- 待定加实时进程；
- 每个 stdout/stderr 读写；stdin 写写；
- 保留的 stderr 后缀；
- 优雅的终止等待；与
- 退出 stderr 排水时间过后。

clock/timeout 操作是私有的扩展接口，允许确定性超时测试没有真正的进程或墙钟延迟。后端进程树木和杀后收获保障是 H2 必须证明的平台义务；H1 并没有伪装出一个未经证实的真实现在假的背后。

## 观测结果

观测结果使用带有 `process`，确定性不透明负责方 IDs 组件的 H0 闭合模式，选取的边框后端 ID，生命周期状态转换以及可选的稳定失败类。沉异常与状态机分离。H1 记录无 argv，cwd，环境，字节内容，PID，句柄，安全声明，Worker 健康或 Product 意义。
