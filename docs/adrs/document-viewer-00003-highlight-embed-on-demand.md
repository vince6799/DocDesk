---
id: ADR-document-viewer-00003
title: "Highlight.js 语言包按需内嵌，仅当文档包含对应代码文件时才内嵌"
status: accepted
scope: document-viewer
applies-to: ["src/render.rs", "src/template.html", "assets/highlight.bundle.min.js"]
decision-makers: ["Vince Ding"]
revision: 2
superseded-by: null
---

# ADR-document-viewer-00003: Highlight.js 语言包按需内嵌，仅当文档包含对应代码文件时才内嵌

## Context and Problem Statement

Highlight.js 全量包（`assets/highlight.bundle.min.js`，1,118,798 字节）体积大。实测在一个只有 3 个小文件的目录上，生成的 `out.html` 为 1,276,751 字节，其中高亮包是主要部分。每个生成的 HTML 都会内嵌它。需要决定：全量内嵌、只内嵌常用语言的子集，还是只在文档包含对应语言时才内嵌。

## Decision Drivers

* Small generated HTML files.
* Highlighting works for every supported language.
* Follows existing patterns in the codebase.

## Considered Options

* A. 全量包内嵌（每个 HTML 约 1.1MB）
* B. 只内嵌常用语言子集
* C. 按需内嵌：文档包含对应语言的代码文件时才内嵌（推荐）

## Decision Outcome

Chosen option: "C. 按需内嵌：文档包含对应语言的代码文件时才内嵌（推荐）", because embedding only when a document contains a code file whose language needs the highlighter keeps ordinary pages small, following the existing Mermaid precedent (accepted by Vince Ding on 2026-12-23).

修订 r2：应用界面页（`app_html` 生成的页面）是例外，始终内嵌 Highlight.js。应用界面不是单个文档，没有按文档划分的快照，并且编辑器需要对任意代码文件高亮。按需内嵌的条件只适用于静态输出（`write_html` 生成的单文档页面）。Decided by Vince Ding.

### Consequences

* Good, because pages without code files stay small.
* Bad, because the embedding condition must be kept in sync with the language mapping.
* Bad, because the application page still embeds the highlighter (about 1.1MB) regardless of its content, as the exception in r2 allows.

### Confirmation

Tested for static output: `src/render/tests.rs` checks that the condition selects only code files. The application page (`app_html`) is not covered by that test; it always embeds the highlighter (r2).

## Pros and Cons of the Options

### A. 全量包内嵌（每个 HTML 约 1.1MB）

* Good, because every language works without any condition.
* Bad, because each generated HTML grows by about 1.1MB, even when it has no code files.

### B. 只内嵌常用语言子集

* Good, because the bundle is smaller.
* Bad, because a configured language outside the subset would not be highlighted, which conflicts with the goal of supporting new languages easily.

## More Information

Proposed by Claude (ddd-decide), at the request of Vince Ding, on 2026-12-23. Accepted by Vince Ding on 2026-12-23: the option "C. 按需内嵌：文档包含对应语言的代码文件时才内嵌（推荐）" was chosen.

## Revisit when

* Highlight.js is split into per-language modules that load cheaply.

## Revisions

* r1, 2026-12-23, initial. Proposed by Claude; accepted by Vince Ding on 2026-12-23.
* r2, 2026-12-23, application page (`app_html`) is an exception: the highlighter is always embedded there. Decided by Vince Ding.
