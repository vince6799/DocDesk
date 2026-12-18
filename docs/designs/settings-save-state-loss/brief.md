# 保存设置时正在浏览的文档状态会丢失 / Saving settings loses the document being browsed

状态 / Status: explore 草案，待用户决定 / draft, open decisions pending
分支 / Branch: `explore/settings-save-state-loss`（从 `main` 切出 / cut from `main`）
类型 / Type: bug

## 问题 / Problem

在主窗口浏览某个文档时，打开设置并保存，正在浏览的文档状态会丢失：当前文件、视图模式、滚动位置都回到初始页面。
If a document is open in the main window and the user saves settings, the browsing state is lost: the current file, view mode and scroll position return to the initial page.

## 目标 / Goal

保存设置后，用户仍停留在原来的文档上，且未保存的编辑内容不会被静默丢弃。
After saving settings the user stays on the same document, and unsaved edits are not silently discarded.

## 调研 / Research

以下事实来自读取源码，未在 GUI 中复现（from source, not reproduced in the GUI）。

| 事实 / Fact | 来源 / Source |
| --- | --- |
| 保存设置时 `save_settings` 总是发送配置变更命令 | `src/bin/docdesk-ui.rs` 约 1774 行 `WatcherCommand::Config` |
| 监听线程处理配置变更后，无论索引范围是否变化，都调用 `send_reload` | `src/bin/docdesk-ui.rs` 约 1405–1464 行（`send_reload` 在两个分支之后） |
| `send_reload` 发送 `UserEvent::Reload(APP_PAGE_URL)` | `src/bin/docdesk-ui.rs` 约 850 行 |
| `UserEvent::Reload` 的处理调用 `self.webview.load_url(&url)`，即整页重新加载 | `src/bin/docdesk-ui.rs` 约 2115 行 |
| 页面的 `/app` 响应由 `render::app_html(&cfg, …)` 生成，页面内容依赖配置（语言、主题、索引根等） | `src/bin/docdesk-ui.rs` `get_response`，约 455–480 行 |
| 页面已有刷新接口 `window.__docDeskRefreshIndexedData`，由 `UserEvent::IndexChanged` 触发，保留 `state.file`、`edit` 与滚动位置（审查确认）| `src/template.html` 约 2085–2132 行；`src/bin/docdesk-ui.rs` 约 1971、2114 行 |
| 浏览状态保存在页面的 JavaScript 内存中（如 `state.file`、`state.mode`、`edit`），重新加载后丢失 | `src/template.html`（`state.file`、`edit.text`） |
| 页面已有「另存/放弃」确认对话框（`save-ask`），用于切换文件时的未保存编辑；设置保存的整页重新加载不经过该对话框 | `src/template.html`、`src/bin/docdesk-ui.rs` 约 2318 行的测试脚本引用 `save-ask` |

推断（inferred）/ 未验证 / unverified:

* fullview（全文视图）是独立的 WebView。`UserEvent::Reload` 只作用于主窗口（`self.webview`），因此语言或主题变化后，全文视图会继续显示旧内容。这是独立于状态丢失的另一个缺口（审查确认）。
* 未保存的编辑文本（`edit.text`）在整页重新加载时会丢失，可能比浏览位置更严重。需要在 GUI 中复现确认。
* 语言和主题的变化需要重新渲染页面，整页重新加载可能是必要的；索引根或间隔的变化可能不需要。这需要逐项核对 `render::app_html` 的输入。

## 选项 / Options

### 方案 A：只在必要时重新加载，其余改为页面内刷新（推荐）
Only reload when the page output depends on the changed setting; otherwise refresh the page in place.

* 优点 / Pros：多数设置保存不再丢失状态；不依赖页面状态的保存与恢复逻辑。
* 代价 / Cost：需要区分哪些设置影响页面输出。页面内刷新接口已存在（`window.__docDeskRefreshIndexedData` 与 `UserEvent::IndexChanged`，审查确认），会保留当前文件、编辑内容与滚动位置，可直接复用，代价较小。
* 风险 / Risk：分类错误时，个别设置可能显示过期内容。

### 方案 B：保持整页重新加载，但在重新加载前保存、加载后恢复状态
Keep the full reload, but save the browsing state before it and restore it after.

* 优点 / Pros：改动范围集中在重新加载前后；对所有设置都有效。
* 代价 / Cost：需要把状态（路径、模式、滚动位置）持久化到存储，并在页面加载后恢复；页面会闪烁。
* 风险 / Risk：未保存的编辑文本也要持久化，这涉及数据安全；恢复失败时用户看到的是错误状态。

### 方案 C：保存设置前检查未保存的编辑
Check for unsaved edits before saving settings.

约束 / Constraint：保存设置发生在设置窗口，而未保存的编辑在主窗口的 JavaScript 中。Rust 端要查询是否有未保存编辑，需要异步回调（如 `evaluate_script_with_callback`），不能同步判断。

* 优点 / Pros：与现有的「另存/放弃」对话框一致；能防止未保存编辑丢失。
* 代价 / Cost：只解决编辑内容丢失，不解决浏览位置丢失；需要和 A 或 B 组合。

推荐 / Recommendation：A 与 C 组合。A 解决浏览位置丢失，C 防止未保存编辑丢失；B 作为 A 无法覆盖的设置（如语言、主题）的补充。
Recommendation: combine A and C. A fixes the lost browsing position; C prevents silent loss of unsaved edits; B covers settings that must reload the page (language, theme).

## 待决定项 / Open decisions

| # | 决定 / Decision | 需要 ADR? / ADR needed? |
| --- | --- | --- |
| 1 | 采用哪种方案来保留浏览位置（A、B，或 A 加 B） | 是 / yes：改变设置保存的交互行为，对用户可见，且影响页面与配置的边界 |
| 2 | 哪些设置需要整页重新加载（需要逐项核对 `render::app_html` 的输入） | 否 / no：实现细节，可在 spec 中以 `spec-level:` 记录 |
| 3 | 未保存编辑是否在保存设置前提示（方案 C） | 否 / no：交互细节，可在 spec 中记录 |
| 4 | 是否需要在 GUI 中先复现，再进入 spec | 否 / no：验证步骤 |

## 未做的事 / Not done

* 没有在 GUI 中复现问题，只根据源码推断。
* 没有修改代码、ADR 或 spec。
* 没有核对 `render::app_html` 的全部输入，因此第 2 项未定。

## 下一步 / Next step（建议）

1. 用户决定第 1 项（方案）与第 3 项（是否提示未保存编辑）。
2. 在 GUI 中复现：打开文档、切换到编辑模式输入文字、保存设置，观察位置与编辑内容是否丢失。
3. 通过后用 `ddd-decide` 起草方案的 ADR（如第 1 项需要），再用 `ddd-spec` 写行为。

## 用户决定 / Decisions by the user

1. 保留浏览位置：采用 A+B 组合（决定人：用户，选择「A+B 组合（推荐）」）。
   * A：不影响页面输出的设置改用页面内刷新（复用 `__docDeskRefreshIndexedData` / `IndexChanged`）。
   * B：语言、主题等必须重新渲染页面的设置仍整页重载，但重载前保存、重载后恢复浏览状态。
2. 未保存编辑：保存设置前先提示，与切换文件的行为一致（决定人：用户，选择「先提示，与切换文件一致（推荐）」）。
   * 约束：需要异步回调（见上文）。
3. 全文视图（fullview）：纳入本次修复（决定人：用户）。保存设置后同步刷新全文视图，使其与主窗口一致。

## 新增范围：托盘图标可见性 / Added scope: tray icon visibility

用户提出（决定人：用户）：内容区域全屏时隐藏托盘图标；只有程序在后台运行，或窗口为正常状态（非内容区域全屏）时才显示托盘图标。

* 现状（from source）：托盘图标在 `ensure_tray` 中创建（`src/bin/docdesk-ui.rs` 约 1850 行起），代码中没有根据全屏状态调用 `set_visible`。因此，内容区域全屏时托盘图标仍然可见。
* 实现所需（inferred）：`tray_icon` 提供 `set_visible`；需要在打开、关闭全文视图（`open_fullview` / `close_fullview`）以及页面内内容区模式切换时，更新托盘可见性。页面内模式通过 JavaScript 切换（`window.__contentFs`），Rust 端如何得知状态需要核实。
* 待确认的解释 / To confirm: 「正常窗口」是指主窗口不处于内容区域全屏；主窗口后台运行（隐藏）时托盘显示。

## 待决定项（更新）/ Open decisions (updated)

| # | 决定 / Decision | 需要 ADR? / ADR needed? |
| --- | --- | --- |
| 1 | 保留浏览位置的方案 | 是 / yes（已选 A+B，待写 ADR：改变设置保存的交互行为）|
| 2 | 哪些设置需要整页重新加载（逐项核对 `render::app_html` 的输入）| 否 / no |
| 3 | 未保存编辑提示的交互细节 | 否 / no |
| 4 | 托盘可见性规则：页面内内容区模式是否算内容区域全屏 | 否 / no（spec 层，但需要用户确认）|
| 5 | 托盘可见性的状态如何从页面传到 Rust 端 | 否 / no（实现细节，需先核实）|

## 托盘可见性的决定（追加）/ Tray visibility decision (added)

* 决定人：用户。只在打开独立的全文视图窗口时隐藏托盘图标；主窗口内的内容区模式不影响托盘（用户选择「只隐藏独立全文视图」）。
* 因此第 4 项已定；第 5 项的状态传递问题不再存在，因为独立全文视图的打开与关闭都在 Rust 端（`open_fullview` / `close_fullview`）。
* 需要核实的剩余点：托盘在全文视图关闭后恢复显示；托盘在后台隐藏主窗口时仍显示。
