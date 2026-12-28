//! 界面多语言：简体中文、繁体中文、英文、日文。
//! 所有面向用户的文本集中在 STRINGS 中（页面、设置窗口、原生弹窗、文件提示、表单错误）。
//! 占位符用 {0}、{1}… 表示，页面（JS）与 Rust 端使用同一套规则。

use std::collections::BTreeMap;

/// 界面语言
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    ZhCn,
    ZhTw,
    En,
    Ja,
}

impl Lang {
    /// 配置文件与页面中使用的语言代码
    pub fn code(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::ZhTw => "zh-TW",
            Lang::En => "en",
            Lang::Ja => "ja",
        }
    }

    /// 解析语言代码（大小写不敏感，允许 zh-Hans / zh-Hant 等写法）
    pub fn parse(s: &str) -> Option<Lang> {
        let s = s.trim().to_ascii_lowercase().replace('_', "-");
        match s.as_str() {
            "zh-cn" | "zh-hans" | "zh" => Some(Lang::ZhCn),
            "zh-tw" | "zh-hant" | "zh-hk" | "zh-mo" => Some(Lang::ZhTw),
            "en" => Some(Lang::En),
            "ja" => Some(Lang::Ja),
            _ => None,
        }
    }

    /// 由系统区域设置（如 "zh-Hans-CN"、"en-US"、"ja-JP"）得到界面语言；无法识别时用英文
    pub fn from_locale(locale: &str) -> Lang {
        let l = locale.to_ascii_lowercase().replace('_', "-");
        if l.starts_with("zh") {
            if l.contains("hant") || l.ends_with("-tw") || l.ends_with("-hk") || l.ends_with("-mo")
            {
                Lang::ZhTw
            } else {
                Lang::ZhCn
            }
        } else if l.starts_with("ja") {
            Lang::Ja
        } else {
            Lang::En
        }
    }

    /// 日期格式使用的区域
    pub fn date_locale(self) -> &'static str {
        match self {
            Lang::ZhCn => "zh-CN",
            Lang::ZhTw => "zh-TW",
            Lang::En => "en-US",
            Lang::Ja => "ja-JP",
        }
    }
}

/// 系统语言（读取系统区域设置；失败时为英文）
pub fn system_lang() -> Lang {
    sys_locale::get_locale()
        .map(|l| Lang::from_locale(&l))
        .unwrap_or(Lang::En)
}

/// (键, [简体中文, 繁体中文, 英文, 日文])
const STRINGS: &[(&str, [&str; 4])] = &[
    // ---- 主页面 ----
    ("toggle.label", ["☰ 目录", "☰ 目錄", "☰ Tree", "☰ 目録"]),
    (
        "toggle.title",
        [
            "显示/隐藏目录树 (Ctrl/⌘+B)",
            "顯示／隱藏目錄樹 (Ctrl/⌘+B)",
            "Show/hide tree (Ctrl/⌘+B)",
            "ディレクトリの表示/非表示 (Ctrl/⌘+B)",
        ],
    ),
    ("tab.dir", ["目录", "目錄", "Tree", "ディレクトリ"]),
    ("tab.recent", ["最近浏览", "最近瀏覽", "Recent", "最近閲覧"]),
    ("tab.fav", ["收藏", "收藏", "Favorites", "お気に入り"]),
    (
        "sidebar.resize",
        [
            "拖动调整目录宽度",
            "拖曳調整目錄寬度",
            "Drag to resize the sidebar",
            "ドラッグで目録の幅を調整",
        ],
    ),
    (
        "splitter.title",
        [
            "拖动调整高度",
            "拖曳調整高度",
            "Drag to resize",
            "ドラッグで高さを調整",
        ],
    ),
    (
        "viewer.none",
        [
            "未选择文件",
            "未選擇檔案",
            "No file selected",
            "ファイル未選択",
        ],
    ),
    ("status.size", ["大小", "大小", "Size", "サイズ"]),
    ("status.lines", ["行数", "行數", "Lines", "行数"]),
    (
        "status.characters",
        ["字符", "字元", "Characters", "文字数"],
    ),
    ("status.words", ["词数", "詞數", "Words", "単語数"]),
    (
        "status.encoding",
        ["编码", "編碼", "Encoding", "文字コード"],
    ),
    ("status.bom", ["BOM", "BOM", "BOM", "BOM"]),
    (
        "status.lineEnding",
        ["换行符", "換行符", "Line endings", "改行コード"],
    ),
    ("status.mixed", ["混合", "混合", "Mixed", "混在"]),
    (
        "status.bomUnsupported",
        [
            "此编码不支持 BOM",
            "此編碼不支援 BOM",
            "BOM is not supported for this encoding",
            "この文字コードでは BOM を使用できません",
        ],
    ),
    ("status.yes", ["有", "有", "Yes", "あり"]),
    ("status.no", ["无", "無", "No", "なし"]),
    ("status.na", ["不适用", "不適用", "N/A", "対象外"]),
    ("mode.render", ["渲染", "渲染", "Rendered", "表示"]),
    (
        "mode.render.title",
        [
            "渲染预览",
            "渲染預覽",
            "Rendered preview",
            "レンダリング表示",
        ],
    ),
    ("mode.source", ["源码", "原始碼", "Source", "ソース"]),
    (
        "mode.source.title",
        ["查看源码", "查看原始碼", "View source", "ソースを表示"],
    ),
    (
        "fav.add",
        ["☆ 收藏", "☆ 收藏", "☆ Favorite", "☆ お気に入り"],
    ),
    (
        "fav.add.title",
        [
            "把当前文档加入收藏",
            "把目前文件加入收藏",
            "Add this document to favorites",
            "このドキュメントをお気に入りに追加",
        ],
    ),
    (
        "fav.on",
        ["★ 已收藏", "★ 已收藏", "★ Favorited", "★ 登録済み"],
    ),
    (
        "fav.on.title",
        [
            "取消收藏",
            "取消收藏",
            "Remove from favorites",
            "お気に入りから削除",
        ],
    ),
    (
        "max.label",
        ["⤢ 最大化", "⤢ 最大化", "⤢ Maximize", "⤢ 最大化"],
    ),
    (
        "max.title",
        [
            "最大化内容区 (Esc 退出)",
            "最大化內容區 (Esc 退出)",
            "Maximize content (Esc to exit)",
            "内容を最大化 (Esc で戻る)",
        ],
    ),
    ("max.restore.title", ["还原", "還原", "Restore", "元に戻す"]),
    (
        "max.restore",
        ["⤡ 还原", "⤡ 還原", "⤡ Restore", "⤡ 元に戻す"],
    ),
    (
        "fs.label",
        ["⛶ 全屏", "⛶ 全螢幕", "⛶ Full screen", "⛶ 全画面"],
    ),
    (
        "fs.title",
        [
            "内容区全屏显示 (Esc 退出)",
            "內容區全螢幕顯示 (Esc 退出)",
            "Full-screen content (Esc to exit)",
            "内容を全画面表示 (Esc で終了)",
        ],
    ),
    (
        "fs.exit",
        [
            "按 Esc 退出全屏 ✕",
            "按 Esc 退出全螢幕 ✕",
            "Press Esc to exit full screen ✕",
            "Esc で全画面を終了 ✕",
        ],
    ),
    (
        "hint.select",
        [
            "在左侧或上方列表中选择一个文件查看内容。",
            "在左側或上方清單中選擇一個檔案檢視內容。",
            "Select a file from the list to view its content.",
            "左または上の一覧からファイルを選択してください。",
        ],
    ),
    (
        "root.virtual",
        [
            "索引根目录",
            "索引根目錄",
            "Index folders",
            "インデックスフォルダ",
        ],
    ),
    ("list.view.list", ["列表", "列表", "List", "リスト"]),
    ("list.view.icon", ["图标", "圖示", "Icons", "アイコン"]),
    (
        "list.hide",
        [
            "收起文件列表",
            "收起檔案列表",
            "Collapse file list",
            "ファイル一覧を折りたたむ",
        ],
    ),
    (
        "list.hide.title",
        [
            "隐藏右上方的文件列表，内容区域占满",
            "隱藏右上方的檔案列表，內容區域佔滿",
            "Hide the file list above so the content fills the pane",
            "右上のファイル一覧を隠し、内容を広げます",
        ],
    ),
    (
        "list.show",
        [
            "展开文件列表",
            "展開檔案列表",
            "Expand file list",
            "ファイル一覧を展開",
        ],
    ),
    (
        "list.show.title",
        [
            "显示右上方的文件列表",
            "顯示右上方的檔案列表",
            "Show the file list above",
            "右上のファイル一覧を表示します",
        ],
    ),
    ("save.button", ["保存", "儲存", "Save", "保存"]),
    (
        "save.title",
        [
            "保存修改到原文件 (Ctrl/⌘+S)",
            "儲存修改到原檔案 (Ctrl/⌘+S)",
            "Save changes to the file (Ctrl/⌘+S)",
            "変更を元のファイルに保存 (Ctrl/⌘+S)",
        ],
    ),
    (
        "save.ask.title",
        [
            "未保存的修改",
            "未儲存的修改",
            "Unsaved changes",
            "未保存の変更",
        ],
    ),
    (
        "save.ask.msg",
        [
            "“{0}” 有未保存的修改，是否保存？",
            "「{0}」有未儲存的修改，是否儲存？",
            "“{0}” has unsaved changes. Save them?",
            "「{0}」に未保存の変更があります。保存しますか？",
        ],
    ),
    (
        "save.ask.discard",
        ["放弃修改", "放棄修改", "Discard", "破棄"],
    ),
    ("save.ask.cancel", ["取消", "取消", "Cancel", "キャンセル"]),
    ("save.ok", ["已保存", "已儲存", "Saved", "保存しました"]),
    (
        "save.unsaved",
        [
            "有未保存的修改，请先保存",
            "有未儲存的修改，請先儲存",
            "You have unsaved changes. Save first.",
            "未保存の変更があります。先に保存してください。",
        ],
    ),
    (
        "save.fail",
        [
            "保存失败：{0}",
            "儲存失敗：{0}",
            "Save failed: {0}",
            "保存に失敗しました：{0}",
        ],
    ),
    (
        "save.encodingUnsupported",
        [
            "不支持原文件编码 {0}，文件未更改。",
            "不支援原檔案編碼 {0}，檔案未變更。",
            "The source encoding {0} is unsupported; the file was left unchanged.",
            "元の文字コード {0} はサポートされていないため、ファイルは変更していません。",
        ],
    ),
    (
        "save.encodingUnrepresentable",
        [
            "内容包含无法用 {0} 编码表示的字符，文件未更改。",
            "內容包含無法用 {0} 編碼表示的字元，檔案未變更。",
            "Some characters cannot be represented in {0}; the file was left unchanged.",
            "{0} で表現できない文字が含まれているため、ファイルは変更していません。",
        ],
    ),
    (
        "save.encodingBomUnsupported",
        [
            "无法保留该编码的 BOM，文件未更改。",
            "無法保留此編碼的 BOM，檔案未變更。",
            "This encoding's BOM cannot be preserved; the file was left unchanged.",
            "この文字コードの BOM を保持できないため、ファイルは変更していません。",
        ],
    ),
    (
        "save.encodingBomRequired",
        [
            "该文件内容无法在移除 UTF-16 BOM 后可靠识别，文件未更改。",
            "此檔案內容在移除 UTF-16 BOM 後無法可靠辨識，檔案未變更。",
            "This text cannot be reliably detected as UTF-16 without its BOM; the file was left unchanged.",
            "BOM を削除すると UTF-16 と判定できない内容のため、ファイルは変更していません。",
        ],
    ),
    (
        "save.encodingSourceChanged",
        [
            "源文件内容已变化，请重新打开后再更改编码。",
            "來源檔案內容已變更，請重新開啟後再更改編碼。",
            "The source file changed. Reopen it before changing its encoding.",
            "元のファイルが変更されています。再度開いてから文字コードを変更してください。",
        ],
    ),
    (
        "save.err.badPathFormat",
        [
            "路径格式错误",
            "路徑格式錯誤",
            "Invalid path format",
            "パスの形式が正しくありません",
        ],
    ),
    (
        "save.err.notInRoot",
        [
            "该文件不在索引根目录中",
            "該檔案不在索引根目錄中",
            "The file is not inside an indexed root folder",
            "このファイルはインデックス対象ルートフォルダ内にありません",
        ],
    ),
    (
        "save.err.illegalPath",
        [
            "非法的文件路径",
            "非法的檔案路徑",
            "Invalid file path",
            "無効なファイルパスです",
        ],
    ),
    (
        "save.err.unsupportedType",
        [
            "该类型的文件不支持保存",
            "該類型的檔案不支援儲存",
            "Saving this file type is not supported",
            "この種類のファイルは保存に対応していません",
        ],
    ),
    (
        "save.err.unsupportedLineEnding",
        [
            "不支持的换行符格式",
            "不支援的換行符號格式",
            "Unsupported line ending format",
            "サポートされていない改行コードです",
        ],
    ),
    (
        "save.err.statSource",
        [
            "无法检查源文件状态",
            "無法檢查來源檔案狀態",
            "Failed to inspect source file",
            "元のファイル状態を確認できません",
        ],
    ),
    (
        "save.err.notAFile",
        [
            "目标路径不是文件：{0}",
            "目標路徑不是檔案：{0}",
            "Target path is not a file: {0}",
            "対象パスはファイルではありません：{0}",
        ],
    ),
    (
        "save.err.resolveFile",
        [
            "无法解析文件路径",
            "無法解析檔案路徑",
            "Failed to resolve file path",
            "ファイルパスを解決できません",
        ],
    ),
    (
        "save.err.outsideRoot",
        [
            "文件不在索引根目录内",
            "檔案不在索引根目錄內",
            "File is outside the indexed root folder",
            "ファイルがインデックス対象ルートフォルダの外にあります",
        ],
    ),
    (
        "save.err.readSource",
        [
            "无法读取源文件",
            "無法讀取來源檔案",
            "Failed to read source file",
            "元のファイルを読み込めません",
        ],
    ),
    (
        "save.err.resolveParent",
        [
            "无法解析文件父目录",
            "無法解析檔案父目錄",
            "Failed to resolve parent directory",
            "親ディレクトリを解決できません",
        ],
    ),
    (
        "save.err.resolveFileName",
        [
            "无法解析文件名",
            "無法解析檔案名稱",
            "Failed to resolve file name",
            "ファイル名を解決できません",
        ],
    ),
    (
        "save.err.recreateFile",
        [
            "无法重新创建文件：{0}",
            "無法重新建立檔案：{0}",
            "Failed to recreate file: {0}",
            "ファイルを再作成できません：{0}",
        ],
    ),
    (
        "save.err.writeFile",
        [
            "写入失败：{0}",
            "寫入失敗：{0}",
            "Failed to write file: {0}",
            "書き込みに失敗しました：{0}",
        ],
    ),
    (
        "save.err.resolveRoot",
        [
            "无法解析索引根目录",
            "無法解析索引根目錄",
            "Failed to resolve indexed root folder",
            "インデックス対象ルートフォルダを解決できません",
        ],
    ),
    (
        "save.err.rootNotDir",
        [
            "索引根路径不是目录：{0}",
            "索引根路徑不是目錄：{0}",
            "Indexed root path is not a directory: {0}",
            "インデックス対象ルートパスがディレクトリではありません：{0}",
        ],
    ),
    (
        "save.err.illegalParent",
        [
            "非法的父目录路径",
            "非法的父目錄路徑",
            "Invalid parent directory path",
            "無効な親ディレクトリパスです",
        ],
    ),
    (
        "save.err.checkCreatedDir",
        [
            "无法检查新建目录：{0}",
            "無法檢查新建目錄：{0}",
            "Failed to inspect created directory: {0}",
            "作成したディレクトリを確認できません：{0}",
        ],
    ),
    (
        "save.err.checkDir",
        [
            "无法检查目录：{0}",
            "無法檢查目錄：{0}",
            "Failed to inspect directory: {0}",
            "ディレクトリを確認できません：{0}",
        ],
    ),
    (
        "save.err.createDirPath",
        [
            "无法创建目录：{0}",
            "無法建立目錄：{0}",
            "Failed to create directory: {0}",
            "ディレクトリを作成できません：{0}",
        ],
    ),
    (
        "save.err.symlinkInPath",
        [
            "重建路径中包含符号链接：{0}",
            "重建路徑中包含符號連結：{0}",
            "Rebuild path contains a symbolic link: {0}",
            "再構築パスにシンボリックリンクが含まれています：{0}",
        ],
    ),
    (
        "save.err.parentNotDir",
        [
            "父路径中的项目不是目录：{0}",
            "父路徑中的項目不是目錄：{0}",
            "Parent path item is not a directory: {0}",
            "親パスの項目がディレクトリではありません：{0}",
        ],
    ),
    (
        "save.err.resolveParentDir",
        [
            "无法解析父目录：{0}",
            "無法解析父目錄：{0}",
            "Failed to resolve parent directory: {0}",
            "親ディレクトリを解決できません：{0}",
        ],
    ),
    (
        "save.err.parentOutsideRoot",
        [
            "父目录不在索引根目录内：{0}",
            "父目錄不在索引根目錄內：{0}",
            "Parent directory is outside the indexed root folder: {0}",
            "親ディレクトリがインデックス対象ルートフォルダの外にあります：{0}",
        ],
    ),
    (
        "op.err.locNotInRoot",
        [
            "该位置不在索引根目录中",
            "該位置不在索引根目錄中",
            "Location is not inside an indexed root folder",
            "この場所はインデックス対象ルートフォルダ内にありません",
        ],
    ),
    (
        "op.err.illegalPath",
        ["非法的路径", "非法的路徑", "Invalid path", "無効なパスです"],
    ),
    (
        "op.err.pathOutsideRoot",
        [
            "路径不在索引根目录内",
            "路徑不在索引根目錄內",
            "Path is outside the indexed root folder",
            "パスがインデックス対象ルートフォルダの外にあります",
        ],
    ),
    (
        "op.err.extNotAllowed",
        [
            "文件扩展名只能是索引设置中的类型",
            "檔案副檔名只能是索引設定中的類型",
            "File extension must be one of the indexed extensions in Settings",
            "ファイル拡張子は設定で指定したインデックス対象のみ使用できます",
        ],
    ),
    (
        "op.err.invalidDirName",
        [
            "目录名不合法",
            "目錄名稱不合法",
            "Invalid folder name",
            "フォルダ名が無効です",
        ],
    ),
    (
        "op.err.parentMissing",
        [
            "父目录不存在",
            "父目錄不存在",
            "Parent folder does not exist",
            "親フォルダが存在しません",
        ],
    ),
    (
        "op.err.alreadyExists",
        [
            "同名文件或目录已存在",
            "同名檔案或目錄已存在",
            "A file or folder with the same name already exists",
            "同名のファイルまたはフォルダが既に存在します",
        ],
    ),
    (
        "op.err.createDirFailed",
        [
            "创建目录失败：{0}",
            "建立目錄失敗：{0}",
            "Failed to create folder: {0}",
            "フォルダの作成に失敗しました：{0}",
        ],
    ),
    (
        "op.err.invalidFileName",
        [
            "文件名不合法",
            "檔案名稱不合法",
            "Invalid file name",
            "ファイル名が無効です",
        ],
    ),
    (
        "op.err.fileAlreadyExists",
        [
            "同名文件已存在",
            "同名檔案已存在",
            "A file with the same name already exists",
            "同名のファイルが既に存在します",
        ],
    ),
    (
        "op.err.createFileFailed",
        [
            "新建文件失败：{0}",
            "建立檔案失敗：{0}",
            "Failed to create file: {0}",
            "ファイルの作成に失敗しました：{0}",
        ],
    ),
    (
        "op.err.cannotDeleteRoot",
        [
            "根目录不能删除",
            "根目錄不能刪除",
            "Root folder cannot be deleted",
            "ルートフォルダは削除できません",
        ],
    ),
    (
        "op.err.notFound",
        [
            "文件或目录不存在",
            "檔案或目錄不存在",
            "File or folder does not exist",
            "ファイルまたはフォルダが存在しません",
        ],
    ),
    (
        "op.err.cannotDeleteSymlink",
        [
            "不能删除符号链接",
            "不能刪除符號連結",
            "Cannot delete symbolic links",
            "シンボリックリンクは削除できません",
        ],
    ),
    (
        "op.err.deleteFailed",
        [
            "删除失败：{0}",
            "刪除失敗：{0}",
            "Failed to delete: {0}",
            "削除に失敗しました：{0}",
        ],
    ),
    (
        "op.err.invalidName",
        ["名称不合法", "名稱不合法", "Invalid name", "名前が無効です"],
    ),
    (
        "op.err.cannotRenameRoot",
        [
            "根目录不能重命名",
            "根目錄不能重新命名",
            "Root folder cannot be renamed",
            "ルートフォルダは名前を変更できません",
        ],
    ),
    (
        "op.err.cannotRenameSymlink",
        [
            "不能重命名符号链接",
            "不能重新命名符號連結",
            "Cannot rename symbolic links",
            "シンボリックリンクの名前は変更できません",
        ],
    ),
    (
        "op.err.cannotDetermineParent",
        [
            "无法确定父目录",
            "無法確定父目錄",
            "Unable to determine parent folder",
            "親フォルダを特定できません",
        ],
    ),
    (
        "op.err.renameFailed",
        [
            "重命名失败：{0}",
            "重新命名失敗：{0}",
            "Failed to rename: {0}",
            "名前の変更に失敗しました：{0}",
        ],
    ),
    (
        "op.err.cannotMoveRoot",
        [
            "根目录不能移动",
            "根目錄不能移動",
            "Root folder cannot be moved",
            "ルートフォルダは移動できません",
        ],
    ),
    (
        "op.err.destMissing",
        [
            "目标目录不存在",
            "目標目錄不存在",
            "Destination folder does not exist",
            "移動先フォルダが存在しません",
        ],
    ),
    (
        "op.err.sourceMissing",
        [
            "源文件或目录不存在",
            "來源檔案或目錄不存在",
            "Source file or folder does not exist",
            "元のファイルまたはフォルダが存在しません",
        ],
    ),
    (
        "op.err.cannotMoveSymlink",
        [
            "不能移动符号链接",
            "不能移動符號連結",
            "Cannot move symbolic links",
            "シンボリックリンクは移動できません",
        ],
    ),
    (
        "op.err.cannotDetermineName",
        [
            "无法确定名称",
            "無法確定名稱",
            "Unable to determine name",
            "名前を特定できません",
        ],
    ),
    (
        "op.err.cannotMoveIntoSelf",
        [
            "不能把目录移动到它自己的内部",
            "不能把目錄移動到它自己的內部",
            "Cannot move a folder into itself",
            "フォルダを自分自身の内部に移動できません",
        ],
    ),
    (
        "op.err.destAlreadyExists",
        [
            "目标位置已有同名文件或目录",
            "目標位置已有同名檔案或目錄",
            "A file or folder with the same name already exists at the destination",
            "移動先に同名のファイルまたはフォルダが既に存在します",
        ],
    ),
    (
        "op.err.moveFailed",
        [
            "移动失败（跨磁盘的移动不支持）：{0}",
            "移動失敗（不支援跨磁碟移動）：{0}",
            "Failed to move (cross-device move is not supported): {0}",
            "移動に失敗しました（異なるディスク間の移動は未対応です）：{0}",
        ],
    ),
    (
        "save.deleted.title",
        [
            "源文件已不存在",
            "來源檔案已不存在",
            "Source file is missing",
            "元のファイルがありません",
        ],
    ),
    (
        "save.deleted.prompt",
        [
            "“{0}” 已被删除或移出原位置。要在原路径重新创建并保存吗？",
            "「{0}」已被刪除或移出原位置。要在原路徑重新建立並儲存嗎？",
            "“{0}” was deleted or moved from its original location. Re-create it there and save?",
            "「{0}」は削除されたか、元の場所から移動されています。元のパスに再作成して保存しますか？",
        ],
    ),
    (
        "save.deleted.recreate",
        [
            "重新保存",
            "重新儲存",
            "Re-create and save",
            "再作成して保存",
        ],
    ),
    (
        "save.deleted.parentTitle",
        [
            "原文件所在目录已不存在",
            "原檔案所在目錄已不存在",
            "The file's parent folder is missing",
            "元ファイルの親フォルダがありません",
        ],
    ),
    (
        "save.deleted.parentPrompt",
        [
            "以下目录已不存在：\n{0}\n是否逐级重建缺失目录和文件并保存？只会在索引根目录内创建。",
            "以下目錄已不存在：\n{0}\n要逐層重建缺少的目錄和檔案並儲存嗎？只會在索引根目錄內建立。",
            "This parent folder is missing:\n{0}\nRe-create the missing folders and file, then save? New folders will be created only inside the indexed root.",
            "次の親フォルダがありません：\n{0}\n不足しているフォルダとファイルを再作成して保存しますか？インデックスルート内にのみ作成します。",
        ],
    ),
    (
        "save.deleted.recreateTree",
        [
            "重建目录并保存",
            "重建目錄並儲存",
            "Re-create folders and save",
            "フォルダを再作成して保存",
        ],
    ),
    (
        "save.deleted.rootMissing",
        [
            "索引根目录已不存在，未重建文件。请先恢复或重新配置索引目录。",
            "索引根目錄已不存在，未重建檔案。請先還原或重新設定索引目錄。",
            "The indexed root no longer exists, so the file was not recreated. Restore or reconfigure the indexed root first.",
            "インデックスルートが存在しないため、ファイルを再作成しませんでした。先にルートを復元するか再設定してください。",
        ],
    ),
    (
        "save.deleted.exists",
        [
            "原路径已出现同名文件，未覆盖。请重新打开文件后再保存。",
            "原路徑已有同名檔案，未覆寫。請重新開啟檔案後再儲存。",
            "A file now exists at the original path. It was not overwritten. Reopen it before saving.",
            "元のパスに別のファイルが作成されたため、上書きしていません。再度開いてから保存してください。",
        ],
    ),
    (
        "save.deleted.conflictTitle",
        [
            "原路径已有新文件",
            "原路徑已有新檔案",
            "A new file exists at this path",
            "元のパスに新しいファイルがあります",
        ],
    ),
    (
        "save.deleted.conflict",
        [
            "“{0}” 已有另一个文件。是否用当前草稿覆盖它？",
            "「{0}」已有另一個檔案。要用目前草稿覆寫嗎？",
            "A different file now exists at “{0}”. Overwrite it with your current draft?",
            "「{0}」には別のファイルがあります。現在の下書きで上書きしますか？",
        ],
    ),
    (
        "save.deleted.overwrite",
        [
            "覆盖并保存",
            "覆寫並儲存",
            "Overwrite and save",
            "上書きして保存",
        ],
    ),
    ("file.deleted", ["已删除", "已刪除", "Deleted", "削除済み"]),
    (
        "file.replaced",
        [
            "原路径已有新文件",
            "原路徑已有新檔案",
            "Path has a different file",
            "元のパスに別のファイルがあります",
        ],
    ),
    (
        "fop.newDir",
        ["新建目录", "新增目錄", "New folder", "新規フォルダ"],
    ),
    (
        "fop.newFile",
        ["新建文件", "新增檔案", "New file", "新規ファイル"],
    ),
    ("fop.rename", ["重命名", "重新命名", "Rename", "名前の変更"]),
    ("fop.delete", ["删除", "刪除", "Delete", "削除"]),
    ("fop.ok", ["确定", "確定", "OK", "OK"]),
    (
        "fop.invalid",
        [
            "名称不合法",
            "名稱不合法",
            "Invalid name",
            "名前が正しくありません",
        ],
    ),
    (
        "fop.badExt",
        [
            "扩展名只能是：{0}",
            "副檔名只能是：{0}",
            "Extension must be one of: {0}",
            "拡張子は {0} のいずれかにしてください",
        ],
    ),
    (
        "fop.exists",
        [
            "同名文件或目录已存在",
            "同名檔案或目錄已存在",
            "An item with this name already exists",
            "同名のファイルまたはフォルダが既にあります",
        ],
    ),
    (
        "fop.fail",
        [
            "操作失败：{0}",
            "操作失敗：{0}",
            "Operation failed: {0}",
            "操作に失敗しました：{0}",
        ],
    ),
    (
        "fop.delMsg",
        [
            "确定删除“{0}”？此操作不可恢复。",
            "確定刪除「{0}」？此操作無法復原。",
            "Delete “{0}”? This cannot be undone.",
            "「{0}」を削除しますか？この操作は元に戻せません。",
        ],
    ),
    (
        "fop.delMsgDir",
        [
            "确定删除目录“{0}”及其中的全部内容？此操作不可恢复。",
            "確定刪除目錄「{0}」及其中的全部內容？此操作無法復原。",
            "Delete the folder “{0}” and everything in it? This cannot be undone.",
            "フォルダ「{0}」と中身をすべて削除しますか？この操作は元に戻せません。",
        ],
    ),
    ("list.name", ["名称", "名稱", "Name", "名前"]),
    ("list.type", ["类型", "類型", "Type", "種類"]),
    (
        "crumb.copy",
        ["复制路径", "複製路徑", "Copy path", "パスをコピー"],
    ),
    (
        "crumb.copied",
        ["已复制", "已複製", "Copied", "コピーしました"],
    ),
    (
        "crumb.copyFail",
        [
            "复制失败",
            "複製失敗",
            "Copy failed",
            "コピーに失敗しました",
        ],
    ),
    (
        "code.copy",
        ["复制代码", "複製程式碼", "Copy code", "コードをコピー"],
    ),
    (
        "code.copied",
        [
            "代码已复制",
            "程式碼已複製",
            "Code copied",
            "コードをコピーしました",
        ],
    ),
    (
        "code.copyFail",
        [
            "复制代码失败",
            "複製程式碼失敗",
            "Could not copy code",
            "コードをコピーできませんでした",
        ],
    ),
    (
        "list.created",
        ["创建时间", "建立時間", "Created", "作成日時"],
    ),
    (
        "list.modified",
        ["修改时间", "修改時間", "Modified", "更新日時"],
    ),
    (
        "list.sortHint",
        [
            "点击排序（再次点击切换升序/降序）",
            "點擊排序（再次點擊切換升序/降序）",
            "Click to sort (click again to reverse)",
            "クリックで並べ替え（もう一度で逆順）",
        ],
    ),
    ("list.noTime", ["—", "—", "—", "—"]),
    (
        "list.size",
        [
            "大小 / 项目数",
            "大小 / 項目數",
            "Size / Items",
            "サイズ / 項目数",
        ],
    ),
    (
        "list.up",
        ["返回上级", "返回上層", "Parent folder", "上の階層へ"],
    ),
    ("list.folder", ["文件夹", "資料夾", "Folder", "フォルダ"]),
    ("list.file", ["文件", "檔案", "File", "ファイル"]),
    ("list.items", ["{0} 项", "{0} 項", "{0} items", "{0} 項目"]),
    (
        "list.empty",
        [
            "（空目录）",
            "（空目錄）",
            "(empty folder)",
            "（空のフォルダ）",
        ],
    ),
    (
        "list.favEmpty",
        [
            "（暂无收藏：打开文档后点击右侧「☆ 收藏」）",
            "（尚無收藏：開啟文件後點擊右側「☆ 收藏」）",
            "(No favorites yet: open a document and click “☆ Favorite” on the right)",
            "（お気に入りはありません：ドキュメントを開き、右側の「☆ お気に入り」を押してください）",
        ],
    ),
    (
        "list.recentEmpty",
        [
            "（暂无最近浏览）",
            "（尚無最近瀏覽）",
            "(No recent documents)",
            "（最近閲覧はありません）",
        ],
    ),
    (
        "view.loading",
        ["加载中…", "載入中…", "Loading…", "読み込み中…"],
    ),
    (
        "view.unsupported",
        [
            "无法显示该文件。",
            "無法顯示此檔案。",
            "This file cannot be displayed.",
            "このファイルは表示できません。",
        ],
    ),
    (
        "view.failed",
        ["无法打开", "無法開啟", "Cannot open", "開けません"],
    ),
    (
        "view.openErr",
        [
            "无法打开：{0}\n（文件已删除、移动，或不在当前索引范围内）",
            "無法開啟：{0}\n（檔案已刪除、移動，或不在目前索引範圍內）",
            "Cannot open: {0}\n(The file was deleted or moved, or is outside the index.)",
            "開けません：{0}\n（ファイルが削除・移動されたか、インデックスの範囲外です）",
        ],
    ),
    (
        "view.innerErr",
        [
            "无法在查看器中打开：{0}\n（文件不在索引范围内：可能不在根目录下，或扩展名不在索引列表中）",
            "無法在檢視器中開啟：{0}\n（檔案不在索引範圍內：可能不在根目錄下，或副檔名不在索引清單中）",
            "Cannot open in the viewer: {0}\n(The file is outside the index: it may not be under a root folder, or its extension is not indexed.)",
            "ビューアで開けません：{0}\n（インデックスの範囲外です：ルートフォルダの外にあるか、拡張子が対象外です）",
        ],
    ),
    (
        "meta",
        [
            "{0} 个文件 · {1} 个目录 · 已嵌入 {2} 个文本 · 索引于 {3}",
            "{0} 個檔案 · {1} 個目錄 · 已嵌入 {2} 個文字 · 索引於 {3}",
            "{0} files · {1} folders · {2} text files embedded · indexed {3}",
            "{0} 件のファイル · {1} 個のフォルダ · 埋め込み {2} 件 · インデックス {3}",
        ],
    ),
    (
        "scan.active",
        [
            "后台扫描中 · 已检查 {0} 项",
            "背景掃描中 · 已檢查 {0} 項",
            "Background scan · {0} items checked",
            "バックグラウンドでスキャン中 · {0} 項目を確認",
        ],
    ),
    (
        "scan.done",
        [
            "后台扫描完成 · 共检查 {0} 项",
            "背景掃描完成 · 共檢查 {0} 項",
            "Background scan complete · {0} items checked",
            "バックグラウンドスキャン完了 · {0} 項目を確認",
        ],
    ),
    (
        "scan.failed",
        [
            "后台扫描中断，稍后自动重试",
            "背景掃描中斷，稍後自動重試",
            "Background scan interrupted; retrying shortly",
            "バックグラウンドスキャンが中断しました。まもなく再試行します",
        ],
    ),
    // ---- 设置窗口 ----
    ("s.title", ["设置", "設定", "Settings", "設定"]),
    (
        "s.section.label",
        [
            "设置分类",
            "設定分類",
            "Settings categories",
            "設定カテゴリ",
        ],
    ),
    (
        "s.section.indexing",
        [
            "索引与扫描",
            "索引與掃描",
            "Indexing and scanning",
            "インデックスとスキャン",
        ],
    ),
    (
        "s.section.application",
        [
            "界面与应用行为",
            "介面與應用程式行為",
            "Appearance and behavior",
            "表示とアプリの動作",
        ],
    ),
    (
        "s.section.data",
        [
            "日志与历史记录",
            "日誌與歷史紀錄",
            "Logs and history",
            "ログと履歴",
        ],
    ),
    (
        "s.roots",
        [
            "索引根目录",
            "索引根目錄",
            "Index folders",
            "インデックスフォルダ",
        ],
    ),
    (
        "s.roots.add",
        [
            "+ 添加目录",
            "+ 新增目錄",
            "+ Add folder",
            "+ フォルダを追加",
        ],
    ),
    (
        "s.roots.hint",
        [
            "最多 {0} 个。修改后将立即重新索引，并刷新主窗口。",
            "最多 {0} 個。修改後將立即重新索引，並重新整理主視窗。",
            "Up to {0}. Changes re-index immediately and refresh the main window.",
            "最大 {0} 件。変更後すぐに再インデックスし、メインウィンドウを更新します。",
        ],
    ),
    (
        "s.roots.empty",
        [
            "尚未添加索引目录，点击“添加目录”选择。",
            "尚未新增索引目錄，點擊「新增目錄」選擇。",
            "No index folders yet. Click “Add folder” to choose one.",
            "インデックスフォルダはありません。「フォルダを追加」から選択してください。",
        ],
    ),
    (
        "s.roots.duplicate",
        [
            "该目录已在索引列表中。",
            "此目錄已在索引清單中。",
            "This folder is already in the index list.",
            "このフォルダは既に追加されています。",
        ],
    ),
    ("s.pick", ["选择…", "選擇…", "Choose…", "選択…"]),
    (
        "s.remove",
        [
            "移除此目录",
            "移除此目錄",
            "Remove this folder",
            "このフォルダを削除",
        ],
    ),
    (
        "s.interval",
        [
            "定时检查间隔（分钟）",
            "定時檢查間隔（分鐘）",
            "Check interval (minutes)",
            "定期チェック間隔（分）",
        ],
    ),
    (
        "s.interval.hint",
        [
            "最小 10 分钟。每次检查只比较文件指纹，有变化才重新索引。",
            "最少 10 分鐘。每次檢查只比對檔案指紋，有變化才重新索引。",
            "Minimum 10 minutes. Each check only compares file fingerprints and re-indexes on changes.",
            "最短 10 分。チェックではファイルの指紋のみ比較し、変更があった場合に再インデックスします。",
        ],
    ),
    ("s.theme", ["主题", "主題", "Theme", "テーマ"]),
    (
        "s.theme.auto",
        ["跟随系统", "跟隨系統", "System", "システムに従う"],
    ),
    ("s.theme.light", ["浅色", "淺色", "Light", "ライト"]),
    ("s.theme.dark", ["深色", "深色", "Dark", "ダーク"]),
    ("s.lang", ["界面语言", "介面語言", "Language", "表示言語"]),
    (
        "s.lang.auto",
        ["跟随系统", "跟隨系統", "System", "システムに従う"],
    ),
    (
        "s.lang.hint",
        [
            "修改后立即生效。",
            "變更後立即生效。",
            "Takes effect immediately.",
            "変更後すぐに反映されます。",
        ],
    ),
    (
        "s.closeBehavior",
        [
            "关闭按钮行为",
            "關閉按鈕行為",
            "When the close button is clicked",
            "閉じるボタンをクリックしたとき",
        ],
    ),
    (
        "s.closeBehavior.exit",
        ["退出程序", "結束程式", "Quit the app", "アプリを終了"],
    ),
    (
        "s.closeBehavior.background",
        [
            "后台运行（托盘图标）",
            "在背景執行（系統匣圖示）",
            "Keep running in the background (tray icon)",
            "バックグラウンドで実行（トレイアイコン）",
        ],
    ),
    (
        "s.closeBehavior.hint",
        [
            "后台运行时可通过托盘图标重新打开或退出程序。",
            "在背景執行時，可透過系統匣圖示重新開啟或結束程式。",
            "Use the tray icon to reopen or quit the app while it runs in the background.",
            "バックグラウンド実行中は、トレイアイコンから再表示または終了できます。",
        ],
    ),
    (
        "s.checkUpdates",
        [
            "自动检查更新",
            "自動檢查更新",
            "Check for updates automatically",
            "更新を自動確認",
        ],
    ),
    (
        "s.checkUpdates.hint",
        [
            "启用后在启动时及之后每 24 小时查询 GitHub Releases；请求包含当前版本和常规网络连接信息，不会上传本地文件或路径。",
            "啟用後會在啟動時及之後每 24 小時查詢 GitHub Releases；請求包含目前版本和一般網路連線資訊，不會上傳本機檔案或路徑。",
            "When enabled, checks GitHub Releases at startup and every 24 hours. The request includes the app version and standard connection metadata; no local files or paths are sent.",
            "有効にすると、起動時と以後24時間ごとに GitHub Releases を確認します。アプリのバージョンと通常の接続情報を送信しますが、ローカルのファイルやパスは送信しません。",
        ],
    ),
    (
        "tray.open",
        ["显示窗口", "顯示視窗", "Show window", "ウィンドウを表示"],
    ),
    ("tray.settings", ["设置", "設定", "Settings", "設定"]),
    (
        "tray.about",
        [
            "关于 DocGrove",
            "關於 DocGrove",
            "About DocGrove",
            "DocGrove について",
        ],
    ),
    ("tray.quit", ["退出", "結束", "Quit", "終了"]),
    (
        "tray.checkUpdates",
        ["检查更新", "檢查更新", "Check for updates", "更新を確認"],
    ),
    (
        "tray.checking",
        [
            "正在检查更新…",
            "正在檢查更新…",
            "Checking for updates…",
            "更新を確認中…",
        ],
    ),
    (
        "tray.updateAvailable",
        [
            "有新版本：v{0}",
            "有新版本：v{0}",
            "Update available: v{0}",
            "新しいバージョン：v{0}",
        ],
    ),
    (
        "tray.upToDate",
        [
            "已是最新版本",
            "已是最新版本",
            "Up to date",
            "最新バージョンです",
        ],
    ),
    (
        "tray.updateUnknown",
        [
            "尚未检查更新",
            "尚未檢查更新",
            "Update status unknown",
            "更新状況は未確認です",
        ],
    ),
    (
        "about.title",
        [
            "关于 DocGrove",
            "關於 DocGrove",
            "About DocGrove",
            "DocGrove について",
        ],
    ),
    (
        "about.description",
        [
            "DocGrove — 本地文档浏览与索引工具",
            "DocGrove — 本機文件瀏覽與索引工具",
            "DocGrove — a local document viewer and indexer",
            "DocGrove — ローカル文書の閲覧・インデックスツール",
        ],
    ),
    (
        "about.update.notChecked",
        [
            "尚未检查更新。",
            "尚未檢查更新。",
            "Updates have not been checked yet.",
            "更新はまだ確認されていません。",
        ],
    ),
    (
        "about.update.checking",
        [
            "正在检查更新…",
            "正在檢查更新…",
            "Checking for updates…",
            "更新を確認中…",
        ],
    ),
    (
        "about.update.current",
        [
            "当前已是最新版本。",
            "目前已是最新版本。",
            "You are using the latest version.",
            "最新バージョンを使用しています。",
        ],
    ),
    (
        "about.update.available",
        [
            "新版本 v{0} 可用，请从托盘菜单打开下载页面。",
            "新版本 v{0} 已推出，請從系統匣選單開啟下載頁面。",
            "Version v{0} is available. Open its release page from the tray menu.",
            "新しい v{0} が利用できます。トレイメニューからリリースページを開いてください。",
        ],
    ),
    (
        "about.update.failed",
        [
            "检查更新失败，请稍后重试。",
            "檢查更新失敗，請稍後重試。",
            "Could not check for updates. Try again later.",
            "更新を確認できませんでした。後でもう一度お試しください。",
        ],
    ),
    (
        "s.maxsize",
        [
            "单文件嵌入内容上限（KB）",
            "單一檔案嵌入內容上限（KB）",
            "Max embedded size per file (KB)",
            "1ファイルの埋め込み上限（KB）",
        ],
    ),
    (
        "s.maxsize.hint",
        [
            "超过该大小的文件只列出，不显示内容。",
            "超過此大小的檔案只列出，不顯示內容。",
            "Files larger than this are listed without content.",
            "このサイズを超えるファイルは一覧表示のみで、内容は表示しません。",
        ],
    ),
    (
        "s.exts",
        [
            "索引的文件扩展名",
            "索引的檔案副檔名",
            "File extensions to index",
            "インデックスする拡張子",
        ],
    ),
    (
        "s.exts.hint",
        [
            "逗号分隔，例如 md, html, txt。只有这些扩展名的文件会被索引。",
            "以逗號分隔，例如 md, html, txt。只有這些副檔名的檔案會被索引。",
            "Comma-separated, e.g. md, html, txt. Only files with these extensions are indexed.",
            "カンマ区切り（例: md, html, txt）。この拡張子のファイルだけをインデックスします。",
        ],
    ),
    (
        "s.exclude",
        [
            "额外排除的目录名",
            "額外排除的目錄名稱",
            "Additional excluded directory names",
            "追加で除外するディレクトリ名",
        ],
    ),
    (
        "s.exclude.hint",
        [
            "每行一个名称，匹配任意层级的同名目录；最多 100 个。默认排除项不计入。",
            "每行一個名稱，符合任意層級的同名目錄；最多 100 個。預設排除項不計入。",
            "One name per line; matching directories are excluded at any depth. Up to 100, in addition to the built-in exclusions.",
            "1行に1つ入力します。すべての階層で同名のディレクトリを除外します。既定の除外項目とは別に最大100個です。",
        ],
    ),
    (
        "s.exclude.count",
        ["{0}/{1}", "{0}/{1}", "{0}/{1}", "{0}/{1}"],
    ),
    (
        "s.exclude.limit",
        [
            "额外排除目录最多 {0} 个。",
            "額外排除目錄最多 {0} 個。",
            "You can add up to {0} excluded directories.",
            "追加できる除外ディレクトリは最大 {0} 個です。",
        ],
    ),
    (
        "s.logdir",
        ["日志目录", "日誌目錄", "Log folder", "ログフォルダ"],
    ),
    (
        "s.logdir.system",
        ["系统默认", "系統預設", "System default", "システム既定"],
    ),
    ("s.logdir.custom", ["自定义", "自訂", "Custom", "カスタム"]),
    (
        "s.logdir.empty",
        [
            "请选择或填写日志目录",
            "請選擇或填寫日誌目錄",
            "Choose or enter a log folder.",
            "ログフォルダを選択または入力してください。",
        ],
    ),
    (
        "s.logdir.hint",
        [
            "系统默认使用上方显示的目录。自定义时目录必须可写，没有权限时会提示重新选择。",
            "系統預設使用上方顯示的目錄。自訂時目錄必須可寫，沒有權限時會提示重新選擇。",
            "The default uses the folder shown above. A custom folder must be writable; you will be asked to pick another one if it is not.",
            "既定は上に表示されたフォルダを使用します。カスタムの場合は書き込み可能なフォルダが必要です。権限がない場合は別のフォルダを選択するよう促されます。",
        ],
    ),
    (
        "s.recent",
        [
            "最近浏览数量",
            "最近瀏覽數量",
            "Recent list size",
            "最近閲覧の件数",
        ],
    ),
    (
        "s.recent.hint",
        [
            "超出数量时移除最早的记录（1–1000，默认 100）。",
            "超出數量時移除最早的紀錄（1–1000，預設 100）。",
            "When exceeded, the oldest entries are removed (1–1000, default 100).",
            "件数を超えると古い履歴から削除されます（1〜1000、既定 100）。",
        ],
    ),
    ("s.cancel", ["取消", "取消", "Cancel", "キャンセル"]),
    (
        "s.save",
        ["保存并应用", "儲存並套用", "Save and apply", "保存して適用"],
    ),
    ("s.saving", ["保存中…", "儲存中…", "Saving…", "保存中…"]),
    // ---- 占位页、弹窗、托盘外的窗口文字 ----
    (
        "placeholder",
        [
            "尚未设置索引根目录。<br>请点击右上角 ⚙ 设置，选择要索引的文件夹。",
            "尚未設定索引根目錄。<br>請點擊右上角 ⚙ 設定，選擇要索引的資料夾。",
            "No index folder is set.<br>Click ⚙ at the top right to choose the folders to index.",
            "インデックスするフォルダが未設定です。<br>右上の ⚙ から設定してください。",
        ],
    ),
    (
        "dlg.logDirNotWritable",
        [
            "日志目录没有写入权限：\n{0}\n\n请选择一个可写的目录。",
            "日誌目錄沒有寫入權限：\n{0}\n\n請選擇一個可寫的目錄。",
            "The log folder is not writable:\n{0}\n\nPlease choose a folder you can write to.",
            "ログフォルダに書き込み権限がありません：\n{0}\n\n書き込み可能なフォルダを選択してください。",
        ],
    ),
    (
        "dlg.startFail",
        [
            "启动失败：\n{0}",
            "啟動失敗：\n{0}",
            "Failed to start:\n{0}",
            "起動に失敗しました：\n{0}",
        ],
    ),
    // ---- 文件提示（显示在内容区） ----
    (
        "note.large",
        [
            "文件过大（{0} 字节，超过大小上限），未嵌入内容。",
            "檔案過大（{0} 位元組，超過大小上限），未嵌入內容。",
            "File too large ({0} bytes, above the size limit); content not embedded.",
            "ファイルが大きすぎます（{0} バイト、上限超過）。内容は埋め込みません。",
        ],
    ),
    (
        "note.readFail",
        [
            "读取失败：{0}",
            "讀取失敗：{0}",
            "Read failed: {0}",
            "読み込みに失敗しました：{0}",
        ],
    ),
    (
        "note.binary",
        [
            "二进制文件，不显示内容。",
            "二進位檔案，不顯示內容。",
            "Binary file; content not shown.",
            "バイナリファイルのため内容は表示しません。",
        ],
    ),
    (
        "note.encodingUnknown",
        [
            "无法识别文本编码，未显示内容。",
            "無法辨識文字編碼，未顯示內容。",
            "Text encoding could not be identified; content not shown.",
            "文字コードを判定できないため、内容を表示しません。",
        ],
    ),
    // ---- 设置校验错误 ----
    (
        "err.logDirNotWritable",
        [
            "日志目录不可写：{0}，请选择其他目录",
            "日誌目錄不可寫：{0}，請選擇其他目錄",
            "Log folder is not writable: {0}. Please choose another folder.",
            "ログフォルダに書き込めません：{0}。別のフォルダを選択してください。",
        ],
    ),
    (
        "err.noRoot",
        [
            "请至少选择一个索引根目录",
            "請至少選擇一個索引根目錄",
            "Choose at least one index folder.",
            "インデックスするフォルダを1つ以上選択してください。",
        ],
    ),
    (
        "err.rootMissing",
        [
            "根目录不存在或无法访问：{0}",
            "根目錄不存在或無法存取：{0}",
            "Folder not found or not accessible: {0}",
            "フォルダが存在しないか、アクセスできません：{0}",
        ],
    ),
    (
        "err.excludeCount",
        [
            "额外排除目录最多 {0} 个。",
            "額外排除目錄最多 {0} 個。",
            "You can add up to {0} excluded directories.",
            "追加できる除外ディレクトリは最大 {0} 個です。",
        ],
    ),
    (
        "err.excludeName",
        [
            "排除项必须是目录名，不能包含路径分隔符或控制字符。",
            "排除項必須是目錄名稱，不能包含路徑分隔符或控制字元。",
            "Each exclusion must be a directory name without path separators or control characters.",
            "除外項目はパス区切り文字や制御文字を含まないディレクトリ名にしてください。",
        ],
    ),
    (
        "err.rootNotDir",
        [
            "根目录不是目录：{0}",
            "根目錄不是資料夾：{0}",
            "Not a folder: {0}",
            "フォルダではありません：{0}",
        ],
    ),
    (
        "err.rootsMax",
        [
            "索引根目录最多 {0} 个（当前 {1}）",
            "索引根目錄最多 {0} 個（目前 {1}）",
            "At most {0} index folders (currently {1}).",
            "インデックスフォルダは最大 {0} 件です（現在 {1} 件）。",
        ],
    ),
    (
        "err.interval",
        [
            "索引间隔不能小于 {0} 分钟（当前 {1}）",
            "索引間隔不能小於 {0} 分鐘（目前 {1}）",
            "The interval must be at least {0} minutes (currently {1}).",
            "間隔は {0} 分以上にしてください（現在 {1} 分）。",
        ],
    ),
    (
        "err.theme",
        [
            "主题只能是 auto / light / dark",
            "主題只能是 auto / light / dark",
            "Theme must be auto, light or dark.",
            "テーマは auto / light / dark のいずれかです。",
        ],
    ),
    (
        "err.maxSize",
        [
            "单文件嵌入上限必须大于 0",
            "單一檔案嵌入上限必須大於 0",
            "The size limit must be greater than 0.",
            "上限は 0 より大きくしてください。",
        ],
    ),
    (
        "err.recent",
        [
            "最近浏览数量必须在 1–{0} 之间（当前 {1}）",
            "最近瀏覽數量必須在 1–{0} 之間（目前 {1}）",
            "The recent list size must be between 1 and {0} (currently {1}).",
            "件数は 1〜{0} の範囲で指定してください（現在 {1}）。",
        ],
    ),
    (
        "err.language",
        [
            "界面语言只能是 auto / zh-CN / zh-TW / en / ja",
            "介面語言只能是 auto / zh-CN / zh-TW / en / ja",
            "Language must be auto, zh-CN, zh-TW, en or ja.",
            "表示言語は auto / zh-CN / zh-TW / en / ja のいずれかです。",
        ],
    ),
    (
        "err.closeBehavior",
        [
            "关闭按钮行为只能是 exit 或 background",
            "關閉按鈕行為只能是 exit 或 background",
            "Close behavior must be exit or background.",
            "閉じるボタンの動作は exit または background にしてください。",
        ],
    ),
    (
        "s.logLevel",
        ["日志级别", "日誌級別", "Log level", "ログレベル"],
    ),
    (
        "s.logLevel.hint",
        [
            "只记录不低于所选级别的日志。调试级别还会记录页面操作等详细信息。",
            "只記錄不低於所選級別的日誌。除錯級別還會記錄頁面操作等詳細資訊。",
            "Only messages at or above the selected level are written. Debug also records detailed page operations.",
            "選択したレベル以上のログのみ記録します。デバッグでは画面操作などの詳細も記録します。",
        ],
    ),
    ("s.logLevel.error", ["错误", "錯誤", "Error", "エラー"]),
    ("s.logLevel.warn", ["警告", "警告", "Warning", "警告"]),
    ("s.logLevel.info", ["信息", "資訊", "Info", "情報"]),
    ("s.logLevel.debug", ["调试", "除錯", "Debug", "デバッグ"]),
    (
        "s.logTiming",
        ["计时日志", "計時日誌", "Timing log", "タイミングログ"],
    ),
    (
        "s.logTiming.hint",
        [
            "记录启动阶段、页面生成和后台扫描的耗时，用于性能排查。",
            "記錄啟動階段、頁面產生與背景掃描的耗時，用於效能排查。",
            "Records how long startup stages, page generation and background scans take, for performance analysis.",
            "起動段階、ページ生成、バックグラウンドスキャンの所要時間を記録します。性能調査用です。",
        ],
    ),
    (
        "err.logLevel",
        [
            "日志级别无效：{0}（可选 error、warn、info、debug）",
            "日誌級別無效：{0}（可選 error、warn、info、debug）",
            "Invalid log level: {0} (use error, warn, info or debug)",
            "ログレベルが無効です: {0}（error、warn、info、debug のいずれか）",
        ],
    ),
    (
        "editor.lineNumbers",
        ["显示行号", "顯示行號", "Line numbers", "行番号を表示"],
    ),
    (
        "err.extNotText",
        [
            "不是文本文件的扩展名，无法配置: {0}",
            "不是文字檔的副檔名，無法設定: {0}",
            "Not a text file extension, cannot be configured: {0}",
            "テキストファイルの拡張子ではないため設定できません: {0}",
        ],
    ),
    (
        "err.extChars",
        [
            "扩展名含非法字符: {0}",
            "副檔名含非法字元: {0}",
            "Extension contains invalid characters: {0}",
            "拡張子に使用できない文字が含まれています: {0}",
        ],
    ),
    (
        "err.extEmpty",
        [
            "索引扩展名不能为空（例如 md,html,txt）",
            "索引副檔名不能為空（例如 md,html,txt）",
            "Index extensions cannot be empty (e.g. md,html,txt)",
            "インデックス対象の拡張子を入力してください（例: md,html,txt）",
        ],
    ),
    (
        "err.generic",
        [
            "操作失败，详细信息请查看日志",
            "操作失敗，詳細資訊請參閱日誌",
            "Operation failed. See the log for details.",
            "操作に失敗しました。詳細はログを確認してください。",
        ],
    ),
    (
        "err.internal",
        ["内部错误", "內部錯誤", "Internal error", "内部エラー"],
    ),
    (
        "err.database",
        [
            "数据库不可用",
            "資料庫無法使用",
            "Database unavailable",
            "データベースが利用できません",
        ],
    ),
    (
        "err.unknownOp",
        [
            "未知操作：{0}",
            "未知操作：{0}",
            "Unknown operation: {0}",
            "不明な操作: {0}",
        ],
    ),
    (
        "err.badRequest",
        [
            "请求格式错误",
            "請求格式錯誤",
            "Malformed request",
            "リクエストの形式が正しくありません",
        ],
    ),
    (
        "err.postOnly",
        [
            "只支持 POST",
            "僅支援 POST",
            "Only POST is supported",
            "POST のみ対応しています",
        ],
    ),
    (
        "err.outsideIndex",
        [
            "路径不属于任何索引目录",
            "路徑不屬於任何索引目錄",
            "Path does not belong to any index root",
            "パスはどのインデックス対象フォルダーにも属していません",
        ],
    ),
    (
        "err.formField",
        [
            "表单缺少字段 {0}",
            "表單缺少欄位 {0}",
            "Missing form field {0}",
            "フォームの項目がありません: {0}",
        ],
    ),
    (
        "err.intervalInt",
        [
            "定时检查间隔必须是整数（分钟）",
            "定時檢查間隔必須是整數（分鐘）",
            "Check interval must be an integer (minutes)",
            "チェック間隔は整数（分）で指定してください",
        ],
    ),
    (
        "err.embedInt",
        [
            "单文件嵌入上限必须是整数（KB）",
            "單檔嵌入上限必須是整數（KB）",
            "Single-file embed limit must be an integer (KB)",
            "単一ファイルの埋め込み上限は整数（KB）で指定してください",
        ],
    ),
    (
        "err.recentInt",
        [
            "最近浏览数量必须是整数",
            "最近瀏覽數量必須是整數",
            "Recent item count must be an integer",
            "最近表示の件数は整数で指定してください",
        ],
    ),
    (
        "err.invalidDir",
        [
            "无效的目录路径",
            "無效的目錄路徑",
            "Invalid directory path",
            "無効なフォルダーのパスです",
        ],
    ),
    (
        "err.invalidFile",
        [
            "无效的文件路径",
            "無效的檔案路徑",
            "Invalid file path",
            "無効なファイルのパスです",
        ],
    ),
    (
        "err.notDir",
        [
            "不是目录",
            "不是目錄",
            "Not a directory",
            "フォルダーではありません",
        ],
    ),
    (
        "err.notIndexable",
        [
            "不是可索引的文件",
            "不是可索引的檔案",
            "Not an indexable file",
            "インデックス対象のファイルではありません",
        ],
    ),
];

/// 带翻译键的错误：界面显示时按当前语言翻译，日志中使用英文
#[derive(Debug)]
pub struct KeyedError {
    pub key: &'static str,
    pub args: Vec<String>,
}

impl std::fmt::Display for KeyedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let args: Vec<&str> = self.args.iter().map(String::as_str).collect();
        f.write_str(&trf(Lang::En, self.key, &args))
    }
}

impl std::error::Error for KeyedError {}

/// 创建带翻译键的错误
pub fn keyed_error(key: &'static str, args: &[&str]) -> anyhow::Error {
    anyhow::Error::new(KeyedError {
        key,
        args: args.iter().map(|a| a.to_string()).collect(),
    })
}

/// 返回给界面（网页、设置窗口、对话框）显示的错误文本，已按语言翻译。
/// 没有对应翻译键的内部错误显示通用提示；具体原因只写入日志。
pub fn ui_error_text(lang: Lang, err: &anyhow::Error) -> String {
    if let Some(keyed) = err.downcast_ref::<KeyedError>() {
        let args: Vec<&str> = keyed.args.iter().map(String::as_str).collect();
        return trf(lang, keyed.key, &args);
    }
    if let Some(localized) = err.downcast_ref::<crate::save::LocalizedError>() {
        return localized.ui.clone();
    }
    tr(lang, "err.generic").to_string()
}

/// 取得某语言的文本；找不到键时返回键本身
pub fn tr(lang: Lang, key: &str) -> &'static str {
    let idx = match lang {
        Lang::ZhCn => 0,
        Lang::ZhTw => 1,
        Lang::En => 2,
        Lang::Ja => 3,
    };
    STRINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v[idx])
        .unwrap_or_else(|| Box::leak(key.to_string().into_boxed_str()))
}

/// 取得文本并替换占位符 {0}、{1}…
pub fn trf(lang: Lang, key: &str, args: &[&str]) -> String {
    let mut s = tr(lang, key).to_string();
    for (i, a) in args.iter().enumerate() {
        s = s.replace(&format!("{{{i}}}"), a);
    }
    s
}

/// 某语言的全部文本（写入页面数据，供 JS 使用）
pub fn table(lang: Lang) -> BTreeMap<&'static str, &'static str> {
    STRINGS.iter().map(|(k, _)| (*k, tr(lang, k))).collect()
}

#[cfg(test)]
mod locale_tests {
    use super::*;

    #[test]
    fn supported_system_languages_are_used() {
        assert_eq!(Lang::from_locale("zh-Hans-CN"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("zh-CN"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("zh"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("zh-SG"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("zh-Hant-TW"), Lang::ZhTw);
        assert_eq!(Lang::from_locale("zh_TW"), Lang::ZhTw);
        assert_eq!(Lang::from_locale("zh-HK"), Lang::ZhTw);
        assert_eq!(Lang::from_locale("ja-JP"), Lang::Ja);
        assert_eq!(Lang::from_locale("en-US"), Lang::En);
        assert_eq!(Lang::from_locale("en_GB"), Lang::En);
    }

    #[test]
    fn unsupported_system_languages_fall_back_to_english() {
        assert_eq!(Lang::from_locale("fr-FR"), Lang::En);
        assert_eq!(Lang::from_locale("de-DE"), Lang::En);
        assert_eq!(Lang::from_locale("ko-KR"), Lang::En);
        assert_eq!(Lang::from_locale("ru"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
        assert_eq!(Lang::from_locale("C"), Lang::En);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_system_locales() {
        assert_eq!(Lang::from_locale("zh-Hans-CN"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("zh_CN"), Lang::ZhCn);
        assert_eq!(Lang::from_locale("zh-Hant-TW"), Lang::ZhTw);
        assert_eq!(Lang::from_locale("zh-HK"), Lang::ZhTw);
        assert_eq!(Lang::from_locale("ja-JP"), Lang::Ja);
        assert_eq!(Lang::from_locale("en-US"), Lang::En);
        assert_eq!(Lang::from_locale("fr-FR"), Lang::En);
    }

    #[test]
    fn every_key_has_four_translations() {
        for (k, v) in STRINGS {
            assert!(v.iter().all(|s| !s.is_empty()), "empty translation for {k}");
        }
        assert_eq!(trf(Lang::En, "list.items", &["3"]), "3 items");
        assert_eq!(trf(Lang::Ja, "list.items", &["3"]), "3 項目");
    }
}

#[cfg(test)]
mod ui_key_tests {
    use super::*;

    /// 页面中 data-i18n 与 T("...") 使用的每个键都必须有翻译，否则界面会直接显示键名
    #[test]
    fn every_ui_key_used_by_pages_is_translated() {
        let sources = [include_str!("settings.html"), include_str!("template.html")];
        for text in sources {
            for key in keys_in(text) {
                let shown = tr(Lang::En, &key);
                assert_ne!(shown, key, "缺少翻译键: {key}");
            }
        }
    }

    fn keys_in(text: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for marker in ["data-i18n=\"", "T(\""] {
            let mut rest = text;
            while let Some(pos) = rest.find(marker) {
                rest = &rest[pos + marker.len()..];
                if let Some(end) = rest.find('"') {
                    let key = &rest[..end];
                    if key.starts_with("s.")
                        || key.starts_with("err.")
                        || key.starts_with("dlg.")
                        || key.starts_with("tray.")
                        || key.starts_with("about.")
                    {
                        keys.push(key.to_string());
                    }
                }
            }
        }
        keys.sort();
        keys.dedup();
        keys
    }
}
