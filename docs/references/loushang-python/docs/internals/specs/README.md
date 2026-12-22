# Internal Specs

> Rust 版参考摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/specs/README.md)

## Status

Dated implementation specs.

Specs describe a particular implementation slice at the time it was designed.
They are useful for understanding why code exists, what tests were expected, and
which tradeoffs were made during an iteration.

## Reading Rule

- Use specs as historical implementation rationale.
- Prefer current code/tests for behavior.
- Prefer live architecture docs and accepted ARDs for current boundaries.
- Specs may contain old paths such as `docs/architecture/...` or historical
  method resource layouts such as `methods/**/SKILL.md`; those references are
  preserved when they describe the original implementation slice.
- Do not treat a dated spec as a migration task unless a current plan or ARD
  reactivates it.

Current live references:

- [Coding Product](../architecture/coding/README.md)
- [Harness Current Owner Map](../architecture/harness/current-owner-map.md)
- [Coding Core Data Objects](../architecture/coding/loushang-coding-core-data-objects.md)
