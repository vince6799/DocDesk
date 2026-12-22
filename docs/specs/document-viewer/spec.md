---
title: "文档预览与源码编辑器的选择和剪贴板操作"
owner: "@vince6799"
decisions: ["ADR-shared-00004"]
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

- Status: planned
- Given: 右侧显示 Markdown 或 HTML/交互页渲染预览，且用户用鼠标选中其中一段文本
- When: 用户按下平台标准的复制快捷键
- Then: 系统剪贴板包含所选文本，预览文档内容保持不变

#### BHV-document-viewer-002: 全选当前渲染预览文档

- Status: planned
- Given: 右侧显示 Markdown 或 HTML/交互页渲染预览
- When: 用户按下平台标准的全选快捷键
- Then: 当前预览文档的可选择内容被选中，应用工具栏和其他界面内容不被选中

### 可编辑源码框支持复制、粘贴和全选

在可编辑源码框中，键盘快捷键作用于源码文本，并保留编辑器现有的未保存状态处理。

#### BHV-document-viewer-003: 复制编辑器中鼠标选中的源码文本

- Status: planned
- Given: 可编辑源码框中有一段由鼠标选中的文本
- When: 用户按下平台标准的复制快捷键
- Then: 系统剪贴板包含所选文本，编辑器文本保持不变

#### BHV-document-viewer-004: 在编辑器插入或替换剪贴板文本

- Status: planned
- Given: 可编辑源码框中有插入点或选中文本，且系统剪贴板包含文本
- When: 用户按下平台标准的粘贴快捷键
- Then: 剪贴板文本插入到插入点，或替换选中的文本；编辑器显示未保存状态

#### BHV-document-viewer-005: 全选编辑器中的源码文本

- Status: planned
- Given: 可编辑源码框中有源码文本
- When: 用户按下平台标准的全选快捷键
- Then: 编辑器中的全部源码文本被选中

## Choices

* ADR-shared-00004：Windows/Linux 使用 Ctrl，macOS 使用 Command；用户已接受此修饰键约定。
* spec-level: 快捷键覆盖渲染预览（Markdown 与 HTML/交互页）和可编辑源码框，不覆盖只读源码视图；由 Vince Ding 于 2026-12-22 在 `ddd-spec` 中选择此范围。
* spec-level: 预览全选只选当前文档内容，不选应用工具栏等界面；这是用户所说“右侧内容区域全选”的范围。
* spec-level: 规格描述可观察的选择与剪贴板结果，不规定浏览器默认行为或自定义事件处理等实现方式；实现方式仅影响此 capability，可在 build 中调整。

## Acceptance

1. `BHV-document-viewer-001` 至 `BHV-document-viewer-005` 在 build 阶段各有引用其 ID 的测试，并检查对应的 Given、When 和 Then。
2. 实现后，在 Windows/Linux 上使用 Ctrl，在 macOS 上使用 Command，行为符合上述五个 behaviours。
3. 预览全选不会选中应用工具栏或其他界面内容。
