pub mod config;
pub mod i18n;
pub mod render;
pub mod save;
pub mod scan;
pub mod store;
pub mod update;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::Instant;

use anyhow::{Context, Result};

use config::Config;

/// 日志文件名
pub const LOG_FILE_NAME: &str = "docdesk.log";
/// 超过该大小的旧日志会在启动时轮转为 docdesk.log.old
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// 当前日志文件路径（可在运行中通过 init_log 切换）
static LOG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

/// 初始化日志文件：在 dir 下创建/追加 docdesk.log。之后的 log() 会同时写入文件。
pub fn init_log(dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(dir).with_context(|| format!("无法创建日志目录 {}", dir.display()))?;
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
    log(&format!("日志文件: {}", path.display()));
    Ok(path)
}

/// 带时间戳的日志输出：同时写 stderr 和日志文件（若已初始化）
pub fn log(msg: &str) {
    let line = format!(
        "[{}] {msg}",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    );
    eprintln!("{line}");
    let path = LOG_PATH.lock().ok().and_then(|g| g.clone());
    if let Some(path) = path
        && let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path)
    {
        let _ = writeln!(f, "{line}");
    }
}

/// 执行一次完整索引并写出 HTML，返回索引前采集的指纹
pub fn index(cfg: &Config) -> Result<u64> {
    let started = Instant::now();
    // 先取指纹再扫描：扫描期间发生的修改会在下次检查时被发现
    let fp = scan::fingerprint(cfg)?;
    let snap = scan::full_scan(cfg)?;
    let generated = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
    render::write_html(cfg, &snap, &generated)?;
    log(&format!(
        "索引完成：{} 个目录，{} 个文件（文本 {}，二进制 {}，超大 {}），耗时 {:.2?} → {}",
        snap.stats.dirs,
        snap.stats.files,
        snap.stats.text,
        snap.stats.binary,
        snap.stats.large,
        started.elapsed(),
        cfg.output.display()
    ));
    Ok(fp)
}

/// 单次检查：指纹变化则重新索引，返回是否发生了索引。
/// 索引失败只记录日志并返回 false，下次检查会重试。
pub fn check_once(cfg: &Config, last_fp: &mut u64) -> bool {
    match scan::fingerprint(cfg) {
        Ok(fp) if fp == *last_fp => {
            log("检查完成：文件无变化，跳过索引");
            false
        }
        Ok(_) => match index(cfg) {
            Ok(fp) => {
                *last_fp = fp;
                true
            }
            Err(e) => {
                log(&format!("索引失败，将在下次检查时重试: {e:#}"));
                false
            }
        },
        Err(e) => {
            log(&format!("检查失败: {e:#}"));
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
            log(&format!("检查失败: {e:#}"));
            false
        }
    }
}

/// 阻塞式定时循环：每隔 cfg.interval 检查一次，变化时调用 on_indexed。
pub fn watch_loop(cfg: &Config, mut last_fp: u64, mut on_indexed: impl FnMut()) {
    log(&format!(
        "每 {} 分钟检查一次是否需要重新索引",
        cfg.interval.as_secs() / 60
    ));
    loop {
        thread::sleep(cfg.interval);
        if check_once(cfg, &mut last_fp) {
            on_indexed();
        }
    }
}
