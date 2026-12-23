---
id: ADR-document-viewer-00001
title: "扩展名白名单手动维护，不从 Highlight.js 别名生成"
status: accepted
scope: document-viewer
applies-to: ["src/config.rs", "src/save.rs"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-document-viewer-00001: 扩展名白名单手动维护，不从 Highlight.js 别名生成

## Context and Problem Statement

可编辑源码现在覆盖所有文本文件（`src/config.rs` 的 `TEXT_EXTENSIONS`，共 43 个扩展名，手动维护），保存端与设置页的扩展名校验都依赖这份列表。新语言需要新扩展名时，有两种做法：继续手动加入列表，或从 Highlight.js 的语言别名自动生成。两者影响的是"只允许文本类型"这一安全边界，必须由用户决定。

## Decision Drivers

* Text-only boundary for writes and configuration.
* New languages are easy to add without code changes.
* Predictable behaviour for users.

## Considered Options

* A. 手动维护 TEXT_EXTENSIONS（推荐）
* B. 从 Highlight.js 别名自动生成白名单

## Decision Outcome

Chosen option: "A. 手动维护 TEXT_EXTENSIONS（推荐）", because the list stays manual and reviewed, so text-only editing and saving keep a fixed, auditable boundary; a new language needs one reviewed line in `TEXT_EXTENSIONS` (accepted by Vince Ding on 2026-12-23).

### Consequences

* Good, because the text-only boundary is explicit and reviewed.
* Bad, because each new language needs one reviewed line in `TEXT_EXTENSIONS`.

### Confirmation

Not checked. A test asserts that the list is accepted by settings and that non-text extensions are rejected (`normalize_extensions`).

## Pros and Cons of the Options

### B. 从 Highlight.js 别名自动生成白名单

* Good, because a new language works after the highlighter supports it, with no list to edit.
* Bad, because aliases are not all text file extensions; the boundary would depend on a third-party alias table that can change with upgrades.
* Bad, because the write-allowed set would silently change on every highlight.js upgrade.

## More Information

Proposed by Claude (ddd-decide), at the request of Vince Ding, on 2026-12-23. Accepted by Vince Ding on 2026-12-23: the option "手动维护 TEXT_EXTENSIONS" was chosen.

## Revisit when

* The project wants to accept any extension Highlight.js recognises.
* Highlight.js publishes a maintained list of text-only extensions.

## Revisions

* r1, 2026-12-23, initial. Proposed by Claude; accepted by Vince Ding on 2026-12-23.
