use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, ValueEnum};
use serde::{Deserialize, Serialize};

use crate::LogLevel;
use crate::i18n::{self, Lang, keyed_error};

pub const MIN_INTERVAL_MIN: u64 = 10;
pub const DEFAULT_INTERVAL_MIN: u64 = 60;
pub const DEFAULT_MAX_SIZE_KB: u64 = 512;
/// 最近浏览默认保留数量，及允许的最大值
pub const DEFAULT_RECENT_MAX: usize = 100;
pub const MAX_RECENT_MAX: usize = 1000;
/// 索引根目录的最多个数
pub const MAX_ROOTS: usize = 50;
/// 用户可配置的额外排除目录名最多个数（默认排除项不计入）
pub const MAX_EXTRA_EXCLUDES: usize = 100;
pub const CONFIG_FILE_NAME: &str = "docgrove.toml";
/// 更名前的默认配置文件名：默认位置没有新配置文件而存在旧文件时复制一次
const LEGACY_CONFIG_FILE_NAME: &str = "docdesk.toml";
pub const OUTPUT_FILE_NAME: &str = "docgrove.html";

pub const DEFAULT_EXCLUDE: &[&str] = &[
    ".git",
    ".gitnexus",
    "node_modules",
    "__pycache__",
    ".DS_Store",
    ".venv",
    "target",
];

/// 默认索引的文件扩展名（不含点，小写）
pub const DEFAULT_EXTENSIONS: &[&str] = &[
    "md", "htm", "html", "txt", "csv", "py", "yaml", "yml", "json",
];

/// 允许作为文本处理的扩展名（不含点，小写）。扩展名配置只能选这里的类型，
/// 保存端的普通文本写回也使用同一份白名单。
pub const TEXT_EXTENSIONS: &[&str] = &[
    "md", "markdown", "htm", "html", "txt", "text", "log", "csv", "tsv", "json", "yaml", "yml",
    "toml", "ini", "cfg", "conf", "xml", "py", "rs", "js", "jsx", "ts", "tsx", "css", "sh", "go",
    "java", "c", "h", "cc", "cpp", "hpp", "sql", "rb", "php", "swift", "kt", "lua", "bat", "ps1",
    "cs", "m", "mm",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    /// 跟随系统
    #[default]
    Auto,
    Light,
    Dark,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::Auto => "auto",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> Option<Theme> {
        match s {
            "auto" => Some(Theme::Auto),
            "light" => Some(Theme::Light),
            "dark" => Some(Theme::Dark),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CloseBehavior {
    #[default]
    Exit,
    Background,
}

impl CloseBehavior {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Exit => "exit",
            Self::Background => "background",
        }
    }

    fn parse(value: &str, lang: Lang) -> Result<Self> {
        match value {
            "exit" => Ok(Self::Exit),
            "background" => Ok(Self::Background),
            _ => bail!("{}", i18n::tr(lang, "err.closeBehavior")),
        }
    }
}

/// 把用户输入的扩展名规范化为集合：
/// 支持逗号/分号/空白分隔，允许写成 `*.md`、`.md`、`MD`，统一为小写、不含点。
pub fn normalize_extensions<I, S>(items: I) -> Result<HashSet<String>>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut set = HashSet::new();
    for item in items {
        for part in item
            .as_ref()
            .split(|c: char| c == ',' || c == ';' || c == '，' || c == '；' || c.is_whitespace())
        {
            let ext = part
                .trim()
                .trim_start_matches('*')
                .trim_start_matches('.')
                .to_ascii_lowercase();
            if ext.is_empty() {
                continue;
            }
            if !ext
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '+')
            {
                return Err(keyed_error("err.extChars", &[part]));
            }
            if !TEXT_EXTENSIONS.contains(&ext.as_str()) {
                return Err(keyed_error("err.extNotText", &[&ext]));
            }
            set.insert(ext);
        }
    }
    if set.is_empty() {
        return Err(keyed_error("err.extEmpty", &[]));
    }
    Ok(set)
}

fn normalize_excludes<I>(items: I, lang: Lang) -> Result<HashSet<String>>
where
    I: IntoIterator<Item = String>,
{
    let mut extras = HashSet::new();
    for item in items {
        let name = item.trim();
        if name.is_empty() {
            continue;
        }
        if name == "."
            || name == ".."
            || name
                .chars()
                .any(|ch| ch == '/' || ch == '\\' || ch.is_control())
        {
            bail!("{}", i18n::tr(lang, "err.excludeName"));
        }
        if !DEFAULT_EXCLUDE.contains(&name) {
            extras.insert(name.to_string());
            if extras.len() > MAX_EXTRA_EXCLUDES {
                bail!(
                    "{}",
                    i18n::trf(lang, "err.excludeCount", &[&MAX_EXTRA_EXCLUDES.to_string()])
                );
            }
        }
    }
    let mut excludes: HashSet<String> = DEFAULT_EXCLUDE.iter().map(|s| s.to_string()).collect();
    excludes.extend(extras);
    Ok(excludes)
}

/// 判断文件名的扩展名是否在索引集合中（大小写不敏感）
pub fn ext_matches(exts: &HashSet<String>, file_name: &str) -> bool {
    Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| exts.contains(&e.to_ascii_lowercase()))
        .unwrap_or(false)
}

/// 命令行参数（优先级最高）
#[derive(Parser, Debug)]
#[command(
    name = "docgrove-cli",
    version,
    about = "Generate an offline HTML file explorer and re-index on a schedule"
)]
pub struct Cli {
    /// Config file path (TOML). Defaults to docgrove.toml next to the executable, if present
    #[arg(short, long)]
    pub config: Option<PathBuf>,

    /// Index root directory; can be repeated (up to 50)
    #[arg(short, long)]
    pub root: Vec<PathBuf>,

    /// Output HTML path (default: docgrove.html in the first root directory)
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// Check interval in minutes (minimum 10, default 60)
    #[arg(short, long)]
    pub interval: Option<u64>,

    /// Theme: auto (follow system, default) / light / dark
    #[arg(short, long, value_enum)]
    pub theme: Option<Theme>,

    /// Maximum size of a file whose content is embedded, in KB (default 512)
    #[arg(long)]
    pub max_size: Option<u64>,

    /// Number of recently viewed documents to keep (default 100, range 1-1000)
    #[arg(long = "recent-max", value_name = "N")]
    pub recent_max: Option<usize>,

    /// File extension to index; can be repeated (default md,htm,html,txt,csv,py,yaml,yml,json)
    #[arg(long = "ext", value_name = "EXT")]
    pub extensions: Vec<String>,

    /// Extra directory name to exclude; can be repeated (up to 100)
    #[arg(long = "exclude")]
    pub exclude: Vec<String>,

    /// Log directory: a path, or "system" for the system default log directory. Default: the application directory
    #[arg(long = "log-dir", value_name = "DIR")]
    pub log_dir: Option<String>,

    /// Index once and exit instead of running the periodic loop
    #[arg(long)]
    pub once: bool,

    /// UI language: auto (follow system, default) / zh-CN / zh-TW / en / ja
    #[arg(long = "lang", value_name = "LANG")]
    pub lang: Option<String>,
}

/// 配置文件（docgrove.toml）中的字段，均为可选
/// 配置文件中的 root：单个路径（旧格式）或路径数组
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum RootList {
    One(PathBuf),
    Many(Vec<PathBuf>),
}

impl RootList {
    fn into_vec(self) -> Vec<PathBuf> {
        match self {
            RootList::One(p) => vec![p],
            RootList::Many(v) => v,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct FileConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    root: Option<RootList>,
    #[serde(skip_serializing_if = "Option::is_none")]
    output: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    interval_minutes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    theme: Option<Theme>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_size_kb: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    recent_max: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    extensions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    log_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    close_behavior: Option<CloseBehavior>,
    #[serde(skip_serializing_if = "Option::is_none")]
    check_updates: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    log_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    log_timing: Option<bool>,
}

/// 一个索引根目录
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RootDir {
    /// 页面中使用的唯一名称（路径键的第一段），默认是目录名，重名时追加 " (2)" 等
    pub label: String,
    /// 规范化后的绝对路径
    pub path: PathBuf,
}

/// 把路径列表规范化为索引根目录：检查存在性、去重、分配唯一标签，数量不能超过 MAX_ROOTS
pub fn make_roots(paths: Vec<PathBuf>, lang: Lang) -> Result<Vec<RootDir>> {
    let mut canon: Vec<PathBuf> = Vec::new();
    for raw in paths {
        let p = dunce::canonicalize(&raw).map_err(|_| {
            anyhow::anyhow!(i18n::trf(
                lang,
                "err.rootMissing",
                &[&raw.display().to_string()]
            ))
        })?;
        if !p.is_dir() {
            bail!(
                "{}",
                i18n::trf(lang, "err.rootNotDir", &[&p.display().to_string()])
            );
        }
        if !canon.contains(&p) {
            canon.push(p);
        }
    }
    if canon.len() > MAX_ROOTS {
        bail!(
            "{}",
            i18n::trf(
                lang,
                "err.rootsMax",
                &[&MAX_ROOTS.to_string(), &canon.len().to_string()]
            )
        );
    }
    let mut used: Vec<String> = Vec::new();
    let mut roots = Vec::new();
    for path in canon {
        let base = path
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let mut label = base.clone();
        let mut n = 2;
        while used.contains(&label) {
            label = format!("{base} ({n})");
            n += 1;
        }
        used.push(label.clone());
        roots.push(RootDir { label, path });
    }
    Ok(roots)
}

/// 合并后的最终配置
#[derive(Clone, Debug)]
pub struct Config {
    /// 规范化后的索引根目录列表（至少一个才能索引）
    pub roots: Vec<RootDir>,
    /// 输出 HTML 的绝对路径
    pub output: PathBuf,
    pub interval: Duration,
    pub theme: Theme,
    /// 单文件嵌入上限（字节）
    pub max_size: u64,
    /// 最近浏览保留数量（超出时移除最早的记录）
    pub recent_max: usize,
    /// 索引的文件扩展名（小写、不含点）
    pub extensions: HashSet<String>,
    pub exclude: HashSet<String>,
    pub once: bool,
    /// 配置文件保存位置（保存设置时写入这里）
    pub config_path: PathBuf,
    /// 日志目录
    pub log_dir: PathBuf,
    /// 用户设置的界面语言；None 表示跟随系统
    pub lang_setting: Option<Lang>,
    /// 实际使用的界面语言（已按系统语言解析）
    pub lang: Lang,
    /// 主窗口关闭时退出，或隐藏到系统托盘
    pub close_behavior: CloseBehavior,
    /// 自动检查 GitHub 上是否有新版本
    pub check_updates: bool,
    /// 日志级别：只输出不高于该级别的日志
    pub log_level: LogLevel,
    /// 是否输出计时日志（启动阶段、页面生成、后台扫描耗时）
    pub log_timing: bool,
}

/// 解析语言设置："auto" 或语言代码；返回 None 表示跟随系统
fn parse_lang_setting(v: &str) -> Result<Option<Lang>> {
    if v.trim().is_empty() || v.trim().eq_ignore_ascii_case("auto") {
        return Ok(None);
    }
    match Lang::parse(v) {
        Some(l) => Ok(Some(l)),
        None => bail!("{}", i18n::tr(Lang::En, "err.language")),
    }
}

/// 系统默认日志目录（macOS: ~/Library/Logs/DocGrove；Windows: %LOCALAPPDATA%\DocGrove\logs；Linux: ~/.local/state/docgrove）
pub fn system_log_dir() -> Result<PathBuf> {
    #[cfg(target_os = "macos")]
    let dir = dirs::home_dir().map(|h| h.join("Library/Logs/DocGrove"));
    #[cfg(target_os = "windows")]
    let dir = dirs::data_local_dir().map(|d| d.join("DocGrove").join("logs"));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let dir = dirs::state_dir().map(|d| d.join("docgrove"));
    dir.context("Unable to determine system log directory")
}

/// 日志目录设置中表示「系统默认」的取值（配置文件 log-dir 与设置表单共用）
pub const LOG_DIR_SYSTEM: &str = "system";

/// 日志目录不可写。携带路径与本地化提示，界面据此提示用户重新选择目录。
#[derive(Debug)]
pub struct LogDirNotWritable {
    pub path: PathBuf,
    pub message: String,
}

impl std::fmt::Display for LogDirNotWritable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for LogDirNotWritable {}

/// 确认目录可以写入：不存在则创建，然后写入并删除一个探测文件。
/// 失败时返回 [`LogDirNotWritable`]，调用方可用 `downcast_ref` 识别。
pub fn ensure_log_dir_writable(dir: &Path, lang: Lang) -> Result<()> {
    let probe = || -> std::io::Result<()> {
        fs::create_dir_all(dir)?;
        // 探测文件名需唯一：并行调用（如多线程/并行测试）不能互相删除对方的文件
        static PROBE_SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let seq = PROBE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let file = dir.join(format!(".docdesk-write-test-{}-{seq}", std::process::id()));
        fs::write(&file, b"")?;
        fs::remove_file(&file)
    };
    match probe() {
        Ok(()) => Ok(()),
        Err(_) => Err(anyhow::Error::new(LogDirNotWritable {
            path: dir.to_path_buf(),
            message: i18n::trf(lang, "err.logDirNotWritable", &[&dir.to_string_lossy()]),
        })),
    }
}

/// UI 设置面板提交的值（字符串形式，便于直接来自前端表单）
#[derive(Debug, Deserialize)]
pub struct SettingsInput {
    /// 索引根目录列表（可能为空，空表示未设置）
    #[serde(default)]
    pub roots: Vec<String>,
    #[serde(rename = "intervalMinutes")]
    pub interval_minutes: u64,
    pub theme: String,
    #[serde(rename = "maxSizeKb")]
    pub max_size_kb: u64,
    #[serde(rename = "recentMax", default)]
    pub recent_max: u64,
    /// 逗号分隔的扩展名，例如 "md, html, txt"
    pub extensions: String,
    /// 额外排除的目录名，每行一个
    #[serde(default)]
    pub exclude: String,
    /// 日志目录：路径、system（系统默认）；留空表示应用所在目录
    #[serde(rename = "logDir", default)]
    pub log_dir: String,
    /// 界面语言：auto / zh-CN / zh-TW / en / ja（缺省为 auto）
    #[serde(default)]
    pub language: String,
    /// 主窗口关闭时退出，或隐藏到系统托盘
    pub close_behavior: String,
    /// 自动检查更新
    #[serde(default = "default_check_updates")]
    pub check_updates: bool,
    /// 日志级别：error / warn / info / debug（缺省为 info）
    #[serde(rename = "logLevel", default)]
    pub log_level: String,
    /// 是否输出计时日志
    #[serde(rename = "logTiming", default)]
    pub log_timing: bool,
}

/// 解析设置中的日志级别；留空表示 info
fn parse_log_level_setting(value: &str) -> Result<LogLevel> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(LogLevel::default());
    }
    LogLevel::parse(v).ok_or_else(|| keyed_error("err.logLevel", &[v]))
}

fn default_check_updates() -> bool {
    true
}

/// 默认目录：可执行文件所在目录。
/// 若程序位于 macOS 应用包内（`Xxx.app/Contents/MacOS/`），则取 `.app` 所在的目录，
/// 这样配置文件和默认根目录都放在应用包旁边，而不是包内部。
pub fn exe_dir() -> PathBuf {
    let parent = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    for anc in parent.ancestors() {
        if anc.extension().is_some_and(|e| e == "app")
            && let Some(dir) = anc.parent()
        {
            return dir.to_path_buf();
        }
    }
    parent
}

fn absolute(p: PathBuf) -> Result<PathBuf> {
    std::path::absolute(&p).with_context(|| format!("Failed to resolve path: {}", p.display()))
}

/// 应用数据目录名（更名前为 "DocDesk"，见 `migrate_legacy_data`）
const APP_DIR_NAME: &str = "DocGrove";
const LEGACY_DIR_NAME: &str = "DocDesk";

/// 应用数据目录（设置、收藏与最近浏览数据库）：系统的用户数据目录下的 DocGrove 子目录。
/// macOS: ~/Library/Application Support/DocGrove；Windows: %APPDATA%\DocGrove；Linux: ~/.local/share/DocGrove。
/// 位于应用包之外，更新或重装应用不会清除。
pub fn app_data_dir() -> Result<PathBuf> {
    dirs::data_dir()
        .map(|d| d.join(APP_DIR_NAME))
        .context("Unable to determine system user data directory")
}

/// 从更名前的数据目录（DocDesk）迁移：仅当新目录不存在、旧目录存在时复制一次。
/// 旧目录保留不删，以便出现问题时可以手动恢复。返回是否执行了迁移。
pub fn migrate_legacy_data() -> Result<bool> {
    let base = dirs::data_dir().context("Unable to determine system user data directory")?;
    migrate_legacy_data_in(&base)
}

/// 同 `migrate_legacy_data`，但在指定的用户数据根目录下执行，便于测试。
pub fn migrate_legacy_data_in(base: &Path) -> Result<bool> {
    let new = base.join(APP_DIR_NAME);
    if new.exists() {
        return Ok(false);
    }
    let old = base.join(LEGACY_DIR_NAME);
    if !old.is_dir() {
        return Ok(false);
    }
    copy_dir_all(&old, &new)?;
    Ok(true)
}

/// 递归复制目录（包括 SQLite 的 -wal / -shm 文件，保证数据库内容完整）
fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)
        .with_context(|| format!("Failed to create directory: {}", dst.display()))?;
    for entry in
        fs::read_dir(src).with_context(|| format!("Failed to read directory: {}", src.display()))?
    {
        let entry = entry?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&from, &to)?;
        } else {
            fs::copy(&from, &to).with_context(|| format!("Failed to copy: {}", from.display()))?;
        }
    }
    Ok(())
}

/// 语言未设置时，把侦测到的语言写入配置文件的 `language` 项。
/// 只替换（或在文件开头添加）这一行，保留文件中的其它内容与注释。
pub fn persist_language(path: &Path, lang: i18n::Lang) -> Result<()> {
    let line = format!("language = \"{}\"", lang.code());
    let text = fs::read_to_string(path).unwrap_or_default();
    let mut replaced = false;
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| {
            let t = l.trim_start();
            let is_language = t
                .strip_prefix("language")
                .map(|rest| rest.trim_start().starts_with('='))
                .unwrap_or(false);
            if !replaced && is_language {
                replaced = true;
                line.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    if !replaced {
        lines.insert(0, line);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create config directory: {}", parent.display()))?;
    }
    fs::write(path, lines.join("\n") + "\n")
        .with_context(|| format!("Failed to write config file: {}", path.display()))
}

/// 合并 默认值 < 配置文件 < 命令行参数，并做校验（配置文件默认位于可执行文件同目录）
pub fn resolve(cli: Cli) -> Result<Config> {
    resolve_with(cli, None)
}

/// 同 `resolve`，但可指定默认配置文件位置（GUI 使用应用数据目录，不随应用包变化）。
/// 默认位置没有 `docgrove.toml` 而存在同目录的旧 `docdesk.toml` 时，复制一次并读取。
/// 命令行 `--config` 始终优先。
pub fn resolve_with(cli: Cli, default_config: Option<PathBuf>) -> Result<Config> {
    let exe = exe_dir();
    let default_path = default_config.unwrap_or_else(|| exe.join(CONFIG_FILE_NAME));

    // 配置文件：--config 指定，否则使用默认位置（存在时才读取）。
    // 默认位置没有 docgrove.toml 而存在旧 docdesk.toml 时，复制一次为新文件名再读取。
    let cfg_path = match cli.config.clone() {
        Some(p) => Some(p),
        None => {
            if !default_path.is_file() {
                let legacy = default_path.with_file_name(LEGACY_CONFIG_FILE_NAME);
                if legacy.is_file() {
                    fs::copy(&legacy, &default_path).with_context(|| {
                        format!(
                            "Failed to copy legacy config file {} to {}",
                            legacy.display(),
                            default_path.display()
                        )
                    })?;
                }
            }
            default_path.is_file().then(|| default_path.clone())
        }
    };
    let (file, cfg_dir) = match &cfg_path {
        Some(p) => {
            let text = fs::read_to_string(p)
                .with_context(|| format!("Failed to read config file: {}", p.display()))?;
            let file: FileConfig = toml::from_str(&text)
                .with_context(|| format!("Invalid config file format: {}", p.display()))?;
            let dir = p
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| exe.clone());
            (file, dir)
        }
        None => (FileConfig::default(), exe.clone()),
    };

    // 配置文件中的相对路径，相对于配置文件所在目录解析
    let from_cfg = |p: PathBuf| if p.is_absolute() { p } else { cfg_dir.join(p) };

    // 界面语言：命令行 > 配置文件 > 系统语言
    let lang_setting = match cli.lang.or(file.language) {
        None => None,
        Some(v) => parse_lang_setting(&v)?,
    };
    let lang = lang_setting.unwrap_or_else(i18n::system_lang);
    let close_behavior = file.close_behavior.unwrap_or_default();
    let check_updates = file.check_updates.unwrap_or(true);
    let log_level = match file.log_level.as_deref() {
        Some(v) => parse_log_level_setting(v)?,
        None => LogLevel::default(),
    };
    let log_timing = file.log_timing.unwrap_or(false);

    // 索引根目录：命令行 --root 优先于配置文件；未设置时为空，UI 模式下启动后由用户选择；命令行模式下必须设置
    let raw_roots: Vec<PathBuf> = if !cli.root.is_empty() {
        cli.root.clone()
    } else {
        file.root
            .map(|r| r.into_vec().into_iter().map(from_cfg).collect())
            .unwrap_or_default()
    };
    let roots = make_roots(raw_roots, lang)?;

    let output = match cli.output.or(file.output.map(from_cfg)) {
        Some(p) => absolute(p)?,
        None => match roots.first() {
            None => PathBuf::new(),
            Some(r) => r.path.join(OUTPUT_FILE_NAME),
        },
    };

    let interval_min = cli
        .interval
        .or(file.interval_minutes)
        .unwrap_or(DEFAULT_INTERVAL_MIN);
    check_interval(interval_min, lang)?;

    let theme = cli.theme.or(file.theme).unwrap_or_default();
    let max_size_kb = cli
        .max_size
        .or(file.max_size_kb)
        .unwrap_or(DEFAULT_MAX_SIZE_KB);
    let recent_max = cli
        .recent_max
        .or(file.recent_max)
        .unwrap_or(DEFAULT_RECENT_MAX);
    check_recent_max(recent_max, lang)?;

    let extensions = if !cli.extensions.is_empty() {
        normalize_extensions(&cli.extensions)?
    } else if let Some(list) = &file.extensions {
        normalize_extensions(list)?
    } else {
        normalize_extensions(DEFAULT_EXTENSIONS)?
    };

    let exclude = normalize_excludes(
        file.exclude
            .unwrap_or_default()
            .into_iter()
            .chain(cli.exclude),
        lang,
    )?;

    let config_path = cfg_path.unwrap_or(default_path);

    // 日志目录：命令行 > 配置文件 > 默认（应用所在目录）；值为 system 时使用系统日志目录
    let log_dir = match cli.log_dir.or(file.log_dir) {
        None => exe.clone(),
        Some(v) if v == "system" => system_log_dir()?,
        Some(v) => absolute(from_cfg(PathBuf::from(v)))?,
    };

    Ok(Config {
        log_dir,
        lang_setting,
        lang,
        close_behavior,
        check_updates,
        log_level,
        log_timing,
        roots,
        output,
        interval: Duration::from_secs(interval_min * 60),
        theme,
        max_size: max_size_kb * 1024,
        recent_max,
        extensions,
        exclude,
        once: cli.once,
        config_path,
    })
}

fn check_recent_max(n: usize, lang: Lang) -> Result<()> {
    if !(1..=MAX_RECENT_MAX).contains(&n) {
        bail!(
            "{}",
            i18n::trf(
                lang,
                "err.recent",
                &[&MAX_RECENT_MAX.to_string(), &n.to_string()]
            )
        );
    }
    Ok(())
}

fn check_interval(minutes: u64, lang: Lang) -> Result<()> {
    if minutes < MIN_INTERVAL_MIN {
        bail!(
            "{}",
            i18n::trf(
                lang,
                "err.interval",
                &[&MIN_INTERVAL_MIN.to_string(), &minutes.to_string()]
            )
        );
    }
    Ok(())
}

impl Config {
    /// 是否已设置索引根目录
    pub fn root_is_set(&self) -> bool {
        !self.roots.is_empty()
    }

    /// 默认输出位置（第一个根目录下的 docgrove.html）
    fn default_output(&self) -> Option<PathBuf> {
        self.roots.first().map(|r| r.path.join(OUTPUT_FILE_NAME))
    }

    /// 由设置面板的值生成新配置（其余字段沿用当前配置）
    pub fn with_settings(&self, input: &SettingsInput) -> Result<Config> {
        let raw: Vec<PathBuf> = input
            .roots
            .iter()
            .map(|r| r.trim())
            .filter(|r| !r.is_empty())
            .map(PathBuf::from)
            .collect();
        let lang_setting = parse_lang_setting(&input.language)?;
        let lang = lang_setting.unwrap_or_else(i18n::system_lang);
        let close_behavior = CloseBehavior::parse(&input.close_behavior, lang)?;
        let check_updates = input.check_updates;
        let log_level = parse_log_level_setting(&input.log_level)?;
        let log_timing = input.log_timing;
        if raw.is_empty() {
            bail!("{}", i18n::tr(lang, "err.noRoot"));
        }
        let roots = make_roots(raw, lang)?;
        check_interval(input.interval_minutes, lang)?;
        let theme = Theme::parse(&input.theme).context(i18n::tr(lang, "err.theme"))?;
        if input.max_size_kb == 0 {
            bail!("{}", i18n::tr(lang, "err.maxSize"));
        }
        check_recent_max(input.recent_max as usize, lang)?;
        let extensions = normalize_extensions([input.extensions.as_str()])?;
        let exclude = normalize_excludes(input.exclude.lines().map(str::to_string), lang)?;
        let log_dir = match input.log_dir.trim() {
            "" => exe_dir(),
            LOG_DIR_SYSTEM => system_log_dir()?,
            p => absolute(PathBuf::from(p))?,
        };
        ensure_log_dir_writable(&log_dir, lang)?;

        // 默认输出位置跟随根目录；自定义过输出路径则保持不变
        let output = if self.output.as_os_str().is_empty()
            || Some(&self.output) == self.default_output().as_ref()
        {
            roots[0].path.join(OUTPUT_FILE_NAME)
        } else {
            self.output.clone()
        };

        Ok(Config {
            lang_setting,
            lang,
            close_behavior,
            check_updates,
            log_level,
            log_timing,
            roots,
            output,
            interval: Duration::from_secs(input.interval_minutes * 60),
            theme,
            max_size: input.max_size_kb * 1024,
            recent_max: input.recent_max as usize,
            extensions,
            exclude,
            once: self.once,
            config_path: self.config_path.clone(),
            log_dir,
        })
    }

    /// 把当前配置写入 config_path（覆盖原文件；原注释不会保留）
    pub fn save(&self) -> Result<()> {
        let extra_exclude: Vec<String> = {
            let mut v: Vec<String> = self
                .exclude
                .iter()
                .filter(|e| !DEFAULT_EXCLUDE.contains(&e.as_str()))
                .cloned()
                .collect();
            v.sort();
            v
        };
        let mut extensions: Vec<String> = self.extensions.iter().cloned().collect();
        extensions.sort();
        let file = FileConfig {
            root: (!self.roots.is_empty())
                .then(|| RootList::Many(self.roots.iter().map(|r| r.path.clone()).collect())),
            output: (!self.output.as_os_str().is_empty()
                && Some(&self.output) != self.default_output().as_ref())
            .then(|| self.output.clone()),
            interval_minutes: Some(self.interval.as_secs() / 60),
            theme: Some(self.theme),
            max_size_kb: Some(self.max_size / 1024),
            recent_max: (self.recent_max != DEFAULT_RECENT_MAX).then_some(self.recent_max),
            extensions: Some(extensions),
            exclude: (!extra_exclude.is_empty()).then_some(extra_exclude),
            log_dir: if system_log_dir().ok().as_ref() == Some(&self.log_dir) {
                Some(LOG_DIR_SYSTEM.to_string())
            } else if self.log_dir != exe_dir() {
                Some(self.log_dir.to_string_lossy().into_owned())
            } else {
                None
            },
            // 始终保存实际使用的语言：未设置时保存的是侦测到的系统语言，之后不再重新侦测
            language: Some(self.lang.code().to_string()),
            close_behavior: Some(self.close_behavior),
            check_updates: Some(self.check_updates),
            log_level: Some(self.log_level.code().to_string()),
            log_timing: Some(self.log_timing),
        };
        let text = toml::to_string_pretty(&file).context("Failed to serialize config")?;
        if let Some(parent) = self.config_path.parent() {
            fs::create_dir_all(parent).ok();
        }
        fs::write(&self.config_path, text).with_context(|| {
            format!(
                "Failed to write config file: {}",
                self.config_path.display()
            )
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 每次调用返回唯一的临时目录路径，避免并行测试互相删除对方的目录
    fn unique_dir(name: &str) -> PathBuf {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("docdesk-{name}-{}-{n}-{nanos}", std::process::id()))
    }

    fn default_exts() -> HashSet<String> {
        normalize_extensions(DEFAULT_EXTENSIONS).unwrap()
    }

    fn base(dir: &Path) -> Config {
        Config {
            roots: vec![RootDir {
                label: "t".into(),
                path: dir.to_path_buf(),
            }],
            lang_setting: None,
            lang: Lang::En,
            close_behavior: CloseBehavior::Exit,
            check_updates: true,
            log_level: LogLevel::Info,
            log_timing: false,
            output: dir.join(OUTPUT_FILE_NAME),
            interval: Duration::from_secs(60 * 60),
            theme: Theme::Auto,
            max_size: DEFAULT_MAX_SIZE_KB * 1024,
            recent_max: DEFAULT_RECENT_MAX,
            extensions: default_exts(),
            exclude: DEFAULT_EXCLUDE.iter().map(|s| s.to_string()).collect(),
            once: false,
            config_path: dir.join("docdesk-test.toml"),
            log_dir: dir.to_path_buf(),
        }
    }

    fn input(root: &str, interval: u64, theme: &str, max_kb: u64) -> SettingsInput {
        SettingsInput {
            roots: vec![root.into()],
            interval_minutes: interval,
            theme: theme.into(),
            max_size_kb: max_kb,
            extensions: "md, html, txt".into(),
            exclude: String::new(),
            log_dir: String::new(),
            recent_max: 100,
            language: "auto".into(),
            close_behavior: "exit".into(),
            check_updates: true,
            log_level: "info".into(),
            log_timing: false,
        }
    }

    #[test]
    fn rejects_interval_below_minimum() {
        let dir = std::env::temp_dir();
        let cfg = base(&dir);
        let err = cfg.with_settings(&input(dir.to_str().unwrap(), 9, "auto", 512));
        assert!(err.is_err());
    }

    #[test]
    fn labels_are_unique_and_limit_enforced() {
        let base_dir = unique_dir("roots");
        let mut dirs = Vec::new();
        for i in 0..(MAX_ROOTS + 1) {
            let d = base_dir.join(format!("g{i}")).join("docs");
            fs::create_dir_all(&d).unwrap();
            dirs.push(d);
        }
        // 同名目录：标签自动去重
        let roots = make_roots(dirs[..3].to_vec(), Lang::En).unwrap();
        let labels: Vec<&str> = roots.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, vec!["docs", "docs (2)", "docs (3)"]);
        // 超过 50 个：报错
        assert!(make_roots(dirs.clone(), Lang::En).is_err());
        // 恰好 50 个：通过
        assert_eq!(
            make_roots(dirs[..MAX_ROOTS].to_vec(), Lang::En)
                .unwrap()
                .len(),
            MAX_ROOTS
        );
        fs::remove_dir_all(&base_dir).ok();
    }

    #[test]
    fn settings_accept_multiple_roots_and_reject_empty() {
        let dir = std::env::temp_dir();
        let cfg = base(&dir);
        let mut inp = input(dir.to_str().unwrap(), 60, "auto", 512);
        inp.roots = vec![
            dir.to_string_lossy().into_owned(),
            String::new(),
            dir.to_string_lossy().into_owned(),
        ];
        // 空行被忽略，重复路径只保留一个
        let new_cfg = cfg.with_settings(&inp).unwrap();
        assert_eq!(new_cfg.roots.len(), 1);
        inp.roots = vec![String::new()];
        assert!(cfg.with_settings(&inp).is_err());
    }

    #[test]
    fn rejects_missing_root_and_bad_theme() {
        let dir = std::env::temp_dir();
        let cfg = base(&dir);
        assert!(
            cfg.with_settings(&input("/no/such/dir/xyz", 60, "auto", 512))
                .is_err()
        );
        assert!(
            cfg.with_settings(&input(dir.to_str().unwrap(), 60, "blue", 512))
                .is_err()
        );
    }

    #[test]
    fn maps_log_dir_setting() {
        let dir = std::env::temp_dir();
        let cfg = base(&dir);
        let mut inp = input(dir.to_str().unwrap(), 60, "auto", 512);
        inp.log_dir = "system".into();
        assert_eq!(
            cfg.with_settings(&inp).unwrap().log_dir,
            system_log_dir().unwrap()
        );
        inp.log_dir = String::new();
        assert_eq!(cfg.with_settings(&inp).unwrap().log_dir, exe_dir());
        inp.log_dir = dir.join("doc-reader-logs").to_string_lossy().into_owned();
        assert_eq!(
            cfg.with_settings(&inp).unwrap().log_dir,
            dir.join("doc-reader-logs")
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_unwritable_log_dir() {
        use std::os::unix::fs::PermissionsExt;
        // 注意：以 root 运行时只读目录仍可写，此测试会失败
        let dir = unique_dir("logdir");
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        let cfg = base(&dir);
        let mut inp = input(dir.to_str().unwrap(), 60, "auto", 512);
        inp.log_dir = dir.join("logs").to_string_lossy().into_owned();
        let err = cfg.with_settings(&inp).unwrap_err();
        assert!(err.downcast_ref::<LogDirNotWritable>().is_some());
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalizes_extension_inputs() {
        let set = normalize_extensions(["*.MD, .csv ,txt；html"]).unwrap();
        for e in ["md", "csv", "txt", "html"] {
            assert!(set.contains(e), "missing {e}");
        }
        assert_eq!(set.len(), 4);
        assert!(normalize_extensions(["  , *"]).is_err());
        assert!(normalize_extensions(["m d"]).is_err(), "m 不是文本扩展名");
        assert!(normalize_extensions(["pdf"]).is_err(), "pdf 不是文本扩展名");
        assert!(normalize_extensions(["rs, toml, log"]).is_ok());
        assert!(normalize_extensions(["a/b"]).is_err());
    }

    #[test]
    fn matches_extension_case_insensitively() {
        let exts = default_exts();
        assert!(ext_matches(&exts, "README.MD"));
        assert!(ext_matches(&exts, "page.html"));
        assert!(!ext_matches(&exts, "image.png"));
        assert!(!ext_matches(&exts, "Makefile"));
    }

    #[test]
    fn copy_dir_all_copies_nested_files() {
        let base = unique_dir("copy");
        let _ = fs::remove_dir_all(&base);
        let src = base.join("old");
        fs::create_dir_all(src.join("sub")).unwrap();
        fs::write(src.join("docdesk.toml"), "language = \"en\"\n").unwrap();
        fs::write(src.join("sub/doc-reader.sqlite3-wal"), b"wal").unwrap();
        let dst = base.join("new");
        copy_dir_all(&src, &dst).unwrap();
        assert_eq!(
            fs::read_to_string(dst.join("docdesk.toml")).unwrap(),
            "language = \"en\"\n"
        );
        assert_eq!(
            fs::read(dst.join("sub/doc-reader.sqlite3-wal")).unwrap(),
            b"wal"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn persist_language_only_touches_the_language_line() {
        let dir = unique_dir("lang");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("docdesk.toml");

        // 没有配置文件：创建只含 language 的文件
        let _ = fs::remove_file(&path);
        persist_language(&path, i18n::Lang::Ja).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "language = \"ja\"\n");

        // 已有 auto：原地替换，其它行与注释保留
        fs::write(
            &path,
            "# 我的注释\ninterval_minutes = 30\nlanguage = \"auto\"\nroot = \"/x\"\n",
        )
        .unwrap();
        persist_language(&path, i18n::Lang::ZhTw).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "# 我的注释\ninterval_minutes = 30\nlanguage = \"zh-TW\"\nroot = \"/x\"\n"
        );

        // 没有 language 行：添加到文件开头（位于任何表之前，TOML 仍然有效）；languages 之类的键不会被误替换
        fs::write(&path, "languages_note = 1\ninterval_minutes = 30\n").unwrap();
        persist_language(&path, i18n::Lang::En).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("language = \"en\"\n"));
        assert!(text.contains("languages_note = 1"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn log_settings_roundtrip_and_validation() {
        let root = unique_dir("log-settings");
        fs::create_dir_all(&root).unwrap();
        let mut cfg = base(&root);
        cfg.config_path = root.join("docdesk-test.toml");

        let mut input = input(root.to_str().unwrap(), 30, "auto", 256);
        input.log_level = "debug".into();
        input.log_timing = true;
        let new = cfg.with_settings(&input).unwrap();
        assert_eq!(new.log_level, LogLevel::Debug);
        assert!(new.log_timing);
        new.save().unwrap();

        let text = fs::read_to_string(&new.config_path).unwrap();
        assert!(text.contains("log-level = \"debug\""), "{text}");
        assert!(text.contains("log-timing = true"), "{text}");
        let file: FileConfig = toml::from_str(&text).unwrap();
        assert_eq!(file.log_level.as_deref(), Some("debug"));
        assert_eq!(file.log_timing, Some(true));

        // 留空表示 info；非法值被拒绝
        input.log_level = String::new();
        input.log_timing = false;
        let defaulted = cfg.with_settings(&input).unwrap();
        assert_eq!(defaulted.log_level, LogLevel::Info);
        assert!(!defaulted.log_timing);
        input.log_level = "verbose".into();
        assert!(cfg.with_settings(&input).is_err());
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn save_then_resolve_roundtrip() {
        let root = unique_dir("test");
        fs::create_dir_all(&root).unwrap();
        let mut cfg = base(&root);
        cfg.config_path = root.join("docdesk-test.toml");

        let new = cfg
            .with_settings(&input(root.to_str().unwrap(), 30, "dark", 256))
            .unwrap();
        assert_eq!(new.interval, Duration::from_secs(30 * 60));
        assert_eq!(new.theme, Theme::Dark);
        new.save().unwrap();

        let text = fs::read_to_string(&new.config_path).unwrap();
        let file: FileConfig = toml::from_str(&text).unwrap();
        assert_eq!(file.interval_minutes, Some(30));
        assert_eq!(file.theme, Some(Theme::Dark));
        assert_eq!(file.max_size_kb, Some(256));
        let mut exts = file.extensions.unwrap();
        exts.sort();
        assert_eq!(exts, vec!["html", "md", "txt"]);
        fs::remove_dir_all(&root).ok();
    }
}

#[cfg(test)]
#[path = "config/tests.rs"]
mod document_viewer_tests;
