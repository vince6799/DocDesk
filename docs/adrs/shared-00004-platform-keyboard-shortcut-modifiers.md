---
id: ADR-shared-00004
title: "内容区快捷键遵循操作系统的修饰键惯例"
status: accepted
scope: shared
applies-to: ["src/template.html"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-shared-00004: 内容区快捷键遵循操作系统的修饰键惯例

## Context and Problem Statement

右侧内容区需要支持复制、粘贴和全选快捷键。DocDesk 支持 macOS、Windows 和 Linux，用户希望这些快捷键遵循各平台习惯。探索阶段，用户选择了 Windows/Linux 使用 Ctrl、macOS 使用 Command 的映射。

快捷键属于用户可见的应用接口；不同平台若采用不一致的修饰键规则，会让相同操作难以发现，也可能与操作系统已有快捷键冲突。

## Decision Drivers

* 符合各平台用户熟悉的快捷键习惯。
* 在预览和编辑内容时提供一致、可预测的操作。
* 避免引入一套与系统惯例冲突的应用级规则。

## Considered Options

* A. Windows/Linux 使用 Ctrl，macOS 使用 Command
* B. 所有平台都只使用 Ctrl
* C. 所有平台都接受 Ctrl 和 Command

## Decision Outcome

Chosen option: "A. Windows/Linux 使用 Ctrl，macOS 使用 Command", because it follows the modifier convention users expect on each supported platform and matches the existing page-level use of `ctrlKey` and `metaKey` for application shortcuts.

具体约定：

* Windows 和 Linux：使用 Ctrl+C、Ctrl+A；编辑状态还使用 Ctrl+V。
* macOS：使用 Command+C、Command+A；编辑状态还使用 Command+V。

本 ADR 只决定修饰键映射，不决定快捷键覆盖的预览内容类型、全选范围或剪贴板实现方式；这些留给 `document-viewer` spec。

### Consequences

* Good, because shortcuts follow the user's operating system convention.
* Good, because the existing page already distinguishes Control and Meta modifiers for its own shortcuts.
* Bad, because the physical key combination differs across platforms, so cross-platform instructions must name both conventions.

### Confirmation

Not checked. The mapping was selected by the user during explore; GUI verification on macOS, Windows and Linux remains for the spec/build steps.

## Pros and Cons of the Options

### B. 所有平台都只使用 Ctrl

* Good, because help text and user instructions can show one modifier across platforms.
* Bad, because macOS users expect Command for common editing operations; Ctrl-only behavior would depart from the platform convention selected by the user.

### C. 所有平台都接受 Ctrl 和 Command

* Good, because users switching between platforms can try either modifier.
* Bad, because duplicate bindings can conflict with platform or application shortcuts and make the supported convention less clear.

## More Information

* Proposed by Codex based on the cross-platform choice identified during explore.
* The user, Vince Ding (`@vince6799`), selected option A during `ddd-explore` and accepted this ADR unchanged on 2026-12-22.
* The distinction between this user-facing shortcut contract and spec-level selection/clipboard behavior was added by Codex and accepted by the user with the ADR text.

## Revisit when

* DocDesk changes its supported desktop platforms or adopts a different application-wide shortcut convention.

## Revisions

* r1, 2026-12-22, initial. Proposed by Codex; accepted by Vince Ding on 2026-12-22.
