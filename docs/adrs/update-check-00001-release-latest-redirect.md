---
id: ADR-update-check-00001
title: "更新检查通过 releases/latest 重定向解析最新版本，不经 GitHub REST API"
status: accepted
scope: update-check
applies-to: ["src/update.rs"]
decision-makers: ["Vince Ding"]
revision: 1
superseded-by: null
---

# ADR-update-check-00001: 更新检查通过 releases/latest 重定向解析最新版本，不经 GitHub REST API

## Context and Problem Statement

DocDesk 在启动时和之后每 24 小时检查是否有新版本。检查此前使用未认证的 GitHub REST API（`api.github.com/repos/vince6799/DocDesk/releases/latest`），该端点对每 IP 限制 60 次请求/小时；在共享或 NAT 网络下会返回 403，导致更新检查失败（issue #35）。检查只需要最新版本号与发布页地址，应用不会自动下载或安装更新。

## Decision Drivers

* 在共享/NAT 网络下可靠工作，不被每 IP 60 次/小时的限流阻断。
* 只需要版本号与发布页 URL，不需要 changelog、校验和等完整元数据。
* 不要求改动发布流水线，也不要求用户配置凭证（token）。

## Considered Options

* A. 请求 `github.com/vince6799/DocDesk/releases/latest`，不跟随重定向，从 `Location` 响应头解出版本与发布页
* B. 继续使用 REST API，配合 ETag 缓存让 304 响应不计入配额
* C. 发布流水线上传静态 `latest.json`，客户端从 Releases CDN 拉取

## Decision Outcome

Chosen option: "A. 请求 `github.com/vince6799/DocDesk/releases/latest`，不跟随重定向，从 `Location` 响应头解出版本与发布页", because 该端点不受 REST API 限流约束，响应只依赖 302 语义，且无需发布侧或用户侧的任何额外配置；客户端只解析 `Location`（绝对地址与相对路径均可），并沿用既有的发布页归属校验。

### Consequences

* Good, because 更新检查不再消耗 REST API 配额，共享网络下不会因 403 失败。
* Good, because 发布流水线与用户配置完全不需要改动。
* Bad, because 拿不到 changelog、校验和等元数据；当前界面不使用它们，将来需要时重新评估。
* Bad, because 依赖 GitHub 页面 302 重定向行为的稳定性；解析层已同时处理绝对与相对 `Location`。

### Confirmation

Review。`src/update.rs` 的单元测试覆盖 `Location` 解析（绝对/相对地址、非本仓库地址、非 tag 路径均被拒绝）；对真实端点的在线验证由维护者执行。无 validator 规则强制。

## Pros and Cons of the Options

### B. 继续使用 REST API，配合 ETag 缓存让 304 响应不计入配额

* Good, because 能拿到完整的 release 元数据（changelog、assets），实现只改一处端点。
* Bad, because 每小时 60 次/IP 的硬上限仍在：ETag 只让 304 响应不计费，403 在共享网络下仍会出现，无法根治 issue #35。

### C. 发布流水线上传静态 `latest.json`，客户端从 Releases CDN 拉取

* Good, because 元数据完全自控，可携带校验和，且 CDN 无 API 限流。
* Bad, because 需要改动发布流水线并为每次发布生成额外资产；在只需要版本号与发布页 URL 的现状下是过度的维护成本。

## More Information

* 由 zhipu/glm-5.3-flash agent 依据 Vince Ding 处理 issue #35 的指示起草；方案 A 即 issue 中列出的"zero-cost, simplest"选项，对应实现已在 pull request #66 提交并在线验证。
* Vince Ding (`@vince6799`) 于 2026-12-23 合并 pull request #67，接受本 ADR。

## Revisit when

* GitHub 改变 `releases/latest` 的重定向语义，或更新提示需要 changelog、校验和等完整元数据（届时重新考虑选项 C）。

## Revisions

* r1, 2026-12-23, initial. Proposed by zhipu/glm-5.3-flash agent; accepted by Vince Ding on 2026-12-23.
