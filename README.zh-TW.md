# DocGrove

[English](README.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | [日本語](README.ja.md)

**DocGrove** 是一款桌面文件瀏覽與管理工具。索引指定的資料夾、預覽其中的 Markdown、HTML 等文件，並可直接編輯、新增、移動或刪除檔案。

## 功能

- **多個根目錄：** 可同時索引最多 50 個資料夾，左側目錄樹頂層會列出各個根目錄。
- **依需求載入：** 啟動時只讀取每個根目錄的第一層；展開資料夾時再讀取下一層。背景工作會逐步預先載入更深的層級，讓大型文件庫也能快速開啟。
- **即時監控目錄：** 遞迴監聽索引目錄中的檔案和資料夾變更，並在變更後更新索引；短時間內的多次變更會合併處理，減少重複掃描。
- **預覽與原始碼：** 可預覽或查看 Markdown、HTML、TXT、CSV 等檔案的原始碼。HTML 頁面會在沙箱 iframe 中顯示，也可以在頁面內按 Esc 離開全螢幕。
- **Mermaid 圖表：** 直接呈現文件中的 Mermaid 圖表。呈現時會修正常見語法問題，不會修改原始檔案。
- **直接編輯：** 可直接編輯 Markdown、HTML 以及純文字檔案（txt、log、JSON、YAML、TOML 和常見原始碼），按 `Ctrl/⌘+S` 儲存。有尚未儲存的變更時，切換檔案前會先詢問。
- **編輯器功能：** 可在內容區頂部切換行號顯示（程式碼檔案預設顯示）；狀態列顯示游標位置（行、欄）；支援復原與重做，使用 `Ctrl/⌘+Z` 和 `Ctrl/⌘+Shift+Z`（Windows/Linux 還可用 `Ctrl+Y`）。
- **語法高亮：** 原始碼檢視支援常見程式語言著色，如 Go、Java、Python、JavaScript、TypeScript、Rust、C、C++、C#、Swift 等；不支援的副檔名以純文字顯示。
- **複製與貼上：** 預覽中可複製選取文字並全選目前文件；編輯器中支援複製、貼上和全選。Windows/Linux 使用 `Ctrl`，macOS 使用 `⌘`。
- **檔案管理：** 可新增資料夾和檔案、重新命名、刪除，也可拖放移動檔案或資料夾。新檔案的副檔名必須先在設定中啟用。
- **檔案檢視：** 可切換清單檢視和圖示檢視，並依名稱、類型、大小、建立時間或修改時間排序；資料夾會排在前面。
- **收藏與最近瀏覽：** 資料儲存在應用程式資料庫中，更新應用程式後仍會保留。
- **檢查更新：** 預設啟用，啟動時及之後每 24 小時查詢 GitHub Releases。發現新版本後，可從系統匣選單開啟下載頁面；程式不會自動下載或安裝更新。請求包含目前程式版本和一般網路連線資訊，不會傳送本機檔案或目錄路徑。
- **全螢幕與最大化：** 最大化內容區時會隱藏側邊欄和工具列；也可在獨立的全螢幕視窗中只顯示目前文件。
- **多語言：** 支援簡體中文、繁體中文、英文和日文。首次啟動時會依系統語言選擇；若系統語言不受支援則使用英文。
- **佈景主題：** 淺色、深色，或跟隨系統設定。

## 下載與安裝

請從 [GitHub Releases](https://github.com/vince6799/DocGrove/releases) 下載適用於您平台的安裝檔。macOS 使用者解壓縮 `.app` 後，將它拖曳至「應用程式」即可。

### macOS 首次開啟

目前的 macOS 應用程式未使用 Apple Developer ID 簽署，也未經 Apple 公證，因此 Gatekeeper 可能會提示無法確認 `DocGrove.app` 是否含有惡意軟體。如果確認安裝檔來自本專案的 Releases 頁面，可在 Finder 中按住 Control 並點按 `DocGrove.app`，選擇「打開」，再確認一次。如果 macOS 仍然封鎖，請前往「系統設定 → 隱私權與安全性」，為 DocGrove 選擇「仍要打開」。

也可以在將應用程式移至「應用程式」後，在終端機移除隔離屬性：

```bash
xattr -dr com.apple.quarantine "/Applications/DocGrove.app"
```

### 從原始碼建置

安裝穩定版 [Rust](https://rustup.rs/)，然後執行：

```bash
cargo build --release
```

建置產物：

- `target/release/docgrove`：DocGrove 圖形介面
- `target/release/docgrove-cli`：命令列工具，可產生獨立的 `docgrove.html`

打包 macOS 應用程式：

```bash
packaging/macos/make-app.sh target/release/docgrove dist 0.1.22 # x-release-please-version
# 產物：dist/DocGrove.app
```

### 重新建置發行安裝檔

發行新版本後，`release-please` 工作流程會為新的 tag 建置安裝檔。如果該次建置失敗或被取消，可在 GitHub 的 Actions 頁面重新執行（re-run）該工作流程，並選擇 **Re-run all jobs**；它會找到本次提交上的 tag 並重新建置安裝檔。選擇 **Re-run failed jobs** 不會重新建置，因為它會沿用第一次執行的結果。

如需重新建置較舊版本的安裝檔，可觸發 `release` 工作流程並指定 tag；它會建置所有平台的安裝檔並上傳到已有的 Release，同名檔案會被覆寫：

```bash
gh workflow run release.yml -f tag=v0.1.18
```

需要安裝並登入 GitHub CLI（`gh`），且帳號對此儲存庫有寫入權限。也可以在 GitHub 的 Actions 頁面中選擇 `release` 工作流程，點選 **Run workflow** 並填入 tag。

## 使用方式

### 圖形介面

1. 首次啟動時會自動開啟「設定」視窗，可新增一個或多個要索引的資料夾。
2. 在側邊欄選取目錄，或在上方檔案清單選取檔案，即可查看內容。
3. 可在設定中調整檢查間隔、佈景主題、介面語言、自動更新檢查、單一檔案內容上限、索引副檔名、記錄檔目錄和最近瀏覽數量。

### 命令列

```bash
docgrove-cli -r /path/to/dir                 # 指定根目錄，每 60 分鐘檢查一次
docgrove-cli -r /path/to/dir -r /other       # 重複使用 -r 新增多個根目錄
docgrove-cli -r /path/to/dir -i 30 -t dark   # 每 30 分鐘檢查一次並使用深色佈景主題
docgrove-cli -r /path/to/dir --once          # 只產生一次 docgrove.html，然後結束
docgrove-cli -c docgrove.toml                # 讀取設定檔
```

設定選項請參閱 [`docgrove.example.toml`](docgrove.example.toml)。優先順序：命令列參數 > 設定檔 > 預設值。

### 快速鍵

| 操作 | 快速鍵 |
| --- | --- |
| 顯示或隱藏目錄樹 | `Ctrl/⌘+B` |
| 儲存目前編輯 | `Ctrl/⌘+S` |
| 復原或重做目前編輯 | `Ctrl/⌘+Z` / `Ctrl/⌘+Shift+Z`（Windows/Linux 還可用 `Ctrl+Y`） |
| 複製、貼上或全選 | `Ctrl/⌘+C` / `Ctrl/⌘+V` / `Ctrl/⌘+A` |
| 離開全螢幕或最大化 | `Esc` |

## 資料與記錄檔

| 資料 | macOS | Windows | Linux |
| --- | --- | --- | --- |
| 設定、收藏與最近瀏覽 | `~/Library/Application Support/DocGrove/` | `%APPDATA%\\DocGrove\\` | `~/.local/share/DocGrove/` |
| 記錄檔（圖形介面預設位置） | 應用程式所在目錄（可在設定中變更） | 同左 | 同左 |

資料儲存在應用程式套件之外，更新或重新安裝應用程式時不會被清除。從 DocDesk 升級時，DocGrove 會在首次啟動時複製舊資料目錄，並保留原目錄。

## 注意事項

- 檢查間隔不能短於 10 分鐘。
- `docgrove.html` 以及 `target/`、`.git/` 等預設排除項目不會被索引。
- 圖形介面會透過檔案指紋（路徑、大小和修改時間）判斷檔案是否變更；偵測到變更後會重新整理頁面。
- 設定的索引副檔名必須是文字檔副檔名（如 md、txt、json、rs）；pdf、png 等二進位類型會被拒絕。
- CI 已設定 Windows 和 Linux 建置，但目前主要在 macOS 上驗證本專案。

## 專案結構

```
src/
  bin/docgrove-ui.rs   圖形介面（視窗、自訂協定、檔案操作）
  main.rs              命令列進入點
  config.rs            設定與命令列參數
  scan.rs              目錄掃描與依需求載入
  render.rs            產生獨立的 docgrove.html 和應用程式頁面
  save.rs              檔案建立、重新命名、移動和刪除（含路徑驗證）
  store.rs             收藏與最近瀏覽（SQLite）
  i18n.rs              四種語言的介面文字
  template.html        單一檔案頁面（HTML、CSS 和 JavaScript）
  keyboard_shortcuts.js 複製、貼上和全選快速鍵（圖形介面與 docgrove.html 共用）
assets/                Mermaid 和 Highlight.js 指令碼及其授權條款
packaging/macos/       macOS 應用程式打包指令碼
site/                  GitHub Pages 專案介紹頁
```

## 第三方元件

- [Mermaid](https://github.com/mermaid-js/mermaid)，採用 MIT 授權（請參閱 `assets/mermaid.LICENSE`）
- [Highlight.js](https://highlightjs.org/)，採用 BSD 3-Clause 授權（請參閱 `assets/highlight.LICENSE`）
