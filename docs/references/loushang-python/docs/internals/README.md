# Internal Architecture And Design Notes

> Rust 版参考摘编 · [上游原文](https://github.com/zhnt/loushang/blob/a52b07cee19785948dbadad3b21147cef5239f7b/docs/internals/README.md)

[Public docs](../) | [English](../en/) | [中文](../zh-CN/)

This directory keeps historical and contributor-facing material that used to live at the top level of `docs/`.

## Contents

- [Architecture](./architecture/) - accepted architecture, subsystem boundaries, component notes, and design decisions.
- [Architecture Governance Profile](./architecture/governance-profile.md) - Loushang-specific architecture governance.
- [Strategy](./strategy/) - product strategy, roadmap thinking, and product surface notes.
- [Glossary](./glossary/) - terminology drafts and internal vocabulary.
- [Specs](./specs/) - iteration design specs.
- [Plans](./plans/) - implementation plans.
- [Experimental](./experimental/) - research and methodology experiments.
- [Testing](./testing/) - internal testing notes.

These documents may describe target architecture, historical design decisions, or implementation plans. For current user-facing behavior, start with the public documentation and the code/tests.

## Reading Rule

Internal docs are not all live architecture.

- `architecture/` root and accepted ARDs are the primary Loushang architecture
  sources. Its governance profile records Loushang-specific method governance.
- `architecture/drafts/` records exploratory architecture and unresolved design options.
- `specs/` records dated implementation designs; use them for rationale, not as current API truth.
- `experimental/` records research inputs and methodology experiments.

When these documents conflict, prefer current code/tests and the live architecture
docs. Historical terms such as `loushang-methods`, `methods/**`, Textual, or old
`docs/architecture/...` paths may be preserved in historical files and should not
be read as current implementation status.
