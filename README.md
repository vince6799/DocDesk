# DocGrove

[English](README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md)

**DocGrove** is a desktop app for browsing and managing documents. Index selected folders, preview Markdown and HTML files, and edit, create, move, or delete files in place.

## Features

- **Multiple roots:** Index up to 50 folders at once. Each root appears at the top level of the folder tree.
- **On-demand loading:** Load only the first level at startup, then load each folder as it is opened. A background task gradually preloads deeper levels to keep large libraries responsive.
- **Live folder monitoring:** Watches indexed folders recursively and refreshes the index after file or folder changes. Nearby changes are grouped to avoid repeated scans.
- **Preview and source:** Preview or view the source of Markdown, HTML, TXT, CSV, and other supported files. HTML pages open in a sandboxed iframe; press Esc inside the page to leave fullscreen.
- **Mermaid diagrams:** Render Mermaid diagrams in documents. Common syntax issues are corrected for rendering without changing the source file.
- **In-place editing:** Edit Markdown, HTML, and plain text files (txt, log, JSON, YAML, TOML, and common source code) directly. Press `Ctrl/⌘+S` to save. DocGrove asks before switching files when there are unsaved changes.
- **Editor features:** Toggle line numbers above the content area (code files show them by default); see the cursor position (row, column) in the status bar; undo or redo edits with `Ctrl/⌘+Z` and `Ctrl/⌘+Shift+Z` (`Ctrl+Y` also works on Windows/Linux).
- **Syntax highlighting:** Source views colorize common languages such as Go, Java, Python, JavaScript, TypeScript, Rust, C, C++, C#, and Swift; unsupported extensions show as plain text.
- **Copy and paste:** Copy and select all work in rendered previews, and copy, paste, and select all work in the editor. Windows/Linux use `Ctrl`, macOS uses `⌘`.
- **File management:** Create folders and files, rename or delete items, and move files or folders by dragging them. New file extensions must be enabled in settings.
- **File views:** Switch between list and icon views. Sort by name, type, size, creation time, or modification time; folders stay at the top.
- **Favorites and recent documents:** Stored in the app database and kept when the app is updated.
- **Update checks:** Enabled by default; checks GitHub Releases at startup and every 24 hours. When a release is available, use the tray menu to open its download page. DocGrove does not download or install updates automatically. The request includes the app version and standard connection metadata, not local files or folder paths.
- **Fullscreen and maximize:** Maximize the content area to hide the sidebar and toolbar, or open the current document in a separate fullscreen window.
- **Languages:** Simplified Chinese, Traditional Chinese, English, and Japanese. The first launch follows the system language; unsupported system languages use English.
- **Themes:** Light, dark, or follow the system setting.

## Download and install

Download an installer for your platform from [GitHub Releases](https://github.com/vince6799/DocGrove/releases). On macOS, unzip the `.app` and drag it to Applications.

### First launch on macOS

The macOS app is not signed with an Apple Developer ID or notarized, so Gatekeeper may say it cannot verify that `DocGrove.app` is free of malware. If you trust the package downloaded from this project's Releases page, Control-click `DocGrove.app` in Finder, choose **Open**, then confirm **Open**. If macOS still blocks it, go to **System Settings → Privacy & Security** and choose **Open Anyway** for DocGrove.

As a fallback, after moving the app to Applications, remove its quarantine attribute in Terminal:

```bash
xattr -dr com.apple.quarantine "/Applications/DocGrove.app"
```

### Build from source

Install stable [Rust](https://rustup.rs/), then run:

```bash
cargo build --release
```

Build outputs:

- `target/release/docgrove`: DocGrove graphical app
- `target/release/docgrove-cli`: Command-line tool that generates a standalone `docgrove.html`

To package the macOS app:

```bash
packaging/macos/make-app.sh target/release/docgrove dist 0.1.15 # x-release-please-version
# Output: dist/DocGrove.app
```

### Rebuild release installers

After a release is published, the `release-please` workflow builds the installers for the new tag. If that build fails or is cancelled, re-run the `release-please` workflow from the Actions tab with **Re-run all jobs**; it finds the tag on the pushed commit and builds the installers again. **Re-run failed jobs** does not rebuild them, because it reuses the result of the first attempt.

To rebuild the installers of an older release, trigger the `release` workflow with the tag; it builds every platform and uploads the installers to the existing release, replacing files with the same names:

```bash
gh workflow run release.yml -f tag=v0.1.18
```

This needs the GitHub CLI (`gh`), logged in to an account with write access to the repository. You can also run it from the Actions tab: choose the `release` workflow, click **Run workflow**, and enter the tag.

## Usage

### Graphical app

1. On first launch, the Settings window opens. Add one or more folders to index.
2. Select a folder in the sidebar or a file in the top file list to show its contents.
3. In Settings, you can change the refresh interval, theme, interface language, update checks, per-file content limit, indexed extensions, excluded directory names, log directory, and recent-document limit.

### Command line

```bash
docgrove-cli -r /path/to/dir                 # Set a root; check every 60 minutes
docgrove-cli -r /path/to/dir -r /other       # Add multiple roots with repeated -r options
docgrove-cli -r /path/to/dir -i 30 -t dark   # Check every 30 minutes and use the dark theme
docgrove-cli -r /path/to/dir --once          # Generate docgrove.html once, then exit
docgrove-cli -c docgrove.toml                # Load a configuration file
```

See [`docgrove.example.toml`](docgrove.example.toml) for configuration options. Priority order: command-line arguments > configuration file > defaults.

### Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| Show or hide the folder tree | `Ctrl/⌘+B` |
| Save the current edit | `Ctrl/⌘+S` |
| Undo or redo the current edit | `Ctrl/⌘+Z` / `Ctrl/⌘+Shift+Z` (`Ctrl+Y` also works on Windows/Linux) |
| Copy, paste, or select all | `Ctrl/⌘+C` / `Ctrl/⌘+V` / `Ctrl/⌘+A` |
| Exit fullscreen or maximize mode | `Esc` |

## Data and logs

| Data | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Settings, favorites, and recent documents | `~/Library/Application Support/DocGrove/` | `%APPDATA%\\DocGrove\\` | `~/.local/share/DocGrove/` |
| Logs (graphical app default) | App directory (can be changed in Settings) | Same | Same |

Data is stored outside the app bundle and is kept when the app is updated or reinstalled. When upgrading from DocDesk, DocGrove copies the old data directory on first launch and leaves the original directory in place.

## Notes

- Refresh intervals shorter than 10 minutes are rejected.
- `docgrove.html` and default exclusions such as `target/` and `.git/` are not indexed.
- Settings support up to 100 additional excluded directory names, applied at any depth.
- Configured index extensions must be text file extensions (such as md, txt, json, or rs); binary types such as pdf or png are rejected.
- The graphical app shows the first directory level immediately, loads deeper folders on demand, and checks file fingerprints in the background.
- CI is configured to build on Windows and Linux, though the project is primarily tested on macOS.

## Project structure

```
src/
  bin/docgrove-ui.rs   GUI (window, custom protocol, file operations)
  main.rs              Command-line entry point
  config.rs            Configuration and command-line arguments
  scan.rs              Directory scanning and on-demand loading
  render.rs            Standalone docgrove.html and app page generation
  save.rs              File create, rename, move, and delete operations with path validation
  store.rs             Favorites and recent documents (SQLite)
  i18n.rs              Interface text in four languages
  template.html        Single-file page (HTML, CSS, and JavaScript)
  keyboard_shortcuts.js Clipboard and selection shortcuts shared by the app and docgrove.html
assets/                Mermaid and Highlight.js bundles with their licenses
packaging/macos/       macOS app packaging script
site/                  GitHub Pages project site
```

## Third-party components

- [Mermaid](https://github.com/mermaid-js/mermaid), MIT licensed (see `assets/mermaid.LICENSE`)
- [Highlight.js](https://highlightjs.org/), BSD 3-Clause licensed (see `assets/highlight.LICENSE`)
