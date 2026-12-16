# DocDesk

**DocDesk** 是一个文档浏览与管理工具：索引指定的文件夹，渲染其中的 Markdown、HTML 等文档，并且可以直接编辑、新建、移动、删除文件。
（DocDesk is a desktop app for browsing and managing Markdown/HTML document folders: render, edit, and organize files in place.）

## 功能

- **多根目录索引**：可以同时索引最多 50 个文件夹，左侧目录树顶层列出各个根目录。
- **按需加载**：启动时只读取每个根目录的第一层，展开目录时再读取下一层，后台慢速预取更深的层级，大目录也能快速打开。
- **渲染与源码**：Markdown、HTML、TXT、CSV 等文件可以渲染预览或查看源码；HTML 页面在沙箱 iframe 中显示，页面内按 Esc 也能退出全屏。
- **Mermaid 流程图**：内置 Mermaid 渲染，文档中的流程图直接显示；渲染时自动修复常见语法问题，不修改原文件。
- **直接编辑**：可渲染的文件（Markdown / HTML）可以切换到源码直接编辑，`Ctrl/⌘+S` 保存；有未保存修改时切换文件会先询问。
- **文件管理**：右键新建目录和文件（扩展名须在设置中允许），重命名、删除，拖放移动文件或目录。
- **文件列表**：列表视图与图标视图，可以按名称、类型、大小、创建时间、修改时间排序，目录始终在前。
- **收藏与最近浏览**：保存在应用数据库中，更新应用不会丢失。
- **全屏与最大化**：内容区可以最大化（隐藏左侧和顶部）或全屏显示（独立窗口，只显示当前文档）。
- **多语言**：简体中文、繁体中文、英文、日文；首次启动按系统语言自动选择，不支持的语言使用英文。
- **主题**：浅色、深色，或跟随系统。

## 下载与安装

请到 Releases 页面下载对应平台的安装包（macOS 为 `.app`，解压后拖入「应用程序」即可）。

### 从源码构建

需要安装 [Rust](https://rustup.rs/)（稳定版）。

```bash
cargo build --release
```

产物：

- `target/release/explorer-ui`：图形界面（DocDesk）
- `target/release/explorer`：命令行工具，只生成独立的 `explorer.html`

macOS 应用包：

```bash
packaging/macos/make-app.sh target/release/explorer-ui dist 0.1.0
# 产物：dist/DocDesk.app
```

## 使用

### 图形界面

1. 首次启动时会自动弹出「设置」窗口，添加要索引的文件夹（可以添加多个）。
2. 在左侧选择目录，或在上方文件列表中选择文件，右侧显示内容。
3. 设置窗口中还可以调整检查间隔、主题、界面语言、单文件内容上限、索引的扩展名、日志目录和最近浏览数量。

### 命令行

```bash
explorer -r /path/to/dir                 # 指定根目录，每 60 分钟检查一次
explorer -r /path/to/dir -r /other       # 多个根目录（重复使用 -r）
explorer -r /path/to/dir -i 30 -t dark   # 间隔 30 分钟、深色主题
explorer -r /path/to/dir --once          # 只生成一次 explorer.html 后退出
explorer -c explorer.toml                # 使用配置文件
```

配置文件示例见 [`explorer.example.toml`](explorer.example.toml)。优先级：命令行参数 > 配置文件 > 默认值。

### 快捷键

| 操作 | 快捷键 |
| --- | --- |
| 显示 / 隐藏目录树 | `Ctrl/⌘+B` |
| 保存当前编辑 | `Ctrl/⌘+S` |
| 退出全屏或最大化 | `Esc` |

## 数据与日志位置

| 内容 | macOS | Windows | Linux |
| --- | --- | --- | --- |
| 设置、收藏与最近浏览数据库 | `~/Library/Application Support/DocDesk/` | `%APPDATA%\DocDesk\` | `~/.local/share/DocDesk/` |
| 日志（图形界面默认） | 应用所在目录（可在设置中修改） | 同左 | 同左 |

数据位于应用包之外，更新或重装应用不会清除。从旧版本（Doc Reader）升级时，首次启动会把旧数据目录完整复制一次，旧目录保留不删。

## 注意

- 检查间隔小于 10 分钟会报错退出。
- 输出文件 `explorer.html` 以及 `target/`、`.git/` 等默认排除项不会被索引。
- 图形界面只读取文件指纹（路径、大小、修改时间）来判断是否变化，有变化时刷新页面。
- Windows 与 Linux 的构建已在 CI 中配置，但本项目目前主要在 macOS 上验证。

## 项目结构

```
src/
  bin/explorer-ui.rs   图形界面（窗口、自定义协议、文件操作）
  main.rs              命令行入口
  config.rs            配置与命令行参数
  scan.rs              目录扫描、按层加载
  render.rs            生成独立的 explorer.html / 应用页面
  save.rs              文件创建、重命名、移动、删除（带路径校验）
  store.rs             收藏与最近浏览（SQLite）
  i18n.rs              界面文案（四种语言）
  template.html       页面（HTML + CSS + JavaScript，单文件）
assets/                Mermaid 脚本及其许可证
packaging/macos/       macOS 应用包脚本
site/                  项目介绍页（GitHub Pages）
```

## 第三方组件

- [Mermaid](https://github.com/mermaid-js/mermaid)（MIT 许可证，见 `assets/mermaid.LICENSE`）
