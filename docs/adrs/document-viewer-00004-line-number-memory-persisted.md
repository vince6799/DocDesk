---
id: ADR-document-viewer-00004
title: "行号复选框状态用 localStorage 持久化，按文件路径保存"
status: accepted
scope: document-viewer
applies-to: ["src/template.html"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-document-viewer-00004: 行号复选框状态用 localStorage 持久化，按文件路径保存

## Context and Problem Statement

行号复选框的状态要按文件记忆。目前只保存在页面的内存变量中，重新打开应用后丢失。应用已有先例：文件列表的视图与隐藏状态用 `localStorage` 保存（`doc-reader-list-view`、`doc-reader-list-hidden`）。需要决定是否持久化。

## Decision Drivers

* Per-file state survives reopening the application.
* Consistent with existing UI preferences.

## Considered Options

* A. 会话内存（当前实现，重启后丢失）
* B. 用 localStorage 持久化

## Decision Outcome

Chosen option: "A. 会话内存（当前实现，重启后丢失）", because the user chose to keep the state in memory for the current session only; nothing is written to storage, and the state is reset on restart.

### Consequences

* Good, because no storage keys are written and nothing needs cleanup.
* Bad, because the checkbox state is lost when the application restarts.

### Confirmation

Not checked. The current implementation keeps the state in a page-level map (`lineNumberPrefs`); a browser check confirms it is remembered while the page stays open.

## Pros and Cons of the Options

### B. 用 localStorage 持久化

* Good, because the choice survives restarts, consistent with the file list preferences.
* Bad, because stored keys accumulate for every file opened; they need a cleanup or limit.

### A. 会话内存（当前实现，重启后丢失）

* Good, because it needs no storage and no migration.
* Bad, because the state is lost on every restart, so users must reset the checkbox each time.

## More Information

Proposed by Claude (ddd-decide), at the request of Vince Ding, on 2026-12-23. Accepted by Vince Ding on 2026-12-23: the option "A. 会话内存（当前实现，重启后丢失）" was chosen.

## Revisit when

* Users rarely change the checkbox, making the storage cost not worth it.

## Revisions

* r1, 2026-12-23, initial. Proposed by Claude; accepted by Vince Ding on 2026-12-23.
