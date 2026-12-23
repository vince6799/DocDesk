---
title: "文档预览与源码编辑器的选择和剪贴板操作"
owner: "@vince6799"
decisions: ["ADR-shared-00004", "ADR-document-viewer-00001", "ADR-document-viewer-00002", "ADR-document-viewer-00003", "ADR-document-viewer-00004"]
---

# 文档预览与源码编辑器的选择和剪贴板操作

## Intent

用户可以在右侧文档预览中选择并复制内容，也可以在可编辑源码框中使用键盘复制、粘贴和全选。

## Scope

In scope：

* Markdown 与 HTML/交互页渲染预览中的复制和全选。
* 可编辑源码框中的复制、粘贴和全选。
* 按 `ADR-shared-00004` 使用 Windows/Linux 的 Ctrl 与 macOS 的 Command 修饰键。

Not in scope：

* 只读源码视图中的键盘选择和剪贴板操作。
* 文件列表、目录树和设置窗口中的键盘快捷键。

## Behaviour

### 渲染预览支持复制选区和全选当前文档

在右侧显示渲染预览时，用户可以复制鼠标选中的文档文本；全选只覆盖当前预览文档内容，不选中应用工具栏或其他界面。

#### BHV-document-viewer-001: 复制渲染预览中鼠标选中的文本

- Status: active
- Given: 右侧显示 Markdown 或 HTML/交互页渲染预览，且用户用鼠标选中其中一段文本
- When: 用户按下平台标准的复制快捷键
- Then: 系统剪贴板包含所选文本，预览文档内容保持不变

#### BHV-document-viewer-002: 全选当前渲染预览文档

- Status: active
- Given: 右侧显示 Markdown 或 HTML/交互页渲染预览
- When: 用户按下平台标准的全选快捷键
- Then: 当前预览文档的可选择内容被选中，应用工具栏和其他界面内容不被选中

### 可编辑源码框支持复制、粘贴和全选

在可编辑源码框中，键盘快捷键作用于源码文本，并保留编辑器现有的未保存状态处理。

#### BHV-document-viewer-003: 复制编辑器中鼠标选中的源码文本

- Status: active
- Given: 可编辑源码框中有一段由鼠标选中的文本
- When: 用户按下平台标准的复制快捷键
- Then: 系统剪贴板包含所选文本，编辑器文本保持不变

#### BHV-document-viewer-004: 在编辑器插入或替换剪贴板文本

- Status: active
- Given: 可编辑源码框中有插入点或选中文本，且系统剪贴板包含文本
- When: 用户按下平台标准的粘贴快捷键
- Then: 剪贴板文本插入到插入点，或替换选中的文本；编辑器显示未保存状态

#### BHV-document-viewer-005: 全选编辑器中的源码文本

- Status: active
- Given: 可编辑源码框中有源码文本
- When: 用户按下平台标准的全选快捷键
- Then: 编辑器中的全部源码文本被选中

#### BHV-document-viewer-006: 文本编辑时显示行号复选框

- Status: planned
- Given: 应用内有可编辑的文本文件（包括 md/html 的源码视图）显示在内容区域
- When: 用户查看内容区域顶部的行号复选框
- Then: 复选框显示在内容区域顶部；勾选时显示行号，取消勾选时隐藏；代码文件默认勾选，md/html 源码默认不勾选；在同一次应用运行中，每个文件记住自己的勾选状态；重启应用后恢复默认值

#### BHV-document-viewer-007: 编辑时在状态栏显示光标位置

- Status: planned
- Given: 可编辑源码框中有文本，光标位于其中某处
- When: 光标移动或文本变化
- Then: 状态栏显示 `[行, 列]`，行和列从 1 开始，列按光标前的字符计数

#### BHV-document-viewer-008: 可编辑源码支持撤销与重做快捷键

- Status: planned
- Given: 可编辑源码框中有未撤销的修改
- When: 用户按下平台的撤销快捷键（Windows/Linux 为 Ctrl+Z，macOS 为 Command+Z），或重做快捷键（Shift 加撤销键，Windows/Linux 另可用 Ctrl+Y）
- Then: 撤销恢复上一步的文本与选区，连续输入合并为一步，新编辑会清空重做记录

#### BHV-document-viewer-009: 普通文本文件可以编辑并保存

- Status: planned
- Given: 扩展名属于文本白名单（如 txt、log、rs）的文件在应用内打开
- When: 用户编辑内容并保存
- Then: 文件以所选编码与换行符原子写回，写回结果与编辑器内容一致

#### BHV-document-viewer-010: 配置的扩展名必须是文本文件

- Status: planned
- Given: 用户在设置或配置文件中填写索引扩展名
- When: 保存设置或读取配置
- Then: 只接受文本白名单中的扩展名（如 md、txt、json）；二进制类型（如 pdf、png、exe）被拒绝并给出提示

#### BHV-document-viewer-011: 支持常见编程语言的语法高亮

- Status: planned
- Given: 文件扩展名属于支持的语言（Go、Java、Python、JavaScript、TypeScript、Rust、C、C#、C++、Objective-C、Swift 等）
- When: 用户在源码视图或可编辑源码框中查看该文件
- Then: 代码按语言着色，行号与源码逐行对齐；不支持的扩展名按纯文本显示

## Choices

* ADR-shared-00004：Windows/Linux 使用 Ctrl，macOS 使用 Command；用户已接受此修饰键约定。
* ADR-document-viewer-00001：可编辑文本的扩展名白名单手动维护（`TEXT_EXTENSIONS`），由 Vince Ding 于 2026-12-23 接受。
* ADR-document-viewer-00002：编辑器撤销与重做使用自建撤销栈，由 Vince Ding 于 2026-12-23 接受。
* ADR-document-viewer-00003：Highlight.js 语言包按需内嵌，仅当文档包含对应代码文件时，由 Vince Ding 于 2026-12-23 接受。
* ADR-document-viewer-00004：行号复选框的状态只在应用运行期间按文件记忆，不持久化，由 Vince Ding 于 2026-12-23 接受。
* spec-level: 快捷键覆盖渲染预览（Markdown 与 HTML/交互页）和可编辑源码框，不覆盖只读源码视图；由 Vince Ding 于 2026-12-22 在 `ddd-spec` 中选择此范围。
* spec-level: 预览全选只选当前文档内容，不选应用工具栏等界面；这是用户所说“右侧内容区域全选”的范围。
* spec-level: 规格描述可观察的选择与剪贴板结果，不规定浏览器默认行为或自定义事件处理等实现方式；实现方式仅影响此 capability，可在 build 中调整。

## Acceptance

1. `BHV-document-viewer-001` 至 `BHV-document-viewer-005` 在 build 阶段各有引用其 ID 的测试，并检查对应的 Given、When 和 Then。
2. 实现后，在 Windows/Linux 上使用 Ctrl，在 macOS 上使用 Command，行为符合上述五个 behaviours。
3. 预览全选不会选中应用工具栏或其他界面内容。
