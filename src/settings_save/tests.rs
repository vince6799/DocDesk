//! 对应 spec `settings-save`（docs/specs/settings-save/spec.md）的行为测试。
//! 每个测试的注释引用其行为 ID（BHV-settings-save-NNN）。

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use super::requires_page_reload;
use crate::LogLevel;
use crate::config::{
    CloseBehavior, Config, DEFAULT_EXCLUDE, DEFAULT_MAX_SIZE_KB, DEFAULT_RECENT_MAX,
    OUTPUT_FILE_NAME, RootDir, Theme,
};
use crate::i18n::Lang;

fn base() -> Config {
    let dir = PathBuf::from("/tmp/docdesk-settings-test");
    Config {
        roots: vec![RootDir {
            label: "t".into(),
            path: dir.clone(),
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
        extensions: ["md", "html", "txt"]
            .iter()
            .map(|s| s.to_string())
            .collect::<HashSet<_>>(),
        exclude: DEFAULT_EXCLUDE.iter().map(|s| s.to_string()).collect(),
        once: false,
        config_path: dir.join("docdesk-test.toml"),
        log_dir: dir,
    }
}

// BHV-settings-save-001: 保存不影响页面输出的设置（扫描间隔）时，不整页重载
#[test]
fn bhv_settings_save_001_interval_change_does_not_reload_page() {
    let old = base();
    let mut new = base();
    new.interval = Duration::from_secs(120 * 60);
    assert!(
        !requires_page_reload(&old, &new),
        "interval change must not reload the page"
    );
}

// BHV-settings-save-002: 保存索引目录变更后，整页重载
#[test]
fn bhv_settings_save_002_roots_change_reloads_page() {
    let old = base();
    let mut new = base();
    new.roots.push(RootDir {
        label: "second".into(),
        path: PathBuf::from("/tmp/docdesk-second"),
    });
    assert!(
        requires_page_reload(&old, &new),
        "roots change must reload the page"
    );
}

// BHV-settings-save-003: 保存排除目录变更后，整页重载
#[test]
fn bhv_settings_save_003_exclude_change_reloads_page() {
    let old = base();
    let mut new = base();
    new.exclude.insert("vendor".into());
    assert!(
        requires_page_reload(&old, &new),
        "exclude change must reload the page"
    );
}

// BHV-settings-save-004: 保存扩展名变更后，整页重载
#[test]
fn bhv_settings_save_004_extensions_change_reloads_page() {
    let old = base();
    let mut new = base();
    new.extensions.insert("pdf".into());
    assert!(
        requires_page_reload(&old, &new),
        "extensions change must reload the page"
    );
}

// BHV-settings-save-005: 保存语言或主题变更后，整页重载（页面由服务端按语言与主题渲染）
#[test]
fn bhv_settings_save_005_language_or_theme_change_reloads_page() {
    let old = base();
    let mut lang = base();
    lang.lang = Lang::ZhCn;
    assert!(
        requires_page_reload(&old, &lang),
        "language change must reload the page"
    );

    let mut theme = base();
    theme.theme = Theme::Dark;
    assert!(
        requires_page_reload(&old, &theme),
        "theme change must reload the page"
    );
}

// BHV-settings-save-009: 保存最近文件数量后，列表在页面内更新，不整页重载
#[test]
fn bhv_settings_save_009_recent_max_change_refreshes_in_page() {
    let old = base();
    let mut new = base();
    new.recent_max = DEFAULT_RECENT_MAX + 50;
    assert!(
        !requires_page_reload(&old, &new),
        "recent_max must refresh in page"
    );
}

use super::{BrowseState, fullview_needs_reopen, parse_browse_state, reload_url, tray_visible};

// BHV-settings-save-002: 重载地址带上保存的文件、视图模式与滚动位置
#[test]
fn bhv_settings_save_002_reload_url_carries_browse_state() {
    let state = BrowseState {
        path: "docs/项目 a.md".into(),
        mode: "source".into(),
        scroll: 420.5,
    };
    let url = reload_url("app://localhost/app", Some(&state)).unwrap();
    let parsed = url::Url::parse(&url).unwrap();
    let restore = parsed
        .query_pairs()
        .find(|(k, _)| k == "restore")
        .map(|(_, v)| v.into_owned())
        .expect("restore parameter");
    assert_eq!(parse_browse_state(&restore), Some(state));
}

// BHV-settings-save-002: 没有浏览状态时地址不带 restore 参数
#[test]
fn bhv_settings_save_002_reload_url_without_state_has_no_restore() {
    let url = reload_url("app://localhost/app", None).unwrap();
    assert!(!url.contains("restore"), "unexpected restore in {url}");
}

// BHV-settings-save-002: 页面没有打开文档（null）或路径为空时，不恢复任何状态
#[test]
fn bhv_settings_save_002_null_or_empty_browse_state_is_none() {
    assert_eq!(parse_browse_state("null"), None);
    assert_eq!(
        parse_browse_state(r#"{"path":"","mode":"render","scroll":0}"#),
        None
    );
    assert_eq!(parse_browse_state("not json"), None);
}

// 浏览状态缺少视图模式与滚动位置时使用默认值（辅助行为，不对应单独的 BHV）
#[test]
fn browse_state_missing_fields_use_defaults() {
    let state = parse_browse_state(r#"{"path":"a.md"}"#).unwrap();
    assert_eq!(state.mode, "render");
    assert_eq!(state.scroll, 0.0);
}

// BHV-settings-save-007: 语言或主题改变时全文视图需要重新打开，否则不需要
#[test]
fn bhv_settings_save_007_fullview_reopens_only_when_lang_or_theme_changes() {
    assert!(fullview_needs_reopen("en", "auto", "zh-CN", "auto"));
    assert!(fullview_needs_reopen("en", "auto", "en", "dark"));
    assert!(!fullview_needs_reopen("en", "auto", "en", "auto"));
}

// BHV-settings-save-008: 全文视图打开且主窗口可见时隐藏托盘；其余情况显示
#[test]
fn bhv_settings_save_008_tray_hidden_only_while_fullview_open_and_main_visible() {
    assert!(!tray_visible(true, true));
    assert!(
        tray_visible(true, false),
        "main hidden to tray: tray must stay visible"
    );
    assert!(tray_visible(false, true));
    assert!(tray_visible(false, false));
}

// ---- 接线检查 ----
// 以下测试用 include_str! 检查 GUI 代码路径确实接上（函数调用与页面入口存在）。
// 它们不能证明页面行为正确；行为本身已在 GUI 中手动验证（见 PR 描述）。
const UI_SRC: &str = include_str!("../bin/docgrove-ui.rs");
const TEMPLATE: &str = include_str!("../template.html");

// BHV-settings-save-001: 监听线程只在分类为需要重载时才触发整页重载
#[test]
fn bhv_settings_save_001_wiring_reload_is_conditional() {
    assert!(
        UI_SRC.contains("requires_page_reload(&cfg, &new_cfg)"),
        "classification not wired"
    );
    assert!(
        UI_SRC.contains("if reload_page {"),
        "reload not gated by classification"
    );
}

// BHV-settings-save-002: 整页重载前读取浏览状态，重载地址带 restore，页面加载后恢复
#[test]
fn bhv_settings_save_002_wiring_reload_saves_and_restores_state() {
    assert!(
        UI_SRC.contains("UserEvent::ReloadWithState"),
        "state not read before reload"
    );
    assert!(
        UI_SRC.contains("reload_url(APP_PAGE_URL, state.as_ref())"),
        "restore url not built"
    );
    assert!(
        TEMPLATE.contains("window.__docDeskBrowseState"),
        "page does not expose state"
    );
    assert!(
        TEMPLATE.contains(r#"get("restore")"#),
        "page does not read restore parameter"
    );
}

// BHV-settings-save-003: 排除目录变更走同一重载与恢复路径
#[test]
fn bhv_settings_save_003_wiring_exclude_uses_reload_path() {
    assert!(
        UI_SRC.contains("requires_page_reload(&cfg, &new_cfg)"),
        "exclude not in classification"
    );
}

// BHV-settings-save-004: 扩展名变更走同一重载与恢复路径
#[test]
fn bhv_settings_save_004_wiring_extensions_use_reload_path() {
    assert!(
        UI_SRC.contains("requires_page_reload(&cfg, &new_cfg)"),
        "extensions not in classification"
    );
}

// BHV-settings-save-005: 语言或主题变更走整页重载，页面以新设置渲染
#[test]
fn bhv_settings_save_005_wiring_lang_or_theme_reloads_page() {
    assert!(
        UI_SRC.contains("UserEvent::ReloadWithState"),
        "reload path missing"
    );
    assert!(
        UI_SRC.contains("requires_page_reload(&cfg, &new_cfg)"),
        "lang/theme not in classification"
    );
}

// BHV-settings-save-006: 保存前询问未保存编辑；取消则不保存（pending 未继续）
#[test]
fn bhv_settings_save_006_wiring_prompt_before_save() {
    assert!(
        UI_SRC.contains("UserEvent::SettingsDirtyChecked"),
        "dirty check not wired"
    );
    assert!(
        UI_SRC.contains("fn request_save_settings"),
        "save request not routed through check"
    );
    assert!(
        TEMPLATE.contains("window.__docDeskAskSettingsSave"),
        "prompt entry missing"
    );
    assert!(
        UI_SRC.contains("app://settings-continue") || UI_SRC.contains("\"settings-continue\""),
        "continue route missing"
    );
}

// BHV-settings-save-007: 语言或主题变化后同步全文视图
#[test]
fn bhv_settings_save_007_wiring_fullview_synced() {
    assert!(
        UI_SRC.contains("sync_fullview_settings(target)"),
        "fullview sync not called"
    );
}

// BHV-settings-save-008: 全文视图打开/关闭与托盘可见性同步
#[test]
fn bhv_settings_save_008_wiring_tray_follows_fullview() {
    assert!(
        UI_SRC.contains("tray.set_visible(visible)"),
        "tray visibility not applied"
    );
    assert!(
        UI_SRC.contains("self.sync_tray_visibility();"),
        "tray visibility not synced"
    );
}

// BHV-settings-save-009: 最近文件数量变化在页面内更新（不重载），并刷新标签数字
#[test]
fn bhv_settings_save_009_wiring_recent_max_updates_in_page() {
    assert!(
        UI_SRC.contains("recent_max_changed"),
        "recent_max change not detected"
    );
    assert!(
        TEMPLATE.contains("window.__docDeskSetRecentMax"),
        "page update entry missing"
    );
    // Windows 检出的文件可能是 CRLF，统一换行后再比较多行片段
    let template = TEMPLATE.replace("\r\n", "\n");
    assert!(
        template.contains("renderTabs();\n  renderSidebar();"),
        "recent tab count not refreshed"
    );
}
