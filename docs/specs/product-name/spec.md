---
title: "产品更名为 DocGrove 后的名称、构建产物与旧数据迁移"
owner: "@vince6799"
decisions: ["ADR-shared-00006", "ADR-shared-00007"]
---

# 产品更名为 DocGrove 后的名称、构建产物与旧数据迁移

## Intent

产品对外名称统一为 DocGrove（ADR-shared-00006），更名在当前仓库原地进行（ADR-shared-00007）。已有 DocDesk 用户的设置、收藏、最近文档与配置在升级后继续可用，不因改名丢失数据。

## Scope

In scope：

* 界面、安装包、命令行产物与日志的产品名称切换为 DocGrove/docgrove。
* 数据目录与默认配置文件名的迁移与读取。
* 更新检查指向新仓库 `vince6799/DocGrove`（详细行为见 `docs/specs/update-check/spec.md`）。

Not in scope：

* 更新检查的端点、缓存与版本比较机制（沿用 update-check spec）。
* GitHub 仓库改名与旧地址重定向：运维操作，无代码行为。
* 旧版客户端在仓库改名后能否提示更新：旧版代码无法改变，作为 issue 跟踪（文本见 `.dd-dev/HANDOFF.md`）。
* 商标、域名与 App Store 重名。

## Behaviour

### 对外可见的产品名称统一为 DocGrove

所有对外可见的产品名为 DocGrove（大小写固定），不再显示 DocDesk。

#### BHV-product-name-001: 主窗口标题显示 DocGrove

- Status: planned
- Given: 图形应用启动
- When: 用户查看主窗口标题
- Then: 标题包含 `DocGrove`（有版本信息时形如 `DocGrove v<版本>`），不包含 `DocDesk`

#### BHV-product-name-002: 托盘菜单与关于文案显示 DocGrove

- Status: planned
- Given: 图形应用已启动，界面语言为任一支持的语言
- When: 用户查看托盘菜单的关于项与关于对话框的标题和描述
- Then: 文案中的产品名为 `DocGrove`（例如英文为 `About DocGrove`），不出现 `DocDesk`

#### BHV-product-name-003: macOS 应用包使用 DocGrove 名称

- Status: planned
- Given: 用打包脚本生成 macOS 应用包
- When: 用户查看应用包名称、访达显示名称与 bundle id
- Then: 应用包为 `DocGrove.app`，`CFBundleName` 与 `CFBundleDisplayName` 为 `DocGrove`，`CFBundleIdentifier` 为 `local.docgrove`，可执行文件为 `DocGrove.app/Contents/MacOS/docgrove`

#### BHV-product-name-004: 构建产物使用 docgrove 名称

- Status: planned
- Given: 从源码构建项目
- When: 构建完成
- Then: 生成的可执行文件为 `docgrove`（图形应用）与 `docgrove-cli`（命令行工具）

#### BHV-product-name-005: 命令行工具默认输出 docgrove.html

- Status: planned
- Given: 命令行工具配置了至少一个索引根目录，且未显式指定输出文件
- When: 用户运行 `docgrove-cli` 生成静态页面
- Then: 默认输出文件为第一个根目录下的 `docgrove.html`

#### BHV-product-name-006: 日志文件与默认日志目录使用新名称

- Status: planned
- Given: 应用未配置自定义日志目录
- When: 应用写入日志文件
- Then: 日志文件名为 `docgrove.log`（轮转文件为 `docgrove.log.old`）；默认日志目录在 macOS 为 `~/Library/Logs/DocGrove`，Windows 为 `%LOCALAPPDATA%\DocGrove\logs`，Linux 为 `~/.local/state/docgrove`

### 旧 DocDesk 用户的设置、收藏、最近文档与配置在升级后继续可用

#### BHV-product-name-007: 首次启动复制旧数据目录

- Status: planned
- Given: 系统用户数据目录下存在旧 `DocDesk` 目录（含设置、收藏与最近浏览数据库），且新 `DocGrove` 目录不存在
- When: 新版应用启动
- Then: 旧 `DocDesk` 目录被复制为 `DocGrove` 目录，收藏、最近文档与设置在应用内保持可见；旧 `DocDesk` 目录保留不删

#### BHV-product-name-008: 新数据目录已存在时不迁移也不覆盖

- Status: planned
- Given: 用户数据目录下已存在 `DocGrove` 目录（无论 `DocDesk` 目录是否存在）
- When: 应用启动
- Then: 不发生复制，`DocGrove` 目录内容保持不变

#### BHV-product-name-009: 默认位置只有旧配置文件时复制为 docgrove.toml 并读取

- Status: planned
- Given: 默认配置位置（图形应用为用户数据目录，命令行工具为可执行文件同目录）没有 `docgrove.toml`，但存在旧 `docdesk.toml`
- When: 应用读取默认配置
- Then: `docdesk.toml` 被复制为同目录的 `docgrove.toml`，应用按其中的配置运行；旧 `docdesk.toml` 保留不删

#### BHV-product-name-010: 默认位置存在 docgrove.toml 时不读取旧配置文件

- Status: planned
- Given: 默认配置位置已存在 `docgrove.toml`（无论同目录是否有 `docdesk.toml`）
- When: 应用读取默认配置
- Then: 应用使用 `docgrove.toml` 的配置，不复制也不改动 `docdesk.toml`

## Choices

* ADR-shared-00006：产品更名为 DocGrove；Vince Ding 于 2026-12-28 接受。
* ADR-shared-00007：更名在当前仓库 `vince6799/DocDesk` 原地进行（重命名为 `vince6799/DocGrove`），不新建仓库；Vince Ding 于 2026-12-28 接受。
* spec-level: 首次启动时把旧 `DocDesk` 数据目录复制到 `DocGrove`，旧目录保留不删，沿用现有 `Doc Reader` → `DocDesk` 的一次性复制做法；由 Vince Ding 于 2026-12-28 在 `ddd-spec` 中确认。
* spec-level: 默认配置位置没有 `docgrove.toml` 而存在 `docdesk.toml` 时复制一次并读取，旧文件保留；由 Vince Ding 于 2026-12-28 在 `ddd-spec` 中确认。
* spec-level: 可执行文件、CLI 默认输出、日志文件与 macOS 应用包统一使用 `docgrove`/`DocGrove` 命名，不保留 `docdesk` 文件名别名；由 Vince Ding 于 2026-12-28 在 `ddd-spec` 中确认。
* spec-level: 更新检查的仓库路径与发布页归属校验改为 `vince6799/DocGrove`，相关行为文本变更记在 `docs/specs/update-check/spec.md`（`BHV-update-check-001`、`004`、`007` 回到 `planned`）；由 Vince Ding 于 2026-12-28 在 `ddd-spec` 中确认。
* spec-level: 旧版客户端在仓库改名后可能不再提示更新的问题不属于本 capability 的行为（旧版代码无法改变），作为 issue 跟踪；由 Vince Ding 于 2026-12-28 在 `ddd-spec` 中确认。

## Acceptance

1. `BHV-product-name-001` 至 `BHV-product-name-010` 在 build 阶段各有引用其 ID 的测试，并检查对应的 Given、When 和 Then。
2. 从旧版 DocDesk 升级后，用户的收藏、最近文档、设置与配置保持可用。
3. 仓库改名为 `vince6799/DocGrove` 后，`BHV-update-check-001`、`004`、`007` 的在线验证与测试使用新仓库地址并继续通过。
