//! 对应 spec `product-name`（docs/specs/product-name/spec.md）的行为测试。
//! 每个测试的名称或注释引用其行为 ID（BHV-product-name-NNN）。

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use crate::LogLevel;
use crate::config::{
    Cli, CloseBehavior, Config, OUTPUT_FILE_NAME, RootDir, Theme, resolve_with, system_log_dir,
};
use crate::i18n::Lang;

fn unique_dir(name: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "docgrove-product-name-{name}-{}-{n}-{nanos}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn empty_cli() -> Cli {
    Cli {
        config: None,
        root: vec![],
        output: None,
        interval: None,
        theme: None,
        max_size: None,
        recent_max: None,
        extensions: vec![],
        exclude: vec![],
        log_dir: None,
        once: false,
        lang: None,
    }
}

fn config_for(dir: &Path) -> Config {
    Config {
        roots: vec![RootDir {
            label: "docs".into(),
            path: dir.to_path_buf(),
        }],
        output: dir.join(OUTPUT_FILE_NAME),
        interval: Duration::from_secs(60 * 60),
        theme: Theme::Auto,
        max_size: 512 * 1024,
        recent_max: 100,
        extensions: ["md", "html", "txt"]
            .into_iter()
            .map(String::from)
            .collect::<HashSet<_>>(),
        exclude: HashSet::new(),
        once: false,
        config_path: dir.join("docgrove.toml"),
        log_dir: dir.to_path_buf(),
        lang_setting: None,
        lang: Lang::En,
        close_behavior: CloseBehavior::Exit,
        check_updates: true,
        log_level: LogLevel::Info,
        log_timing: false,
    }
}

// BHV-product-name-001: 主窗口标题显示 DocGrove
#[test]
fn bhv_product_name_001_window_title_shows_docgrove() {
    // Given 图形应用启动所用的页面；When 查看主窗口标题；Then 标题含 DocGrove，不含 DocDesk
    let dir = unique_dir("title");
    let html = crate::render::app_html(&config_for(&dir), "").unwrap();
    let title_line = html
        .lines()
        .find(|l| l.contains("<title>"))
        .unwrap_or_default();
    assert!(title_line.contains("DocGrove"), "{title_line}");
    assert!(!title_line.contains("DocDesk"), "{title_line}");
    let js_title = html
        .lines()
        .find(|l| l.contains("const APP_TITLE"))
        .unwrap_or_default();
    assert!(js_title.contains("DocGrove"), "{js_title}");
    assert!(!js_title.contains("DocDesk"), "{js_title}");
    let _ = fs::remove_dir_all(&dir);
}

// BHV-product-name-002: 托盘菜单与关于文案显示 DocGrove
#[test]
fn bhv_product_name_002_about_text_uses_docgrove() {
    // Given 所有支持的语言；When 查看关于文案；Then 产品名为 DocGrove，且翻译中不出现 DocDesk
    for lang in [Lang::ZhCn, Lang::ZhTw, Lang::En, Lang::Ja] {
        for key in ["tray.about", "about.title", "about.description"] {
            let text = crate::i18n::tr(lang, key);
            assert!(text.contains("DocGrove"), "{lang:?} {key}: {text}");
            assert!(!text.contains("DocDesk"), "{lang:?} {key}: {text}");
        }
        for (key, value) in crate::i18n::table(lang) {
            assert!(
                !value.contains("DocDesk"),
                "{lang:?} key {key} still shows DocDesk: {value}"
            );
        }
    }
}

// BHV-product-name-003: macOS 应用包使用 DocGrove 名称
#[cfg(unix)]
#[test]
fn bhv_product_name_003_macos_app_bundle_uses_docgrove() {
    // Given 打包脚本与一个可执行文件；When 生成 macOS 应用包；Then 包、显示名、bundle id 与可执行文件均为 DocGrove/docgrove
    let dir = unique_dir("app");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/macos/make-app.sh");
    let bin = dir.join("docgrove");
    fs::write(&bin, b"#!/bin/sh\n").unwrap();
    let out = dir.join("dist");
    let status = std::process::Command::new("bash")
        .arg(&script)
        .arg(&bin)
        .arg(&out)
        .arg("1.2.3")
        .status()
        .unwrap();
    assert!(status.success(), "make-app.sh failed: {status:?}");
    let app = out.join("DocGrove.app");
    assert!(app.is_dir(), "missing {}", app.display());
    let exec = app.join("Contents/MacOS/docgrove");
    assert!(exec.is_file(), "missing {}", exec.display());
    let plist = fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
    for needle in [
        "<key>CFBundleName</key><string>DocGrove</string>",
        "<key>CFBundleDisplayName</key><string>DocGrove</string>",
        "<key>CFBundleIdentifier</key><string>local.docgrove</string>",
        "<key>CFBundleExecutable</key><string>docgrove</string>",
    ] {
        assert!(plist.contains(needle), "plist missing {needle}:\n{plist}");
    }
    let _ = fs::remove_dir_all(&dir);
}

// BHV-product-name-004: 构建产物使用 docgrove 名称
#[test]
fn bhv_product_name_004_build_artifacts_use_docgrove_names() {
    // Given Cargo 清单；When 构建完成；Then 可执行文件为 docgrove 与 docgrove-cli
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let value: toml::Value = toml::from_str(&fs::read_to_string(manifest).unwrap()).unwrap();
    assert_eq!(value["package"]["name"].as_str(), Some("docgrove"));
    let bins: Vec<&str> = value["bin"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["name"].as_str().unwrap())
        .collect();
    assert!(bins.contains(&"docgrove"), "{bins:?}");
    assert!(bins.contains(&"docgrove-cli"), "{bins:?}");
    assert!(!bins.iter().any(|n| n.starts_with("docdesk")), "{bins:?}");
}

// BHV-product-name-005: 命令行工具默认输出 docgrove.html
#[test]
fn bhv_product_name_005_cli_default_output_is_docgrove_html() {
    // Given 配置了根目录且未指定输出；When 解析命令行配置；Then 默认输出为第一个根目录下的 docgrove.html
    let root = unique_dir("output");
    let mut cli = empty_cli();
    cli.root = vec![root.clone()];
    let cfg = resolve_with(cli, Some(unique_dir("cfg").join("docgrove.toml"))).unwrap();
    assert_eq!(cfg.output.file_name().unwrap(), "docgrove.html");
    assert_eq!(
        cfg.output,
        fs::canonicalize(&root).unwrap().join("docgrove.html")
    );
    let _ = fs::remove_dir_all(&root);
}

// BHV-product-name-006: 日志文件与默认日志目录使用新名称
#[test]
fn bhv_product_name_006_log_file_and_default_log_dir_use_new_name() {
    // Given 未配置自定义日志目录；When 写日志；Then 日志文件 docgrove.log，轮转为 docgrove.log.old，默认目录随平台显示 DocGrove/docgrove
    assert_eq!(crate::LOG_FILE_NAME, "docgrove.log");
    let dir = unique_dir("logs");
    let path = crate::init_log(&dir).unwrap();
    assert_eq!(path, dir.join("docgrove.log"));
    assert!(path.exists());
    assert!(!dir.join("docdesk.log").exists());

    fs::write(&path, vec![b'x'; 5 * 1024 * 1024 + 1]).unwrap();
    let rotated = crate::init_log(&dir).unwrap();
    assert!(dir.join("docgrove.log.old").exists());
    assert!(!dir.join("docdesk.log.old").exists());
    assert_eq!(rotated.file_name().unwrap(), "docgrove.log");
    let _ = fs::remove_dir_all(&dir);

    let sys = system_log_dir().unwrap();
    #[cfg(target_os = "macos")]
    assert!(sys.ends_with("Library/Logs/DocGrove"), "{}", sys.display());
    #[cfg(target_os = "windows")]
    assert!(sys.ends_with(r"DocGrove\logs"), "{}", sys.display());
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    assert!(sys.ends_with(".local/state/docgrove"), "{}", sys.display());
}

// BHV-product-name-007: 首次启动复制旧数据目录
#[test]
fn bhv_product_name_007_first_launch_copies_legacy_data_dir() {
    // Given 旧 DocDesk 目录存在而新 DocGrove 目录不存在；When 启动迁移；Then 复制为新目录且旧目录保留
    let base = unique_dir("migrate");
    let old = base.join("DocDesk");
    fs::create_dir_all(old.join("sub")).unwrap();
    fs::write(old.join("docdesk.sqlite3"), b"favorites").unwrap();
    fs::write(old.join("docdesk.toml"), "language = \"ja\"\n").unwrap();
    fs::write(old.join("sub/docdesk.sqlite3-wal"), b"wal").unwrap();

    let migrated = crate::config::migrate_legacy_data_in(&base).unwrap();
    assert!(migrated, "首次启动应执行迁移");
    let new = base.join("DocGrove");
    assert_eq!(fs::read(new.join("docdesk.sqlite3")).unwrap(), b"favorites");
    assert_eq!(
        fs::read_to_string(new.join("docdesk.toml")).unwrap(),
        "language = \"ja\"\n"
    );
    assert_eq!(
        fs::read(new.join("sub/docdesk.sqlite3-wal")).unwrap(),
        b"wal"
    );
    assert!(old.join("docdesk.sqlite3").exists(), "旧目录应保留");
    let _ = fs::remove_dir_all(&base);

    // 启动路径确实调用迁移；收藏/最近文档数据库位于新数据目录，迁移后应用内可见
    let ui = include_str!("../bin/docgrove-ui.rs");
    assert!(
        ui.contains("config::migrate_legacy_data()"),
        "GUI 启动流程应调用 migrate_legacy_data"
    );
    let store_path = crate::store::default_path().unwrap();
    assert!(
        store_path.ends_with(Path::new("DocGrove").join("doc-reader.sqlite3")),
        "数据库应在 DocGrove 数据目录下: {}",
        store_path.display()
    );
}

// BHV-product-name-008: 新数据目录已存在时不迁移也不覆盖
#[test]
fn bhv_product_name_008_existing_new_data_dir_is_not_overwritten() {
    // Given 新旧数据目录都存在；When 启动迁移；Then 不复制，新目录内容不变
    let base = unique_dir("nomigrate");
    fs::create_dir_all(base.join("DocDesk")).unwrap();
    fs::write(base.join("DocDesk/docdesk.sqlite3"), b"old").unwrap();
    fs::create_dir_all(base.join("DocGrove")).unwrap();
    fs::write(base.join("DocGrove/docdesk.sqlite3"), b"new").unwrap();

    let migrated = crate::config::migrate_legacy_data_in(&base).unwrap();
    assert!(!migrated, "新目录已存在时不应迁移");
    assert_eq!(
        fs::read(base.join("DocGrove/docdesk.sqlite3")).unwrap(),
        b"new"
    );
    let _ = fs::remove_dir_all(&base);
}

// BHV-product-name-009: 默认位置只有旧配置文件时复制为 docgrove.toml 并读取
#[test]
fn bhv_product_name_009_legacy_config_is_copied_to_docgrove_toml() {
    // Given 默认位置没有 docgrove.toml 而有旧 docdesk.toml；When 读取默认配置；Then 复制为 docgrove.toml 并按旧配置运行，旧文件保留
    let dir = unique_dir("legacycfg");
    let old_path = dir.join("docdesk.toml");
    let new_path = dir.join("docgrove.toml");
    fs::write(&old_path, "language = \"ja\"\n").unwrap();

    let cfg = resolve_with(empty_cli(), Some(new_path.clone())).unwrap();
    assert_eq!(cfg.lang, Lang::Ja, "应读取旧 docdesk.toml 的配置");
    assert!(new_path.is_file(), "应复制出 docgrove.toml");
    assert_eq!(
        fs::read_to_string(&new_path).unwrap(),
        "language = \"ja\"\n"
    );
    assert_eq!(
        fs::read_to_string(&old_path).unwrap(),
        "language = \"ja\"\n",
        "旧配置文件应保留"
    );
    let _ = fs::remove_dir_all(&dir);
}

// BHV-product-name-010: 默认位置存在 docgrove.toml 时不读取旧配置文件
#[test]
fn bhv_product_name_010_existing_docgrove_toml_ignores_legacy_config() {
    // Given 默认位置已有 docgrove.toml 与旧 docdesk.toml；When 读取默认配置；Then 使用 docgrove.toml 且不改动旧文件
    let dir = unique_dir("newcfg");
    let old_path = dir.join("docdesk.toml");
    let new_path = dir.join("docgrove.toml");
    fs::write(&old_path, "language = \"ja\"\n").unwrap();
    fs::write(&new_path, "language = \"en\"\n").unwrap();

    let cfg = resolve_with(empty_cli(), Some(new_path.clone())).unwrap();
    assert_eq!(cfg.lang, Lang::En);
    assert_eq!(
        fs::read_to_string(&old_path).unwrap(),
        "language = \"ja\"\n",
        "旧文件不得被改动"
    );
    assert_eq!(
        fs::read_to_string(&new_path).unwrap(),
        "language = \"en\"\n"
    );
    let _ = fs::remove_dir_all(&dir);
}
