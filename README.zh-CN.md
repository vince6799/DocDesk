# DocGrove

[English](README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md)

**DocGrove** 是一款桌面文档浏览与管理工具。索引指定的文件夹，预览其中的 Markdown、HTML 等文档，并可直接编辑、新建、移动或删除文件。

## 功能

- **多根目录：** 可同时索引最多 50 个文件夹，左侧目录树顶层列出各个根目录。
- **按需加载：** 启动时只读取每个根目录的第一层；展开目录时再读取下一层。后台会逐步预取更深层级，让大型文档库也能快速打开。
- **实时监控目录：** 递归监听索引目录中的文件和文件夹变化，并在变化后刷新索引；短时间内的多次变化会合并处理，减少重复扫描。
- **预览与源码：** 支持预览或查看 Markdown、HTML、TXT、CSV 等文件的源码。HTML 页面在沙箱 iframe 中显示，也可以在页面内按 Esc 退出全屏。
- **Mermaid 流程图：** 直接渲染文档中的 Mermaid 图表。渲染时会修正常见语法问题，不会修改原文件。
- **直接编辑：** 可直接编辑 Markdown、HTML 以及纯文本文件（txt、log、JSON、YAML、TOML 和常见源代码），按 `Ctrl/⌘+S` 保存。存在未保存修改时，切换文件前会先询问。
- **编辑器功能：** 可在内容区顶部切换行号显示（代码文件默认显示）；状态栏显示光标位置（行、列）；支持撤销与重做，使用 `Ctrl/⌘+Z` 和 `Ctrl/⌘+Shift+Z`（Windows/Linux 还可用 `Ctrl+Y`）。
- **语法高亮：** 源码视图支持常见编程语言着色，如 Go、Java、Python、JavaScript、TypeScript、Rust、C、C++、C#、Swift 等；不支持的扩展名按纯文本显示。
- **复制与粘贴：** 预览中可复制选中文本并全选当前文档；编辑器中支持复制、粘贴和全选。Windows/Linux 使用 `Ctrl`，macOS 使用 `⌘`。
- **文件管理：** 可新建目录和文件、重命名、删除，也可拖放移动文件或目录。新建文件的扩展名须在设置中启用。
- **文件视图：** 可切换列表视图和图标视图，并按名称、类型、大小、创建时间或修改时间排序；目录始终排在前面。
- **收藏与最近浏览：** 数据保存在应用数据库中，更新应用后仍会保留。
- **检查更新：** 默认开启，启动时及之后每 24 小时查询 GitHub Releases。发现新版本后，可从托盘菜单打开下载页面；程序不会自动下载或安装更新。请求包含当前程序版本和常规网络连接信息，不会发送本地文件或目录路径。
- **全屏与最大化：** 最大化内容区时会隐藏侧栏和工具栏；也可在独立的全屏窗口中只显示当前文档。
- **多语言：** 支持简体中文、繁体中文、英文和日文。首次启动时跟随系统语言；系统语言不受支持时使用英文。
- **主题：** 浅色、深色，或跟随系统设置。

## 下载与安装

请从 [GitHub Releases](https://github.com/vince6799/DocGrove/releases) 下载对应平台的安装包。macOS 用户解压 `.app` 后，将它拖入「应用程序」即可。

### macOS 首次打开

当前 macOS 应用未使用 Apple Developer ID 签名，也未经 Apple 公证，因此 Gatekeeper 可能提示无法验证 `DocGrove.app` 是否包含恶意软件。如果确认安装包来自本项目的 Releases 页面，可在 Finder 中按住 Control 并点按 `DocGrove.app`，选择「打开」，然后再次确认「打开」。如果 macOS 仍然拦截，请前往「系统设置 → 隐私与安全性」，为 DocGrove 选择「仍要打开」。

也可以在将应用移入「应用程序」后，在终端移除隔离属性：

```bash
xattr -dr com.apple.quarantine "/Applications/DocGrove.app"
```

### 从源码构建

安装稳定版 [Rust](https://rustup.rs/)，然后运行：

```bash
cargo build --release
```

构建产物：

- `target/release/docgrove`：DocGrove 图形界面
- `target/release/docgrove-cli`：命令行工具，可生成独立的 `docgrove.html`

打包 macOS 应用：

```bash
packaging/macos/make-app.sh target/release/docgrove dist 0.1.15 # x-release-please-version
# 产物：dist/DocGrove.app
```

### 重新构建发布安装包

发布新版本后，`release-please` 工作流会为新的 tag 构建安装包。如果该次构建失败或被取消，可在 GitHub 的 Actions 页面重新运行（re-run）该工作流，并选择 **Re-run all jobs**；它会找到本次提交上的 tag 并重新构建安装包。选择 **Re-run failed jobs** 不会重新构建，因为它会沿用第一次执行的结果。

如需重新构建较早版本的安装包，可触发 `release` 工作流并指定 tag；它会构建所有平台的安装包并上传到已有的 Release，同名文件会被覆盖：

```bash
gh workflow run release.yml -f tag=v0.1.18
```

需要安装并登录 GitHub CLI（`gh`），且账号对该仓库有写入权限。也可以在 GitHub 的 Actions 页面中选择 `release` 工作流，点击 **Run workflow** 并填入 tag。

## 使用方法

### 图形界面

1. 首次启动时会自动打开「设置」窗口，可添加一个或多个要索引的文件夹。
2. 在侧栏选择目录，或在上方文件列表中选择文件，查看其内容。
3. 可在设置中调整检查间隔、主题、界面语言、自动更新检查、单文件内容上限、索引扩展名、日志目录和最近浏览数量。

### 命令行

```bash
docgrove-cli -r /path/to/dir                 # 指定根目录，每 60 分钟检查一次
docgrove-cli -r /path/to/dir -r /other       # 重复使用 -r 添加多个根目录
docgrove-cli -r /path/to/dir -i 30 -t dark   # 每 30 分钟检查一次并使用深色主题
docgrove-cli -r /path/to/dir --once          # 只生成一次 docgrove.html，然后退出
docgrove-cli -c docgrove.toml                # 读取配置文件
```

配置选项见 [`docgrove.example.toml`](docgrove.example.toml)。优先级：命令行参数 > 配置文件 > 默认值。

### 快捷键

| 操作 | 快捷键 |
| --- | --- |
| 显示或隐藏目录树 | `Ctrl/⌘+B` |
| 保存当前编辑 | `Ctrl/⌘+S` |
| 撤销或重做当前编辑 | `Ctrl/⌘+Z` / `Ctrl/⌘+Shift+Z`（Windows/Linux 还可用 `Ctrl+Y`） |
| 复制、粘贴或全选 | `Ctrl/⌘+C` / `Ctrl/⌘+V` / `Ctrl/⌘+A` |
| 退出全屏或最大化 | `Esc` |

## 数据与日志

| 数据 | macOS | Windows | Linux |
| --- | --- | --- | --- |
| 设置、收藏与最近浏览 | `~/Library/Application Support/DocGrove/` | `%APPDATA%\\DocGrove\\` | `~/.local/share/DocGrove/` |
| 日志（图形界面默认位置） | 应用所在目录（可在设置中修改） | 同左 | 同左 |

数据保存在应用包之外，更新或重新安装应用时不会被清除。从 DocDesk 升级时，DocGrove 会在首次启动时复制旧数据目录，并保留原目录。

## 注意事项

- 检查间隔不能短于 10 分钟。
- `docgrove.html` 以及 `target/`、`.git/` 等默认排除项不会被索引。
- 图形界面通过文件指纹（路径、大小和修改时间）判断文件是否变化；检测到变化后会刷新页面。
- 配置的索引扩展名必须是文本文件扩展名（如 md、txt、json、rs）；pdf、png 等二进制类型会被拒绝。
- CI 已配置 Windows 和 Linux 构建，但项目目前主要在 macOS 上验证。

## 项目结构

```
src/
  bin/docgrove-ui.rs   图形界面（窗口、自定义协议、文件操作）
  main.rs              命令行入口
  config.rs            配置和命令行参数
  scan.rs              目录扫描与按需加载
  render.rs            生成独立的 docgrove.html 和应用页面
  save.rs              文件创建、重命名、移动和删除（含路径校验）
  store.rs             收藏与最近浏览（SQLite）
  i18n.rs              四种语言的界面文案
  template.html        单文件页面（HTML、CSS 和 JavaScript）
  keyboard_shortcuts.js 复制、粘贴和全选快捷键（图形界面与 docgrove.html 共用）
assets/                Mermaid 和 Highlight.js 脚本及其许可证
packaging/macos/       macOS 应用打包脚本
site/                  GitHub Pages 项目介绍页
```

## 第三方组件

- [Mermaid](https://github.com/mermaid-js/mermaid)，采用 MIT 许可证（见 `assets/mermaid.LICENSE`）
- [Highlight.js](https://highlightjs.org/)，采用 BSD 3-Clause 许可证（见 `assets/highlight.LICENSE`）
