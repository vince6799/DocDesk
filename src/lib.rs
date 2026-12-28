pub mod config;
pub mod i18n;
pub mod render;
pub mod save;
pub mod scan;
pub mod settings_save;
pub mod store;
pub mod trace;
pub mod update;

#[cfg(test)]
#[path = "product_name/tests.rs"]
mod product_name_tests;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::thread;
use std::time::Instant;

use anyhow::{Context, Result};

use config::Config;

/// 日志文件名
pub const LOG_FILE_NAME: &str = "docgrove.log";
/// 超过该大小的旧日志会在启动时轮转为 docgrove.log.old
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// 当前日志文件路径（可在运行中通过 init_log 切换）
static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// 初始化日志文件：在 dir 下创建/追加 docgrove.log。之后的 log() 会同时写入文件。
pub fn init_log(dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir)
        .with_context(|| format!("Failed to create log directory: {}", dir.display()))?;
    let path = dir.join(LOG_FILE_NAME);
    let too_big = fs::metadata(&path)
        .map(|m| m.len() > MAX_LOG_BYTES)
        .unwrap_or(false);
    if too_big {
        let _ = fs::rename(&path, dir.join(format!("{LOG_FILE_NAME}.old")));
    }
    if let Ok(mut guard) = LOG_PATH.lock() {
        *guard = Some(path.clone());
    }
    log_info!("Log file: {}", path.display());
    Ok(path)
}

/// 日志级别：数值越小越严重；只输出不高于当前设置级别的日志
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum LogLevel {
    Error = 0,
    Warn = 1,
    #[default]
    Info = 2,
    Debug = 3,
}

impl LogLevel {
    /// 日志行中显示的级别名称
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevel::Error => "ERROR",
            LogLevel::Warn => "WARN",
            LogLevel::Info => "INFO",
            LogLevel::Debug => "DEBUG",
        }
    }

    /// 配置文件与设置页使用的小写名称
    pub fn code(self) -> &'static str {
        match self {
            LogLevel::Error => "error",
            LogLevel::Warn => "warn",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
        }
    }

    pub fn parse(value: &str) -> Option<LogLevel> {
        match value.trim().to_ascii_lowercase().as_str() {
            "error" => Some(LogLevel::Error),
            "warn" | "warning" => Some(LogLevel::Warn),
            "info" => Some(LogLevel::Info),
            "debug" => Some(LogLevel::Debug),
            _ => None,
        }
    }
}

/// 当前日志级别（LogLevel 的判别值）
static LOG_LEVEL: AtomicU8 = AtomicU8::new(LogLevel::Info as u8);
/// 计时日志开关（启动阶段、页面生成、后台扫描耗时）
static TIMING_LOG: AtomicBool = AtomicBool::new(false);

/// 设置日志级别（启动时与保存设置后调用）
pub fn set_log_level(level: LogLevel) {
    LOG_LEVEL.store(level as u8, Ordering::Relaxed);
}

pub fn log_level() -> LogLevel {
    match LOG_LEVEL.load(Ordering::Relaxed) {
        0 => LogLevel::Error,
        1 => LogLevel::Warn,
        2 => LogLevel::Info,
        _ => LogLevel::Debug,
    }
}

/// 设置是否输出计时日志
pub fn set_timing_log(enabled: bool) {
    TIMING_LOG.store(enabled, Ordering::Relaxed);
}

pub fn timing_log_enabled() -> bool {
    TIMING_LOG.load(Ordering::Relaxed)
}

/// 应用配置中的日志设置（级别与计时开关）
pub fn apply_log_settings(level: LogLevel, timing: bool) {
    set_log_level(level);
    set_timing_log(timing);
}

/// 判断某级别的日志当前是否输出（宏内部使用）
#[doc(hidden)]
pub fn log_enabled(level: LogLevel) -> bool {
    level <= log_level()
}

/// 写出一行已格式化的日志：标准错误，并追加到日志文件（若已初始化）。
/// 行格式由 `trace::FlowLayer` 决定。
pub(crate) fn write_line(text: &str) {
    eprintln!("{text}");
    let path = LOG_PATH.lock().ok().and_then(|g| g.clone());
    if let Some(path) = path
        && let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = writeln!(f, "{text}");
    }
}

/// 按指定级别输出日志：同时写 stderr 和日志文件（若已初始化）
#[macro_export]
macro_rules! log_at {
    ($level:expr, $($arg:tt)+) => {{
        let level: $crate::LogLevel = $level;
        if $crate::log_enabled(level) {
            $crate::trace::emit(level, file!(), line!(), &format!($($arg)+));
        }
    }};
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)+) => { $crate::log_at!($crate::LogLevel::Error, $($arg)+) };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)+) => { $crate::log_at!($crate::LogLevel::Warn, $($arg)+) };
}

#[macro_export]
macro_rules! log_info {
    ($($arg:tt)+) => { $crate::log_at!($crate::LogLevel::Info, $($arg)+) };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)+) => { $crate::log_at!($crate::LogLevel::Debug, $($arg)+) };
}

/// 计时日志：仅在「计时日志」开启时以 INFO 级别输出
#[macro_export]
macro_rules! log_timing {
    ($($arg:tt)+) => {{
        if $crate::timing_log_enabled() {
            $crate::log_at!($crate::LogLevel::Info, $($arg)+);
        }
    }};
}

/// 把 panic（含位置与调用栈）写入日志，便于事后排查。应在程序入口最早调用。
pub fn install_panic_log() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::force_capture();
        log_error!("Panic occurred: {info}\nBacktrace:\n{backtrace}");
        previous(info);
    }));
}

/// 启动时记录运行环境与关键配置，出错时可据此还原现场
pub fn log_environment(cfg: &Config) {
    log_info!(
        "Startup environment: DocGrove v{} | {}-{} | pid {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::process::id()
    );
    match std::env::current_exe() {
        Ok(p) => log_info!("Executable: {}", p.display()),
        Err(e) => log_info!("Executable: unknown ({e})"),
    }
    log_info!(
        "Config file: {} ({})",
        cfg.config_path.display(),
        if cfg.config_path.exists() {
            "exists"
        } else {
            "not found, using defaults"
        }
    );
    log_info!("Log directory: {}", cfg.log_dir.display());
    log_info!("Output file: {}", cfg.output.display());
    log_info!(
        "Settings: language {}, theme {}, interval {} min, max file size {} KB, recent {}, close behavior {}, check updates {}, log level {}, timing log {}",
        cfg.lang.code(),
        cfg.theme.as_str(),
        cfg.interval.as_secs() / 60,
        cfg.max_size / 1024,
        cfg.recent_max,
        cfg.close_behavior.as_str(),
        cfg.check_updates,
        cfg.log_level.code(),
        cfg.log_timing
    );
    log_info!(
        "Index scope: {} extensions, {} extra excludes, {} roots",
        cfg.extensions.len(),
        cfg.exclude.len(),
        cfg.roots.len()
    );
}

/// 执行一次完整索引并写出 HTML，返回索引前采集的指纹
pub fn index(cfg: &Config) -> Result<u64> {
    let started = Instant::now();
    // 先取指纹再扫描：扫描期间发生的修改会在下次检查时被发现
    let fp = scan::fingerprint(cfg)?;
    let snap = scan::full_scan(cfg)?;
    let generated = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    render::write_html(cfg, &snap, &generated)?;
    log_info!(
        "Index complete: {} dirs, {} files (text {}, binary {}, large {}), elapsed {:.2?} -> {}",
        snap.stats.dirs,
        snap.stats.files,
        snap.stats.text,
        snap.stats.binary,
        snap.stats.large,
        started.elapsed(),
        cfg.output.display()
    );
    Ok(fp)
}

/// 单次检查：指纹变化则重新索引，返回是否发生了索引。
/// 索引失败只记录日志并返回 false，下次检查会重试。
pub fn check_once(cfg: &Config, last_fp: &mut u64) -> bool {
    match scan::fingerprint(cfg) {
        Ok(fp) if fp == *last_fp => {
            log_debug!("Check complete: no file changes, skipping index");
            false
        }
        Ok(_) => match index(cfg) {
            Ok(fp) => {
                *last_fp = fp;
                true
            }
            Err(e) => {
                log_error!("Index failed, will retry on next check: {e:#}");
                false
            }
        },
        Err(e) => {
            log_error!("Check failed: {e:#}");
            false
        }
    }
}

/// GUI 使用：只比较指纹，不重新生成静态页面（页面由协议按需生成）。
/// 指纹变化返回 true 并更新 last_fp。
pub fn changed(cfg: &Config, last_fp: &mut u64) -> bool {
    match scan::fingerprint(cfg) {
        Ok(fp) if fp == *last_fp => false,
        Ok(fp) => {
            *last_fp = fp;
            true
        }
        Err(e) => {
            log_error!("Check failed: {e:#}");
            false
        }
    }
}

/// 阻塞式定时循环：每隔 cfg.interval 检查一次，变化时调用 on_indexed。
pub fn watch_loop(cfg: &Config, mut last_fp: u64, mut on_indexed: impl FnMut()) {
    log_info!(
        "Checking for changes every {} min",
        cfg.interval.as_secs() / 60
    );
    loop {
        thread::sleep(cfg.interval);
        // 每次定时检查是一个新的执行流程
        let _flow = trace::flow(trace::FLOW_SCAN);
        if check_once(cfg, &mut last_fp) {
            on_indexed();
        }
    }
}

/// 修改全局日志级别的测试共用此锁，避免并行测试互相干扰。
#[cfg(test)]
pub(crate) static LOG_LEVEL_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod log_tests {
    use super::*;

    #[test]
    fn log_is_written_to_file_and_oversized_log_is_rotated() {
        // 与程序入口一致：日志经由 tracing 订阅者输出
        trace::init_tracing();
        let _level_guard = LOG_LEVEL_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("docdesk-log-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        // 超过上限的旧日志在初始化时轮转为 .old
        let big = vec![b'x'; (MAX_LOG_BYTES + 1) as usize];
        fs::write(dir.join(LOG_FILE_NAME), big).unwrap();
        let path = init_log(&dir).unwrap();
        assert!(dir.join(format!("{LOG_FILE_NAME}.old")).exists());
        assert!(!path.exists() || fs::metadata(&path).unwrap().len() < MAX_LOG_BYTES);

        // 输出格式：[日期时间,LEVEL,trace_id] 文件名:行号 消息（行号为宏调用处；不在流程内时 trace_id 为 -）
        let expected_line = line!() + 1;
        log_info!("hello-from-test");
        let text = fs::read_to_string(&path).unwrap();
        let line = text
            .lines()
            .find(|l| l.contains("hello-from-test"))
            .unwrap();
        assert!(line.starts_with('['), "{line}");
        assert!(line.contains(",INFO,-] lib.rs:"), "{line}");
        assert!(
            line.ends_with(&format!("lib.rs:{expected_line} hello-from-test")),
            "{line}"
        );

        // 级别过滤：设为 warn 后 info 不输出，warn 与 error 仍输出
        set_log_level(LogLevel::Warn);
        assert!(!log_enabled(LogLevel::Info));
        assert!(log_enabled(LogLevel::Error));
        log_info!("filtered-out-message");
        log_warn!("kept-warning-message");
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("filtered-out-message"));
        assert!(text.contains(",WARN,-] lib.rs:"));
        set_log_level(LogLevel::Info);

        let _ = fs::remove_dir_all(&dir);
    }
}
