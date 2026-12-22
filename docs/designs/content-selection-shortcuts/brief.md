# 右侧内容区支持键盘选择与剪贴板操作

状态 / Status: explore 完成；快捷键修饰键已由用户决定；实现方式留待 `ddd-decide` / explore complete; the modifier keys are decided by the user; implementation approach remains for `ddd-decide`

分支 / Branch: `feat/content-selection-shortcuts` → `explore/content-selection-shortcuts`（从已更新的 `develop` 切出，未提交）

## 问题 / Problem

用户反馈：右侧内容区处于预览状态时，鼠标选中的内容不能用 Ctrl+C 复制，Ctrl+A 也不能全选；文件处于编辑状态时，鼠标选中的内容不能用 Ctrl+C 复制，Ctrl+V 不能粘贴，Ctrl+A 也不能全选。

源码中没有发现拦截 C、V、A 的页面级快捷键处理，因此目前还不能从源码确定用户所遇问题的具体成因。需要让这些操作在右侧内容的预览与编辑状态都可用，并限定预览全选的范围为当前文档内容。

## 目标 / Goal

* 预览状态：复制鼠标选中的文档内容；全选时选中当前文档内容。
* 编辑状态：复制、粘贴和全选编辑文本。
* 按系统惯例处理修饰键：Windows/Linux 使用 Ctrl，macOS 使用 Command。此项由用户在探索阶段决定。

## 调研 / Research

| 事实 | 来源与状态 |
| --- | --- |
| Markdown 预览由 `#rendered` 普通 DOM 展示；非 Markdown 渲染预览放在带 sandbox 的 `iframe` 中 | `src/template.html`（源码确认） |
| 沙箱 iframe 目前只向父页转发 Escape 和鼠标位置，没有转发 C/A/V 快捷键 | `src/template.html`（源码确认） |
| 编辑器是 `textarea#editor`；它的键盘处理只拦截 Ctrl/Command+S | `src/template.html`（源码确认） |
| 页面级键盘监听器处理侧栏 Ctrl/Command+B、保存 Ctrl/Command+S、Escape；没有处理 C/V/A | `src/template.html`（源码确认） |
| `user-select: none` 只用于拖动分隔条、目录行、排序表头和行号等局部元素；没有用于预览正文或编辑器 | `src/template.html`（源码确认） |
| 仓库尚无覆盖文档查看/编辑行为的 spec；现有 spec 是 `logging` 和 `settings-save` | `docs/specs/`（目录检查） |
| 项目支持 macOS、Windows、Linux；README 说明目前主要在 macOS 上验证 | `README.md`（源码确认） |
| Web `KeyboardEvent.metaKey` 表示 Meta 修饰键状态 | [MDN: `KeyboardEvent.metaKey`](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/metaKey)（官方 API 参考）；具体使用系统惯例由用户决定 |

源码检查没有复现或验证实际 GUI 中的按键行为，也不能确认不同平台的 WebView 是否存在额外拦截。尤其需要在实现阶段验证 sandbox iframe 的复制与全选行为。

## 选项 / Options

### A. 仅依赖 WebView 默认快捷键

预览和编辑区都交由 WebView 处理；这是用来确认默认行为是否足以满足目标的基线方案。

* 优点：实现简单，编辑器保留原生复制、粘贴、全选行为；剪贴板权限由系统和 WebView 管理。
* 代价：源码中没有找到 C/V/A 的页面拦截点；只依赖默认行为可能无法解决用户报告的问题。预览中的全选也可能超出当前文档内容范围，需实际验证。

### B. 为预览和编辑区实现应用级快捷键

页面显式处理预览复制/全选和编辑复制/粘贴/全选；iframe 通过消息桥接相应操作。

* 优点：行为与目标范围明确，可以覆盖 iframe。
* 代价：需要维护平台修饰键、文本选择、编辑光标与剪贴板事件；自定义粘贴可能受 WebView 剪贴板权限和用户激活策略限制，也容易与原生输入行为冲突。

### C. 编辑器保留原生行为，预览只补足缺失行为（推荐）

编辑器先保留 `textarea` 的系统快捷键，同时验证用户报告的失效问题；若原生行为仍不满足目标，必须为编辑区补上可用的定向处理。预览增加文档范围内的全选，并在确认 WebView 默认复制无法工作时加入最小补充。若 HTML iframe 确实不支持，再为其增加受限的消息桥接。

* 优点：编辑文本与剪贴板交给原生控件处理，减少自定义粘贴风险；只在预览所需范围内补行为。
* 代价：需要分别验证 Markdown、HTML iframe、可编辑 `textarea` 和只读源码视图，确保各自行为一致。

推荐方案仍是建议，待用户在 `ddd-decide` 选择。

## 待决定项 / Open decisions

| # | 决定 | 需要 ADR? | 状态 |
| --- | --- | --- | --- |
| 1 | 预览/编辑区快捷键的实现方式（A、B 或 C） | 否：单一查看器能力内、可逆的实现选择 | 待 `ddd-decide` |
| 2 | 预览全选覆盖的呈现类型：Markdown、HTML iframe，以及只读源码文本 | 否：行为范围可写入该能力 spec | 按用户“右侧内容区域处于预览状态”的描述，简报暂按全部预览呈现类型理解；`ddd-decide` 确认 |
| 3 | 修饰键：Windows/Linux 用 Ctrl，macOS 用 Command | 是：视为面向用户的快捷键接口，符合 `AGENTS.md` 规则 1 | 用户已在探索阶段选择；由 `ddd-decide` 将决定记录为 ADR，不重复询问 |

## 不做的事 / Out of scope

* 不改变文件保存快捷键 Ctrl/Command+S。
* 不改变侧栏 Ctrl/Command+B。
* 不扩展到设置表单、目录树或文件列表的全选/剪贴板行为。

## 验证计划 / Verification plan

实现阶段应逐平台验证：预览中先鼠标选中文字再复制；预览全选仅覆盖当前文档；编辑器中复制、粘贴、全选；Markdown、HTML iframe 和只读源码视图分别覆盖到。还需确认原生复制按钮与新行为不冲突。

本次 Explore 未运行 GUI 验证、构建或测试。
