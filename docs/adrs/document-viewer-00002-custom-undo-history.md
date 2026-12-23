---
id: ADR-document-viewer-00002
title: "编辑器撤销与重做使用自建撤销栈，而非原生 undo"
status: accepted
scope: document-viewer
applies-to: ["src/keyboard_shortcuts.js", "src/template.html"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-document-viewer-00002: 编辑器撤销与重做使用自建撤销栈，而非原生 undo

## Context and Problem Statement

编辑器需要撤销与重做。浏览器原生 undo 依赖 textarea 的编辑历史，而应用会用 `setRangeText` 等程序化方式改写内容（粘贴、替换），原生历史会丢失这些修改；另外不同 WebView 的快捷键和菜单行为不一致。需要决定是自建撤销栈，还是依赖原生 undo。

## Decision Drivers

* Correct undo after programmatic edits (paste, replace).
* Same behaviour across macOS, Windows and Linux WebViews.
* Small, testable code.

## Considered Options

* A. 自建撤销栈（推荐）
* B. 依赖浏览器原生 undo

## Decision Outcome

Chosen option: "A. 自建撤销栈（推荐）", because a custom history stack keeps undo correct for programmatic edits and behaves the same in every WebView (accepted by Vince Ding on 2026-12-23).

### Consequences

* Good, because programmatic edits are undone correctly and consistently.
* Bad, because the undo logic and its tests become our responsibility.

### Confirmation

Tested. `tests/editor_history.test.js` covers coalescing, redo, limits and reset; the browser check covered Meta+Z.

## Pros and Cons of the Options

### B. 依赖浏览器原生 undo

* Good, because it needs no custom code.
* Bad, because programmatic edits (paste and replace through `setRangeText`) are not recorded by the native history, so undo would skip or corrupt them.
* Bad, because the Edit menu and keyboard shortcuts behave differently across WebViews.

## More Information

Proposed by Claude (ddd-decide), at the request of Vince Ding, on 2026-12-23. Accepted by Vince Ding on 2026-12-23: the option "自建撤销栈（推荐）" was chosen.

## Revisit when

* Browsers reliably keep programmatic edits in the native undo history.

## Revisions

* r1, 2026-12-23, initial. Proposed by Claude; accepted by Vince Ding on 2026-12-23.
