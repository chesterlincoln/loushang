# Loushang-AI Model Design Note

> Python 版设计摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/architecture/ai/loushang-ai-model-catalog-design-v1.md)

## 当前结论

`loushang.ai` 的模型子包当前只保留三层：

- `model/domain.py`
- `model/registry.py`
- `model/loader.py`

`models.json` 是底层事实源，直接表达：

- provider
- endpoint
- model

以及配套值对象：

- auth
- capabilities
- support
- compat
- defaults
- pricing

## 当前职责分工

- `domain.py`
  - 定义 `Provider`、`Endpoint`、`Model` 及配套值对象
- `registry.py`
  - 提供运行时查询容器 `ModelRegistry`
- `loader.py`
  - 从内置 `models.json` 或显式文件/目录路径装载 registry

## 当前原则

- 不再引入额外的中间模型层
- 不再把模型结构拆成全局规格表与绑定表
- 不再把 capability 解释逻辑做成独立 resolver 主轴
- 以当前 `models.json` 和 `src/loushang/ai/model/` 代码为准
