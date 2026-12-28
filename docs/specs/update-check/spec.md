---
title: "更新检查"
owner: "@vince6799"
decisions: ["ADR-update-check-00001", "ADR-shared-00006"]
---

# 更新检查

## Intent

应用自动获知 GitHub 上最新的稳定版本，并在有新版本时提供打开发布页的入口，同时不被 GitHub 的 API 限流影响，也不需要用户配置凭证。

## Scope

In scope：

* 图形应用启动时与之后每 24 小时的自动检查、用户手动触发的强制检查。
* 检查结果的缓存与复用、发布页归属校验、检查失败的日志记录。

Not in scope：

* 自动下载或安装更新：应用只提供打开下载页的入口，见 `## Choices`。
* `docdesk-cli` 生成的静态页面：不包含更新检查。
* 更新提示的托盘菜单与窗口布局：属于界面行为，此处只约定检查结果本身。

## Behaviour

### 更新检查通过 releases/latest 重定向端点完成，不受 GitHub REST API 限流影响

检查请求 `github.com/vince6799/DocGrove/releases/latest`，不跟随重定向，从 `Location` 响应头解析最新版本与发布页地址（ADR-update-check-00001）。

#### BHV-update-check-001: 启动时经重定向端点检查更新

- Status: planned
- Given: 图形应用启动，且缓存中没有 24 小时内的检查结果
- When: 启动时的更新检查执行
- Then: 请求发往 `github.com/vince6799/DocGrove/releases/latest`（返回 302），最新版本与发布页地址从 `Location` 解析；期间不请求 `api.github.com`

#### BHV-update-check-002: 24 小时内的检查结果被复用

- Status: active
- Given: 缓存记录的上次检查时间距现在不足 24 小时
- When: 非强制的检查被触发
- Then: 不发起网络请求，返回缓存中的检查结果

#### BHV-update-check-003: 强制检查绕过 24 小时节流

- Status: active
- Given: 用户从托盘菜单触发检查更新
- When: 强制检查执行
- Then: 即使缓存中已有 24 小时内的结果，也重新发起网络请求并刷新缓存

### 只提示高于当前版本的稳定版本，发布页必须归属本仓库

解析出的版本为 pre-release 时按"已是最新"处理；发布页地址不指向本仓库的 `releases/tag/` 路径时结果被拒绝（ADR-update-check-00001 中的归属校验沿用既有实现）。

#### BHV-update-check-004: 高于当前版本的稳定版被提示

- Status: planned
- Given: 解析出的最新版本（如 0.2.0）高于当前版本（如 0.1.17），且不是 pre-release
- When: 检查完成
- Then: 结果为"有更新"，包含版本号与形如 `releases/tag/v0.2.0` 且属于 `vince6799/DocGrove` 仓库的发布页地址

#### BHV-update-check-005: 当前或更低版本不提示

- Status: active
- Given: 解析出的最新版本不高于当前版本
- When: 检查完成
- Then: 结果为"已是最新"，不出现更新提示

#### BHV-update-check-006: pre-release 版本被忽略

- Status: active
- Given: 从 `Location` 解析出的 tag 带预发布后缀（如 `v1.0.0-rc.1`）
- When: 检查运行
- Then: 检查以错误结束并记录忽略原因；不显示更新提示

#### BHV-update-check-007: 归属校验拒绝非本仓库发布页

- Status: planned
- Given: 解析得到的发布页地址不指向 `github.com/vince6799/DocGrove/releases/tag/`
- When: 检查运行
- Then: 该结果被拒绝并记录日志，不提示更新

### 检查失败只记录日志，不影响应用其他功能

网络不可用、端点返回非 302、`Location` 缺失或无法解析时，检查失败；失败日志包含失败阶段、详情与限流相关响应头。

#### BHV-update-check-008: 检查失败被记录且不影响应用

- Status: active
- Given: 网络不可用、端点返回非 302，或 `Location` 无法解析
- When: 检查失败
- Then: 日志记录失败阶段与详情（含限流相关响应头）；不显示更新提示，应用其余功能不受影响

## Choices

* ADR-update-check-00001：更新检查经 `releases/latest` 重定向端点解析最新版本，不经 GitHub REST API；Vince Ding 于 2026-12-23 接受。
* ADR-shared-00006：仓库名由 DocDesk 改为 DocGrove，更新检查地址与发布页归属校验改为 `vince6799/DocGrove`；Vince Ding 于 2026-12-28 接受。
* spec-level: 应用不自动下载或安装更新，只在检查结果中提供打开下载页的入口；README 与既往版本已向用户承诺这一点，检查能力不包含安装行为。
* spec-level: 自动检查间隔固定为 24 小时，不做成可配置项；与 README 已有承诺一致，若将来需要可配置再立决策。
* spec-level: 失败时不做自动重试；下一次启动或 24 小时后的自动检查、以及手动强制检查已覆盖重试场景，额外重试会增加共享网络下的请求压力。

## Acceptance

1. 每条 `planned` behaviour 在 build 步骤由引用其 BHV ID 的测试覆盖对应的 Given、When 和 Then。
2. `BHV-update-check-001` 另有一次对真实端点的在线验证：`releases/latest` 返回 302，`Location` 指向当前最新 tag。
