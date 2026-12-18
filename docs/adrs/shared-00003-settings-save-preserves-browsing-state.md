---
id: ADR-shared-00003
title: "保存设置后保留正在浏览的文档状态：页面内刷新优先，必须重载时先保存再恢复状态"
status: accepted
scope: shared
applies-to: ["src/bin/docdesk-ui.rs", "src/template.html"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-shared-00003: 保存设置后保留正在浏览的文档状态：页面内刷新优先，必须重载时先保存再恢复状态

## Context and Problem Statement

用户在主窗口浏览文档时保存设置，正在浏览的文档状态（当前文件、视图模式、滚动位置）会丢失。
源码显示（from source）：保存设置会发送配置变更命令，监听线程随后无条件调用 `send_reload`，主窗口整页重新加载 `/app`；页面状态保存在 JavaScript 内存中，重载后全部丢失。
页面已有不重载的刷新接口（`window.__docDeskRefreshIndexedData`，由 `UserEvent::IndexChanged` 触发），它会保留当前文件与滚动位置。

问题：保存设置后，如何既让新设置生效，又保留用户正在浏览的文档状态？
（需要决定的是整页重载是否仍是默认做法，以及重载时如何保留状态。）

## Decision Drivers

* 保存设置后用户应仍停留在原来的文档上。
* 设置必须立即生效；语言与主题改变后页面需要以新语言、新主题重新渲染。
* 实现应尽量复用已有的页面内刷新接口，减少新的状态持久化逻辑。
* 不依赖 `localStorage` 之类的新存储来保存未保存编辑。

## Considered Options

* 方案 A+B：不影响页面输出的设置用页面内刷新；影响页面输出的设置仍整页重载，但重载前保存状态、重载后恢复状态
* 方案 A：所有设置都改用页面内刷新，不再整页重载。
* 方案 B：所有设置都整页重载，并在重载前后保存、恢复浏览状态。
* 方案 C：保持现状，整页重载，不保留状态。

## Decision Outcome

Chosen option: "方案 A+B：不影响页面输出的设置用页面内刷新；影响页面输出的设置仍整页重载，但重载前保存状态、重载后恢复状态", because 它只在必要时重载，多数设置保存不丢失状态；语言与主题等确实需要重新渲染的设置仍能正确生效。页面内刷新复用已有接口，减少新增的状态持久化逻辑。

具体约定：

* 哪些设置影响页面输出，由 spec 逐项列出（spec-level，不在本 ADR 中）。
* 页面内刷新保留当前文件、编辑内容与滚动位置，是已有接口的行为，不新增。
* 需要整页重载的设置：重载前保存当前浏览状态，重载后恢复；未保存编辑的处理由 spec 决定（spec-level）。

### Consequences

* Good, because 多数设置保存后用户仍停留在原来的文档上，不再闪烁。
* Good, because 复用已有的页面内刷新接口。
* Bad, because 需要维护两条路径：页面内刷新与整页重载 + 状态恢复，测试面更大。
* Bad, because 哪些设置影响页面输出需要持续维护；分类错误时可能显示过期内容。

### Confirmation

Not checked yet。计划在 spec 与 build 阶段验证：保存不影响页面输出的设置后，当前文件与滚动位置保持不变；保存语言或主题后，页面以新设置渲染且恢复原来的文件。

## Pros and Cons of the Options

### 方案 A：所有设置都改用页面内刷新，不再整页重载。

* Good, because 实现最简单，不需要任何重载与恢复逻辑。
* Bad, because 语言与主题等需要重新渲染 `/app` 页面的设置，无法仅靠页面内刷新完整生效。

### 方案 B：所有设置都整页重载，并在重载前后保存、恢复浏览状态。

* Good, because 对所有设置都一致，分类不会出错。
* Bad, because 每次保存都重载，会闪烁。
* Bad, because 每次保存都需要持久化与恢复浏览状态，包括文件路径、模式与滚动位置，范围更大。

### 方案 C：保持现状，整页重载，不保留状态。

* Good, because 不需要改动。
* Bad, because 保存设置后用户丢失正在浏览的文档，这是要修复的缺陷。

## More Information

* 提出者：Claude Haiku 5.5（代理），在 `/ddd-explore` 中给出三种方案并推荐 A+B 组合（见简报 `docs/designs/settings-save-state-loss/brief.md`）。
* 用户决定：用户在探索阶段选择「A+B 组合（推荐）」。这是选择方案，尚未接受本 ADR 的文本。
* 由代理增加、用户未明确要求的部分：方案 C 的描述与 Confirmation 的验证方式。
* 未决定、留给 spec 的部分：哪些设置影响页面输出；未保存编辑的提示细节（用户已决定「先提示，与切换文件一致」，见简报）；全文视图同步；托盘可见性（用户已决定只在独立全文视图时隐藏）。这些都是 spec-level，不写成 ADR。
* 决定人：Vince Ding，于 2026-12-18 接受方案 A+B（原样，未修改）。

## Revisit when

* 页面输出的设置数量增加，分类维护成本超过整页重载的代价。
* 页面内刷新接口无法覆盖新的页面状态。

## Revisions

* r1, 2026-12-18, initial. Proposed by Claude Haiku 5.5 (agent); option A+B chosen by Vince Ding in explore; accepted by Vince Ding on 2026-12-18.
