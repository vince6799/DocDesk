// Windows 发布版不弹出控制台窗口（调试版保留控制台，便于看日志）
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use notify::event::{CreateKind, EventKind, RemoveKind};
use notify::{RecursiveMode, Watcher};
use serde_json::json;
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
#[cfg(target_os = "macos")]
use tao::platform::macos::EventLoopWindowTargetExtMacOS;
#[cfg(target_os = "macos")]
use tao::platform::macos::WindowBuilderExtMacOS;
use tao::window::{Fullscreen, Window, WindowBuilder};
use tray_icon::menu::{Icon as MenuIcon, IconMenuItem, Menu, MenuEvent};
#[cfg(target_os = "macos")]
use tray_icon::menu::{PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
#[cfg(target_os = "linux")]
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};
use wry::http::{Request, Response};
use wry::{WebView, WebViewBuilder, WebViewId};

use docgrove::config::{self, Cli, Config, SettingsInput};
use docgrove::i18n::keyed_error;
use docgrove::store::{self, Store};
use docgrove::update::{CheckOutcome, ReleaseInfo};
use docgrove::{
    log_debug, log_error, log_info, log_timing, log_warn, render, save, scan, settings_save,
};

const SETTINGS_HTML: &str = include_str!("../settings.html");
const APP_TITLE: &str = concat!("DocGrove v", env!("CARGO_PKG_VERSION"));

/// 页面与 Rust 之间的通信采用「导航拦截」：页面把操作编码成 `app://<动作>?参数`
/// 并跳转过去，Rust 端的导航回调拦截这些地址并执行对应操作（不依赖 window.ipc）。
const APP_SCHEME: &str = "app://";

/// 收藏与最近浏览数据库（打开失败时为 None，相关功能不保存）
type SharedStore = Arc<Mutex<Option<Store>>>;

/// 页面路径「标签/相对路径」→ 数据库键（根目录绝对路径, 相对路径）。
/// 标签不在当前配置中时返回 None。
fn to_key(cfg: &Config, label_path: &str) -> Option<(String, String)> {
    let (label, rel) = label_path.split_once('/').unwrap_or((label_path, ""));
    let root = cfg.roots.iter().find(|r| r.label == label)?;
    Some((root.path.to_string_lossy().into_owned(), rel.to_string()))
}

/// 数据库键 → 页面路径（当前标签）。根目录已不在配置中时返回 None。
fn to_label(cfg: &Config, root: &str, rel: &str) -> Option<String> {
    let r = cfg
        .roots
        .iter()
        .find(|r| r.path.to_string_lossy() == root)?;
    Some(if rel.is_empty() {
        r.label.clone()
    } else {
        format!("{}/{rel}", r.label)
    })
}

/// 当前所有根目录的绝对路径（数据库清理时以它为准）
fn root_paths(cfg: &Config) -> Vec<String> {
    cfg.roots
        .iter()
        .map(|r| r.path.to_string_lossy().into_owned())
        .collect()
}

fn logical_abs_path(cfg: &Config, logical: &str) -> Option<PathBuf> {
    let (label, relative) = logical.split_once('/').unwrap_or((logical, ""));
    let root = cfg.roots.iter().find(|root| root.label == label)?;
    if relative.is_empty() {
        return Some(root.path.clone());
    }
    let path = std::path::Path::new(relative);
    if relative.contains('\\')
        || !path
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_)))
    {
        return None;
    }
    Some(root.path.join(path))
}

/// 尚未设置根目录时显示的占位页（点击右上角 ⚙ 设置）；__LANG__、__TEXT__ 由 placeholder_html 替换
const PLACEHOLDER_HTML: &str = r#"<!DOCTYPE html>
<html lang="__LANG__"><head><meta charset="utf-8"><title>DocGrove</title>
<style>
html,body{height:100%;margin:0}
body{display:flex;align-items:center;justify-content:center;text-align:center;
  font:15px/1.7 -apple-system,BlinkMacSystemFont,"PingFang SC","Microsoft YaHei",sans-serif;background:#fff;color:#57606a}
@media (prefers-color-scheme: dark){body{background:#0d1117;color:#9198a1}}
</style></head>
<body><div>__TEXT__</div></body></html>"#;

const ABOUT_HTML: &str = r#"<!doctype html><html lang="__LANG__"><head><meta charset="utf-8">
<style>
html,body{height:100%;margin:0}body{display:flex;align-items:center;justify-content:center;text-align:center;
font:15px/1.7 -apple-system,BlinkMacSystemFont,"PingFang SC","Microsoft YaHei",sans-serif;background:#fff;color:#24292f}
h1{font-size:23px;margin:0 0 4px}.version{color:#57606a;margin:0 0 12px}p{margin:0}#update-status{margin-top:12px;color:#57606a;font-size:13px}
@media(prefers-color-scheme:dark){body{background:#0d1117;color:#e6edf3}.version{color:#9198a1}}
</style></head><body><main><h1>__TITLE__</h1><p class="version">__VERSION__</p><p>__DESCRIPTION__</p><p id="update-status">__UPDATE_STATUS__</p></main></body></html>"#;

fn about_html(lang: docgrove::i18n::Lang, update_status: &str) -> String {
    ABOUT_HTML
        .replace("__LANG__", lang.code())
        .replace("__TITLE__", docgrove::i18n::tr(lang, "about.title"))
        .replace("__VERSION__", APP_TITLE)
        .replace(
            "__DESCRIPTION__",
            docgrove::i18n::tr(lang, "about.description"),
        )
        .replace("__UPDATE_STATUS__", update_status)
}

fn placeholder_html(lang: docgrove::i18n::Lang) -> String {
    PLACEHOLDER_HTML
        .replace("__LANG__", lang.code())
        .replace("__TEXT__", docgrove::i18n::tr(lang, "placeholder"))
}

/// 生成注入脚本：把齿轮按钮的标题替换为当前语言的「设置」
fn inject_js(lang: docgrove::i18n::Lang) -> String {
    let title = serde_json::to_string(docgrove::i18n::tr(lang, "s.title"))
        .unwrap_or_else(|_| "\"Settings\"".into());
    INJECT_JS.replace("__SETTINGS_JSON__", &title)
}

/// 注入到主窗口（docgrove.html）顶部栏右侧的齿轮图标按钮（__SETTINGS_JSON__ 为本地化的「设置」）
const INJECT_JS: &str = r#"
(function () {
  if (window.top !== window) return;
  window.DOC_READER_APP = true; // 告诉页面当前运行在 UI 应用中
  const add = () => {
    if (document.getElementById("docdesk-settings-btn")) return;
    const b = document.createElement("button");
    b.id = "docdesk-settings-btn";
    b.textContent = "⚙";
    b.title = __SETTINGS_JSON__;
    b.setAttribute("aria-label", __SETTINGS_JSON__);
    b.style.cssText = "margin-left:6px;width:30px;height:28px;padding:0;border:1px solid transparent;" +
      "border-radius:6px;background:transparent;font-size:17px;line-height:1;cursor:pointer;" +
      "color:inherit;flex-shrink:0";
    b.onmouseenter = () => { b.style.background = "rgba(127,127,127,.18)"; };
    b.onmouseleave = () => { b.style.background = "transparent"; };
    b.onclick = () => { location.href = "app://settings"; };
    const header = document.querySelector("header");
    if (header) {
      header.appendChild(b);
    } else {
      b.style.cssText += ";position:fixed;top:8px;right:10px;z-index:2147483647";
      document.body.appendChild(b);
    }
  };
  if (document.body) add(); else document.addEventListener("DOMContentLoaded", add);
})();
"#;

/// 事件循环的用户事件：所有 UI 操作都回到主线程处理
enum UserEvent {
    /// 索引完成，主窗口加载新的 URL
    Reload(String),
    /// 整页重载前读到的浏览状态（JSON，见 settings_save::parse_browse_state）
    ReloadWithState(String),
    /// 保存设置前询问主窗口是否有未保存的编辑的结果（BHV-settings-save-006）
    SettingsDirtyChecked(bool),
    /// 文件系统重新扫描完成，通知页面局部刷新而不重载 WebView
    IndexChanged,
    /// 主窗口页面发出的 app:// 导航请求
    MainNav(String),
    /// 设置窗口页面发出的 app:// 导航请求
    SettingsNav(String),
    /// 内容区全屏窗口页面发出的 app:// 导航请求
    FullviewNav(String),
    /// 调试：查询主窗口状态（仅自测使用）
    Debug,
    /// 系统托盘菜单项被点击
    TrayMenu(MenuEvent),
    /// Linux 桌面环境发送的托盘图标激活事件
    #[cfg(target_os = "linux")]
    TrayIcon(TrayIconEvent),
    UpdateCheckStarted,
    UpdateCheckCompleted {
        manual: bool,
        result: std::result::Result<CheckOutcome, String>,
    },
}

#[derive(Clone)]
enum UpdateView {
    NotChecked,
    Checking,
    Current,
    Available(String),
    Failed,
}

enum WatcherCommand {
    Config(Box<Config>),
    FilesystemChanged,
}

struct SettingsWindow {
    window: Window,
    webview: WebView,
}

struct AboutWindow {
    window: Window,
    _webview: WebView,
}

/// 内容区全屏窗口：整个屏幕全屏，只显示当前文档的内容
struct FullviewWindow {
    window: Window,
    webview: WebView,
    /// 打开时的文档路径与语言、主题，用于语言或主题改变后重新打开（BHV-settings-save-007）
    path: String,
    lang_code: String,
    theme_name: String,
}

/// 页面保存请求：路径键（标签/相对路径）与完整内容
#[derive(serde::Deserialize)]
struct SaveRequest {
    path: String,
    content: String,
    #[serde(default = "default_save_encoding")]
    encoding: String,
    #[serde(default)]
    bom: bool,
    #[serde(default)]
    encoding_only: bool,
    #[serde(default)]
    recreate_missing: bool,
    #[serde(default)]
    create_missing_parents: bool,
    #[serde(default = "default_save_line_ending")]
    line_ending: String,
}

fn default_save_encoding() -> String {
    "UTF-8".into()
}

fn default_save_line_ending() -> String {
    "LF".into()
}

/// 自定义协议 doc-reader://localhost/save：页面用 POST（text/plain，JSON 正文）提交编辑内容
/// 自定义协议 doc-reader://localhost 的统一入口：
/// GET  /app          GUI 页面（按层加载的 HTML）
/// GET  /mermaid.js   Mermaid 脚本
/// GET  /tree?path=   某个目录的直接子项
/// GET  /file?path=   某个文件的正文
/// POST /op           文件管理操作；其他 POST 为保存文档
fn save_protocol(
    shared: Arc<Mutex<Config>>,
    store: SharedStore,
    active_reads: Arc<AtomicUsize>,
    baseline: Arc<Mutex<scan::FingerprintBaseline>>,
    self_changes: SelfChangeRegistry,
    startup_started: Instant,
) -> impl Fn(WebViewId, Request<Vec<u8>>) -> Response<Cow<'static, [u8]>> + Send + Sync + 'static {
    move |_id, req| {
        // 每个自定义协议请求（页面、文件、保存、扫描状态等）是一个 UI 请求流程
        let _flow = docgrove::trace::flow("ui-request");
        if req.method().as_str() == "GET" {
            let path = req.uri().path();
            let query = req.uri().query().unwrap_or("");
            if path == "/profile" {
                if docgrove::timing_log_enabled() {
                    let browser_ms = url::form_urlencoded::parse(query.as_bytes())
                        .find(|(key, _)| key == "first_paint_ms")
                        .map(|(_, value)| value.into_owned())
                        .unwrap_or_else(|| "unknown".into());
                    log_timing!(
                        "[startup] first paint: browser={browser_ms} ms, process={:.1} ms",
                        startup_started.elapsed().as_secs_f64() * 1000.0
                    );
                }
                return reply(200, "text/plain; charset=utf-8", b"ok".to_vec());
            }
            if path == "/scan-status" {
                let status = baseline
                    .lock()
                    .map(|state| {
                        json!({
                            "scanning": state.scanning,
                            "processed": state.processed,
                            "failed": state.failed,
                        })
                    })
                    .unwrap_or_else(
                        |_| json!({ "scanning": false, "processed": 0, "failed": true }),
                    );
                return reply(
                    200,
                    "application/json; charset=utf-8",
                    status.to_string().into_bytes(),
                );
            }
            let _active_read = if matches!(path, "/app" | "/mermaid.js" | "/tree" | "/file") {
                active_reads.fetch_add(1, Ordering::Relaxed);
                Some(ActiveReadGuard(active_reads.clone()))
            } else {
                None
            };
            let request_started = Instant::now();
            let response = get_response(&shared, &store, path, query);
            if docgrove::timing_log_enabled() && path == "/app" {
                log_timing!(
                    "[startup] /app page generated: {:.1} ms, process={:.1} ms",
                    request_started.elapsed().as_secs_f64() * 1000.0,
                    startup_started.elapsed().as_secs_f64() * 1000.0
                );
            }
            return response;
        }
        let self_changes = self_changes.clone();
        let (status, json) = match req.uri().path() {
            "/op" => handle_op(
                &shared,
                &store,
                &self_changes,
                req.method().as_str(),
                req.body(),
            ),
            "/lists" => handle_lists(&shared, &store, req.method().as_str(), req.body()),
            _ => handle_save(&shared, &self_changes, req.method().as_str(), req.body()),
        };
        reply(status, "application/json; charset=utf-8", json.into_bytes())
    }
}

struct ActiveReadGuard(Arc<AtomicUsize>);

impl Drop for ActiveReadGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// 环境变量 DOCDESK_STARTUP_PROFILE 存在时强制开启计时日志（兼容旧用法）
fn env_timing_override() -> bool {
    std::env::var_os("DOCDESK_STARTUP_PROFILE").is_some()
}

/// 按配置应用日志级别与计时开关（启动时与保存设置后调用）
fn apply_logging(cfg: &Config) {
    docgrove::apply_log_settings(cfg.log_level, cfg.log_timing || env_timing_override());
}

fn log_startup_profile(started: Instant, stage: &str) {
    {
        log_timing!(
            "[startup] {stage}: {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
}

fn reply(status: u16, content_type: &str, body: Vec<u8>) -> Response<Cow<'static, [u8]>> {
    // 错误响应记录正文前 300 字符，便于定位是哪个请求失败
    if status >= 400 {
        let preview: String = String::from_utf8_lossy(&body).chars().take(300).collect();
        log_warn!("Protocol response HTTP {status} ({content_type}): {preview}");
    }
    Response::builder()
        .status(status)
        .header("Content-Type", content_type)
        .header("Access-Control-Allow-Origin", "*")
        .body(Cow::Owned(body))
        .unwrap_or_else(|_| Response::new(Cow::Borrowed(&b""[..])))
}

/// 在数据库上执行操作；数据库不可用时返回错误
fn with_store<T>(
    store: &SharedStore,
    f: impl FnOnce(&mut Store) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut guard = store.lock().map_err(|_| keyed_error("err.internal", &[]))?;
    let db = guard
        .as_mut()
        .ok_or_else(|| keyed_error("err.database", &[]))?;
    f(db)
}

/// 收藏 / 最近浏览请求（由页面调用）
#[derive(serde::Deserialize)]
struct ListRequest {
    op: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    on: bool,
}

/// 当前界面语言（处理函数入口读取，失败时回退英文）
fn ui_lang(shared: &Mutex<Config>) -> docgrove::i18n::Lang {
    shared
        .lock()
        .map(|c| c.lang)
        .unwrap_or(docgrove::i18n::Lang::En)
}

fn handle_lists(
    shared: &Mutex<Config>,
    store: &SharedStore,
    method: &str,
    body: &[u8],
) -> (u16, String) {
    let lang = ui_lang(shared);
    let fail = |msg: String| serde_json::json!({"ok": false, "error": msg}).to_string();
    if method != "POST" {
        return (405, fail(docgrove::i18n::tr(lang, "err.postOnly").into()));
    }
    let Ok(req) = serde_json::from_slice::<ListRequest>(body) else {
        return (400, fail(docgrove::i18n::tr(lang, "err.badRequest").into()));
    };
    let cfg = match shared.lock() {
        Ok(c) => c.clone(),
        Err(_) => return (500, fail(docgrove::i18n::tr(lang, "err.internal").into())),
    };
    // 只接受属于当前索引根目录的路径
    let Some((root, rel)) = to_key(&cfg, &req.path) else {
        return (
            400,
            fail(docgrove::i18n::tr(lang, "err.outsideIndex").into()),
        );
    };
    let result = with_store(store, |db| match req.op.as_str() {
        "recent" => db.add_recent(&root, &rel, &req.title, cfg.recent_max),
        "fav" => db.set_favorite(&root, &rel, &req.title, req.on),
        "title" => db.set_title(&root, &rel, &req.title),
        "drop" => db.drop_path(&root, &rel),
        other => Err(keyed_error("err.unknownOp", &[other])),
    });
    match result {
        Ok(()) => (200, serde_json::json!({"ok": true}).to_string()),
        Err(e) => {
            log_error!("Failed to save favorites/recent {}: {e:#}", req.op);
            (200, fail(docgrove::i18n::ui_error_text(lang, &e)))
        }
    }
}

fn get_response(
    shared: &Mutex<Config>,
    store: &SharedStore,
    path: &str,
    query: &str,
) -> Response<Cow<'static, [u8]>> {
    const TEXT: &str = "text/plain; charset=utf-8";
    const JSON: &str = "application/json; charset=utf-8";
    let cfg = match shared.lock() {
        Ok(c) => c.clone(),
        Err(_) => return reply(500, TEXT, b"Internal error".to_vec()),
    };
    let rel = url::form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == "path")
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    match path {
        "/app" => {
            let generated = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            match render::app_html(&cfg, &generated) {
                Ok(html) => reply(200, "text/html; charset=utf-8", html.into_bytes()),
                Err(e) => reply(
                    500,
                    TEXT,
                    docgrove::i18n::ui_error_text(ui_lang(shared), &e).into_bytes(),
                ),
            }
        }
        "/lists" => {
            // 读取前清理已不属于任何索引根目录的记录（例如根目录已在设置中移除）
            let roots = root_paths(&cfg);
            let lists = with_store(store, |db| {
                db.prune_roots(&roots)?;
                Ok((db.recent(cfg.recent_max)?, db.favorites()?))
            });
            // 数据库记录 → 页面路径（使用当前标签）；根目录已不存在的记录不返回
            let to_json = |rows: Vec<docgrove::store::Row>| -> Vec<serde_json::Value> {
                rows.into_iter()
                    .filter_map(|r| {
                        to_label(&cfg, &r.root, &r.rel)
                            .map(|path| json!({ "path": path, "title": r.title, "t": r.t }))
                    })
                    .collect()
            };
            let body = match lists {
                Ok((recent, favs)) => json!({ "recent": to_json(recent), "favs": to_json(favs) }),
                Err(e) => {
                    log_error!("Failed to read favorites/recent: {e:#}");
                    json!({ "recent": [], "favs": [] })
                }
            };
            reply(200, JSON, body.to_string().into_bytes())
        }
        "/mermaid.js" => reply(
            200,
            "application/javascript; charset=utf-8",
            render::mermaid_js().as_bytes().to_vec(),
        ),
        "/tree" => {
            let body = match scan::list_children(&cfg, &rel) {
                Ok(children) => json!({ "children": children }),
                Err(e) => json!({ "children": [], "error": format!("{e:#}") }),
            };
            reply(200, JSON, body.to_string().into_bytes())
        }
        "/file" => {
            let body = match scan::read_content(&cfg, &rel) {
                Ok(scan::Content::Text {
                    text,
                    encoding,
                    line_ending,
                }) => {
                    json!({ "text": text, "encoding": encoding.name, "bom": encoding.bom, "line_ending": line_ending.name })
                }
                Ok(scan::Content::Note(note)) => json!({ "note": note }),
                Err(e) => json!({ "note": format!("{e:#}") }),
            };
            reply(200, JSON, body.to_string().into_bytes())
        }
        _ => reply(404, TEXT, b"not found".to_vec()),
    }
}

fn handle_save(
    shared: &Mutex<Config>,
    self_changes: &SelfChangeRegistry,
    method: &str,
    body: &[u8],
) -> (u16, String) {
    let lang = ui_lang(shared);
    let fail = |msg: String| serde_json::json!({"ok": false, "error": msg}).to_string();
    if method != "POST" {
        return (405, fail(docgrove::i18n::tr(lang, "err.postOnly").into()));
    }
    let Ok(req) = serde_json::from_slice::<SaveRequest>(body) else {
        return (400, fail(docgrove::i18n::tr(lang, "err.badRequest").into()));
    };
    let cfg = match shared.lock() {
        Ok(c) => c.clone(),
        Err(_) => return (500, fail(docgrove::i18n::tr(lang, "err.internal").into())),
    };
    let self_change = self_changes.register(
        "save",
        self_file_paths(
            &cfg,
            &req.path,
            req.recreate_missing && req.create_missing_parents,
        ),
    );
    let result = save::write_document_request(
        &cfg.roots,
        &cfg.extensions,
        &req.path,
        &req.content,
        &req.encoding,
        req.bom,
        &req.line_ending,
        cfg.lang,
        req.encoding_only,
        req.recreate_missing,
        req.create_missing_parents,
    );
    self_change.finish(result.is_ok());
    match result {
        Ok((p, size)) => {
            log_info!("Saved: {}", p.display());
            (
                200,
                serde_json::json!({"ok": true, "size": size}).to_string(),
            )
        }
        Err(e) => {
            log_error!("Save failed {}: {}", req.path, save::log_message(&e));
            if let Some(missing) = e.downcast_ref::<save::SourceParentMissing>() {
                (
                    200,
                    serde_json::json!({
                        "ok": false,
                        "code": "source_parent_missing",
                        "path": missing.path.to_string_lossy(),
                    })
                    .to_string(),
                )
            } else if e.downcast_ref::<save::SourceRootMissing>().is_some() {
                (
                    200,
                    serde_json::json!({"ok": false, "code": "root_missing"}).to_string(),
                )
            } else if e.downcast_ref::<save::SourceFileMissing>().is_some() {
                (
                    200,
                    serde_json::json!({"ok": false, "code": "source_deleted"}).to_string(),
                )
            } else if e.downcast_ref::<save::SourceFileAlreadyExists>().is_some() {
                (
                    200,
                    serde_json::json!({"ok": false, "code": "source_exists"}).to_string(),
                )
            } else {
                (200, fail(docgrove::i18n::ui_error_text(lang, &e)))
            }
        }
    }
}

/// 文件管理请求：op = mkdir / mkfile / rename / delete / move
#[derive(serde::Deserialize)]
struct OpRequest {
    op: String,
    #[serde(default)]
    path: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    dest: String,
}

fn add_self_change_path(paths: &mut Vec<(PathBuf, bool)>, path: PathBuf, recursive: bool) {
    if !paths
        .iter()
        .any(|(existing, existing_recursive)| existing == &path && *existing_recursive == recursive)
    {
        paths.push((path.clone(), recursive));
    }
    if let Some(parent) = path.parent().filter(|parent| *parent != path)
        && !paths
            .iter()
            .any(|(existing, recursive)| existing == parent && !*recursive)
    {
        paths.push((parent.to_path_buf(), false));
    }
}

fn self_file_paths(
    cfg: &Config,
    logical: &str,
    include_parent_chain: bool,
) -> Vec<(PathBuf, bool)> {
    let mut paths = Vec::new();
    if let Some(path) = logical_abs_path(cfg, logical) {
        add_self_change_path(&mut paths, path.clone(), false);
        if include_parent_chain {
            let label = logical.split('/').next().unwrap_or_default();
            if let Some(root) = cfg.roots.iter().find(|root| root.label == label) {
                let mut parent = path.parent();
                while let Some(directory) = parent {
                    if !directory.starts_with(&root.path) {
                        break;
                    }
                    add_self_change_path(&mut paths, directory.to_path_buf(), false);
                    if directory == root.path {
                        break;
                    }
                    parent = directory.parent();
                }
            }
        }
    }
    paths
}

fn self_op_paths(cfg: &Config, req: &OpRequest) -> Vec<(PathBuf, bool)> {
    let mut paths = Vec::new();
    let source = logical_abs_path(cfg, &req.path);
    match req.op.as_str() {
        "mkdir" if save::valid_name(&req.name) => {
            if let Some(parent) = logical_abs_path(cfg, &req.path) {
                add_self_change_path(&mut paths, parent.join(&req.name), true);
            }
        }
        "mkfile" if save::valid_name(&req.name) => {
            if let Some(parent) = logical_abs_path(cfg, &req.path) {
                add_self_change_path(&mut paths, parent.join(&req.name), false);
            }
        }
        "delete" => {
            if let Some(source) = source {
                add_self_change_path(&mut paths, source.clone(), source.is_dir());
            }
        }
        "rename" if save::valid_name(&req.name) => {
            if let Some(source) = source {
                let recursive = source.is_dir();
                if let Some(parent) = source.parent() {
                    add_self_change_path(&mut paths, parent.join(&req.name), recursive);
                }
                add_self_change_path(&mut paths, source, recursive);
            }
        }
        "move" => {
            if let (Some(source), Some(destination)) = (source, logical_abs_path(cfg, &req.dest)) {
                let recursive = source.is_dir();
                if let Some(name) = source.file_name() {
                    add_self_change_path(&mut paths, destination.join(name), recursive);
                }
                add_self_change_path(&mut paths, destination, false);
                add_self_change_path(&mut paths, source, recursive);
            }
        }
        _ => {}
    }
    paths
}

fn handle_op(
    shared: &Mutex<Config>,
    store: &SharedStore,
    self_changes: &SelfChangeRegistry,
    method: &str,
    body: &[u8],
) -> (u16, String) {
    let lang = ui_lang(shared);
    let fail = |msg: String| serde_json::json!({"ok": false, "error": msg}).to_string();
    if method != "POST" {
        return (405, fail(docgrove::i18n::tr(lang, "err.postOnly").into()));
    }
    let Ok(req) = serde_json::from_slice::<OpRequest>(body) else {
        return (400, fail(docgrove::i18n::tr(lang, "err.badRequest").into()));
    };
    let cfg = match shared.lock() {
        Ok(c) => c.clone(),
        Err(_) => return (500, fail(docgrove::i18n::tr(lang, "err.internal").into())),
    };
    let self_change = self_changes.register(&req.op, self_op_paths(&cfg, &req));
    let result: anyhow::Result<String> = match req.op.as_str() {
        "mkdir" => save::create_dir(&cfg.roots, &req.path, &req.name, cfg.lang),
        "mkfile" => save::create_file(&cfg.roots, &cfg.extensions, &req.path, &req.name, cfg.lang),
        "rename" => save::rename(&cfg.roots, &cfg.extensions, &req.path, &req.name, cfg.lang),
        "delete" => save::delete(&cfg.roots, &req.path, cfg.lang).map(|_| String::new()),
        "move" => save::move_into(&cfg.roots, &req.path, &req.dest, cfg.lang),
        other => Err(keyed_error("err.unknownOp", &[other])),
    };
    self_change.finish(result.is_ok());
    match result {
        Ok(new_path) => {
            log_info!("File op {}: {} -> {}", req.op, req.path, new_path);
            // 收藏 / 最近浏览同步：改名、移动更新路径，删除移除记录
            let synced = match (
                req.op.as_str(),
                to_key(&cfg, &req.path),
                to_key(&cfg, &new_path),
            ) {
                ("rename" | "move", Some(old), Some(new)) => with_store(store, |db| {
                    db.remap_path((&old.0, &old.1), (&new.0, &new.1))
                }),
                ("delete", Some(old), _) => with_store(store, |db| db.drop_path(&old.0, &old.1)),
                _ => Ok(()),
            };
            if let Err(e) = synced {
                log_error!("Failed to sync favorites/recent: {e:#}");
            }
            // 页面按层加载，操作结果由页面本地更新，不需要重新索引
            (
                200,
                serde_json::json!({"ok": true, "path": new_path}).to_string(),
            )
        }
        Err(e) => {
            log_error!(
                "File op failed {} {}: {}",
                req.op,
                req.path,
                save::log_message(&e)
            );
            (200, fail(docgrove::i18n::ui_error_text(lang, &e)))
        }
    }
}

struct Ui {
    cfg: Config,
    /// 与自定义协议共享的配置（设置变化时同步更新）
    shared_cfg: Arc<Mutex<Config>>,
    /// 收藏与最近浏览数据库
    store: SharedStore,
    /// GUI 目录/正文读取中的请求数；后台指纹扫描会让这些请求先执行
    active_reads: Arc<AtomicUsize>,
    /// 后台指纹扫描状态，供左侧状态栏按需读取
    scan_status: Arc<Mutex<scan::FingerprintBaseline>>,
    /// 忽略由应用自身文件操作产生的文件系统通知
    self_changes: SelfChangeRegistry,
    /// 内容区全屏窗口（同一时间最多一个）
    fullview: Option<FullviewWindow>,
    /// 等待未保存编辑确认的设置保存请求（BHV-settings-save-006）
    pending_settings: Option<String>,
    /// 把新配置发给后台索引线程
    tx: mpsc::Sender<WatcherCommand>,
    /// 自动更新检查接收配置变化
    update_tx: mpsc::Sender<Config>,
    update_cache_path: PathBuf,
    update_view: UpdateView,
    update_notice: Option<ReleaseInfo>,
    update_menu_item: Option<IconMenuItem>,
    proxy: EventLoopProxy<UserEvent>,
    window: Window,
    webview: WebView,
    settings: Option<SettingsWindow>,
    tray: Option<TrayIcon>,
    about: Option<AboutWindow>,

    /// 自测步骤计数
    dbg_step: u8,
}

/// GUI 页面地址：由自定义协议实时生成（只含每个根目录的第一层，其余按需读取）
const APP_PAGE_URL: &str = "doc-reader://localhost/app";

/// 应用图标（256×256 RGBA PNG），托盘图标与窗口图标共用，和安装包里的图标保持一致
const APP_ICON_PNG: &[u8] = include_bytes!("../../packaging/linux/docgrove.png");

/// 托盘菜单项图标（36×36 RGBA PNG，SVG 源文件在 assets/tray/）
const TRAY_ICON_OPEN: &[u8] = include_bytes!("../../assets/tray/open.png");
const TRAY_ICON_SETTINGS: &[u8] = include_bytes!("../../assets/tray/settings.png");
const TRAY_ICON_ABOUT: &[u8] = include_bytes!("../../assets/tray/about.png");
const TRAY_ICON_CHECK_UPDATES: &[u8] = include_bytes!("../../assets/tray/check-updates.png");
const TRAY_ICON_UPDATE: &[u8] = include_bytes!("../../assets/tray/update.png");
const TRAY_ICON_QUIT: &[u8] = include_bytes!("../../assets/tray/quit.png");

/// 解码 PNG 为 RGBA 像素，返回 (像素, 宽, 高)
fn decode_rgba_png(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .context("Failed to read PNG image")?;
    let size = reader
        .output_buffer_size()
        .context("PNG image is too large")?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .context("Failed to decode PNG image")?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err(anyhow!("PNG image must be 8-bit RGBA"));
    }
    buf.truncate(info.buffer_size());
    Ok((buf, info.width, info.height))
}

/// 解码应用图标为 RGBA 像素，返回 (像素, 宽, 高)
fn app_icon_rgba() -> Result<(Vec<u8>, u32, u32)> {
    decode_rgba_png(APP_ICON_PNG)
}

fn app_tray_icon() -> Result<Icon> {
    let (rgba, width, height) = app_icon_rgba()?;
    Icon::from_rgba(rgba, width, height).context("Failed to create system tray icon image")
}

fn menu_icon(bytes: &[u8]) -> Result<MenuIcon> {
    let (rgba, width, height) = decode_rgba_png(bytes)?;
    MenuIcon::from_rgba(rgba, width, height).context("Failed to create menu item icon")
}

fn tray_menu_item(id: &str, text: &str, enabled: bool, icon_png: &[u8]) -> Result<IconMenuItem> {
    let icon = menu_icon(icon_png)?;
    let item = IconMenuItem::with_id(id, text, enabled, None, None);
    // macOS 模板图标只用 alpha 通道，由系统按菜单明暗着色；其他平台直接使用蓝色图标。
    #[cfg(target_os = "macos")]
    item.set_icon_templated(Some(icon));
    #[cfg(not(target_os = "macos"))]
    item.set_icon(Some(icon));
    Ok(item)
}

/// 主窗口图标（macOS 使用 .app 包里的 icns，此处主要服务 Linux / Windows 运行时）
fn app_window_icon() -> Option<tao::window::Icon> {
    let (rgba, width, height) = app_icon_rgba().ok()?;
    tao::window::Icon::from_rgba(rgba, width, height).ok()
}

/// 弹出窗口（设置、关于）的构建器。macOS 上关闭自动合并标签页：
/// 主窗口全屏时，系统会把新窗口合并为主窗口的标签页，而设置必须保持独立的弹出窗口。
fn popup_window_builder() -> WindowBuilder {
    #[cfg(target_os = "macos")]
    {
        WindowBuilder::new().with_automatic_window_tabbing(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        WindowBuilder::new()
    }
}

fn send_reload(proxy: &EventLoopProxy<UserEvent>) {
    let _ = proxy.send_event(UserEvent::Reload(APP_PAGE_URL.into()));
}

fn send_index_changed(proxy: &EventLoopProxy<UserEvent>) {
    let _ = proxy.send_event(UserEvent::IndexChanged);
}

fn send_update_check(
    proxy: EventLoopProxy<UserEvent>,
    cache_path: PathBuf,
    manual: bool,
    force: bool,
) {
    let _ = proxy.send_event(UserEvent::UpdateCheckStarted);
    // 每次检查是独立的流程，不沿用调度循环或事件的 trace id
    docgrove::trace::spawn_flow(docgrove::trace::FLOW_UPDATE_CHECK, move || {
        let result =
            docgrove::update::check_for_update(env!("CARGO_PKG_VERSION"), &cache_path, force)
                .map_err(|error| format!("{error:#}"));
        let _ = proxy.send_event(UserEvent::UpdateCheckCompleted { manual, result });
    });
}

fn spawn_update_scheduler(
    initial_cfg: Config,
    rx: Receiver<Config>,
    proxy: EventLoopProxy<UserEvent>,
    cache_path: PathBuf,
) {
    thread::spawn(move || {
        let mut cfg = initial_cfg;
        let mut next_check = Instant::now();
        loop {
            if cfg.check_updates && Instant::now() >= next_check {
                send_update_check(proxy.clone(), cache_path.clone(), false, false);
                next_check = Instant::now() + Duration::from_secs(24 * 60 * 60);
            }

            let wait = if cfg.check_updates {
                next_check.saturating_duration_since(Instant::now())
            } else {
                Duration::from_secs(24 * 60 * 60)
            };
            match rx.recv_timeout(wait) {
                Ok(new_cfg) => {
                    let enabling = !cfg.check_updates && new_cfg.check_updates;
                    cfg = new_cfg;
                    if enabling {
                        next_check = Instant::now();
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

const FS_QUIET_PERIOD: Duration = Duration::from_millis(800);
const FS_MAX_BATCH_PERIOD: Duration = Duration::from_secs(5);

#[derive(Clone)]
struct WatchFilter {
    roots: Vec<PathBuf>,
    output: PathBuf,
    extensions: std::collections::HashSet<String>,
    exclude: std::collections::HashSet<String>,
}

impl WatchFilter {
    fn from_config(cfg: &Config) -> Self {
        Self {
            roots: cfg.roots.iter().map(|root| root.path.clone()).collect(),
            output: cfg.output.clone(),
            extensions: cfg.extensions.clone(),
            exclude: cfg.exclude.clone(),
        }
    }

    fn update(&mut self, cfg: &Config) {
        *self = Self::from_config(cfg);
    }

    fn includes(&self, event: &notify::Event) -> bool {
        if event.kind.is_access() {
            return false;
        }
        if event.paths.is_empty() {
            return true;
        }

        event
            .paths
            .iter()
            .any(|path| self.includes_path(path, event.kind))
    }

    fn includes_path(&self, path: &std::path::Path, kind: EventKind) -> bool {
        if kind.is_access() {
            return false;
        }

        let folder_event = matches!(
            kind,
            EventKind::Create(CreateKind::Folder)
                | EventKind::Remove(RemoveKind::Folder)
                | EventKind::Remove(RemoveKind::Any)
        );

        if path == self.output {
            return false;
        }
        let Some(root) = self.roots.iter().find(|root| path.starts_with(root)) else {
            return false;
        };
        if path
            .strip_prefix(root)
            .ok()
            .into_iter()
            .flat_map(|relative| relative.components())
            .any(|part| {
                self.exclude
                    .contains(part.as_os_str().to_string_lossy().as_ref())
            })
        {
            return false;
        }

        if folder_event || path.is_dir() {
            return true;
        }
        if path.is_file() {
            return path
                .extension()
                .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
                .is_some_and(|extension| self.extensions.contains(&extension));
        }

        match path.extension() {
            Some(extension) => self
                .extensions
                .contains(&extension.to_string_lossy().to_ascii_lowercase()),
            None => true,
        }
    }
}

#[derive(Clone, Default)]
struct SelfChangeRegistry {
    entries: Arc<Mutex<Vec<SelfChangeEntry>>>,
    next_id: Arc<AtomicU64>,
}

struct SelfChangeEntry {
    id: u64,
    operation: String,
    path: PathBuf,
    recursive: bool,
    logged: bool,
    expires_at: Option<Instant>,
}

struct SelfChangeGuard {
    registry: SelfChangeRegistry,
    id: u64,
    succeeded: bool,
}

impl SelfChangeRegistry {
    fn register(&self, operation: &str, paths: Vec<(PathBuf, bool)>) -> SelfChangeGuard {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut entries) = self.entries.lock() {
            let now = Instant::now();
            entries.retain(|entry| entry.expires_at.is_none_or(|expires| expires > now));
            entries.extend(paths.into_iter().map(|(path, recursive)| SelfChangeEntry {
                id,
                operation: operation.to_owned(),
                path,
                recursive,
                logged: false,
                expires_at: None,
            }));
        }
        SelfChangeGuard {
            registry: self.clone(),
            id,
            succeeded: false,
        }
    }

    fn matching_operation(&self, path: &std::path::Path) -> Option<(String, bool)> {
        let Ok(mut entries) = self.entries.lock() else {
            return None;
        };
        let now = Instant::now();
        entries.retain(|entry| entry.expires_at.is_none_or(|expires| expires > now));
        let matched = entries.iter().find(|entry| {
            path == entry.path || (entry.recursive && path.starts_with(&entry.path))
        })?;
        let id = matched.id;
        let operation = matched.operation.clone();
        let should_log = !entries.iter().any(|entry| entry.id == id && entry.logged);
        if should_log {
            for entry in entries.iter_mut().filter(|entry| entry.id == id) {
                entry.logged = true;
            }
        }
        Some((operation, should_log))
    }
}

impl SelfChangeGuard {
    fn finish(mut self, succeeded: bool) {
        self.succeeded = succeeded;
    }
}

impl Drop for SelfChangeGuard {
    fn drop(&mut self) {
        if let Ok(mut entries) = self.registry.entries.lock() {
            if self.succeeded {
                // Filesystem notifications may arrive after the write/move syscall returns.
                let expires_at = Instant::now() + Duration::from_secs(2);
                for entry in entries.iter_mut().filter(|entry| entry.id == self.id) {
                    entry.expires_at = Some(expires_at);
                }
            } else {
                // Failed operations should not hide a real external change at the same path.
                entries.retain(|entry| entry.id != self.id);
            }
        }
    }
}

fn watch_roots(cfg: &Config) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = cfg.roots.iter().map(|root| root.path.clone()).collect();
    roots.sort_by_key(|path| path.components().count());
    roots.dedup();

    let mut minimal = Vec::new();
    for root in roots {
        if !minimal
            .iter()
            .any(|parent: &PathBuf| root.starts_with(parent))
        {
            minimal.push(root);
        }
    }
    minimal
}

fn sync_filesystem_watches(
    watcher: Option<&mut notify::RecommendedWatcher>,
    watched_roots: &mut Vec<PathBuf>,
    cfg: &Config,
) {
    let Some(watcher) = watcher else {
        return;
    };
    let wanted = watch_roots(cfg);
    let mut retained = Vec::new();
    for root in watched_roots.drain(..) {
        if wanted.contains(&root) {
            retained.push(root);
        } else if let Err(error) = watcher.unwatch(&root) {
            log_warn!("Failed to stop watching root {}: {error}", root.display());
            retained.push(root);
        }
    }
    *watched_roots = retained;

    for root in wanted {
        if watched_roots.contains(&root) {
            continue;
        }
        match watcher.watch(&root, RecursiveMode::Recursive) {
            Ok(()) => {
                log_info!("Started watching root: {}", root.display());
                watched_roots.push(root);
            }
            Err(error) => log_error!("Failed to watch root {}: {error}", root.display()),
        }
    }
}

fn update_fs_batch_deadlines(
    latest_activity: &Arc<Mutex<Option<Instant>>>,
    observed_activity: &mut Option<Instant>,
    quiet_deadline: &mut Option<Instant>,
    max_deadline: &mut Option<Instant>,
) {
    let latest = latest_activity.lock().ok().and_then(|activity| *activity);
    if let Some(event_time) = latest.filter(|_| latest != *observed_activity) {
        if max_deadline.is_none() {
            *max_deadline = Some(event_time + FS_MAX_BATCH_PERIOD);
        }
        *quiet_deadline = Some(event_time + FS_QUIET_PERIOD);
        *observed_activity = latest;
    }
}

#[allow(clippy::too_many_arguments)]
fn start_background_fingerprint(
    cfg: Config,
    generation: u64,
    baseline: Arc<Mutex<scan::FingerprintBaseline>>,
    active_reads: Arc<AtomicUsize>,
    proxy: EventLoopProxy<UserEvent>,
    active_cancel: &mut Option<Arc<AtomicBool>>,
    startup_started: Instant,
    log_startup_completion: bool,
    compare_existing: bool,
) {
    if let Some(previous) = active_cancel.take() {
        previous.store(true, Ordering::Relaxed);
    }
    let cancelled = Arc::new(AtomicBool::new(false));
    *active_cancel = Some(cancelled.clone());
    if let Ok(mut state) = baseline.lock() {
        state.generation = generation;
        if !compare_existing {
            state.value = None;
        }
        state.scanning = true;
        state.processed = 0;
        state.failed = false;
        state.retry_after = None;
    }

    // 扫描线程由监听线程派生，但开始自己的新流程（见 BHV-logging-005）
    let scan_cfg = cfg;
    let scan_cancelled = cancelled;
    let scan_reads = active_reads;
    let notify = proxy;
    scan::spawn_fingerprint_scan(
        move |report: &mut dyn FnMut(u64)| {
            scan::fingerprint_cancellable(&scan_cfg, &scan_cancelled, &scan_reads, report)
        },
        generation,
        baseline,
        move || send_index_changed(&notify),
        startup_started,
        log_startup_completion,
    );
}

/// 后台线程：监听目录变化、合并短时间内的文件活动，并保留周期指纹扫描作为兜底。
#[allow(clippy::too_many_arguments)]
fn spawn_watcher(
    cfg: Config,
    rx: Receiver<WatcherCommand>,
    command_tx: mpsc::Sender<WatcherCommand>,
    self_changes: SelfChangeRegistry,
    proxy: EventLoopProxy<UserEvent>,
    active_reads: Arc<AtomicUsize>,
    baseline: Arc<Mutex<scan::FingerprintBaseline>>,
    startup_started: Instant,
) {
    thread::spawn(move || {
        let mut cfg = cfg;
        let mut active_cancel = None;
        let mut generation = 0u64;
        let filter = Arc::new(Mutex::new(WatchFilter::from_config(&cfg)));
        let event_filter = filter.clone();
        let latest_activity = Arc::new(Mutex::new(None::<Instant>));
        let callback_activity = latest_activity.clone();
        let event_queued = Arc::new(AtomicBool::new(false));
        let callback_queued = event_queued.clone();
        let event_tx = command_tx.clone();
        let callback_self_changes = self_changes.clone();
        let mut filesystem_watcher = match notify::recommended_watcher(
            move |result: notify::Result<notify::Event>| match result {
                Ok(event) => {
                    let classified = event_filter
                        .lock()
                        .map(|current_filter| {
                            let mut app_paths = Vec::new();
                            let mut external_paths = Vec::new();
                            if event.paths.is_empty() {
                                if current_filter.includes(&event) {
                                    external_paths.push("<event has no paths>".to_owned());
                                }
                            } else {
                                for path in &event.paths {
                                    if !current_filter.includes_path(path, event.kind) {
                                        continue;
                                    }
                                    if let Some((operation, should_log)) =
                                        callback_self_changes.matching_operation(path)
                                    {
                                        if should_log {
                                            app_paths.push((operation, path.display().to_string()));
                                        }
                                    } else {
                                        external_paths.push(path.display().to_string());
                                    }
                                }
                            }
                            (app_paths, external_paths)
                        })
                        .unwrap_or_else(|_| {
                            (
                                Vec::new(),
                                event
                                    .paths
                                    .iter()
                                    .map(|path| path.display().to_string())
                                    .collect(),
                            )
                        });

                    if !classified.0.is_empty() {
                        let details = classified
                            .0
                            .iter()
                            .map(|(operation, path)| format!("{operation}: {path}"))
                            .collect::<Vec<_>>()
                            .join(", ");
                        log_debug!("Ignoring self-initiated filesystem notification: {details}");
                    }
                    if !classified.1.is_empty() {
                        if let Ok(mut last_event) = callback_activity.lock() {
                            *last_event = Some(Instant::now());
                        }
                        if !callback_queued.swap(true, Ordering::Relaxed) {
                            let paths = classified
                                .1
                                .iter()
                                .take(5)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", ");
                            let remaining = classified.1.len().saturating_sub(5);
                            let suffix = if remaining > 0 {
                                format!(" and {remaining} more")
                            } else {
                                String::new()
                            };
                            log_info!(
                                "External filesystem change detected: kind={:?}, paths={paths}{suffix}; queued for coalesced scan",
                                event.kind
                            );
                            if event_tx.send(WatcherCommand::FilesystemChanged).is_err() {
                                callback_queued.store(false, Ordering::Relaxed);
                            }
                        }
                    }
                }
                Err(error) => log_error!("Filesystem watcher error: {error}"),
            },
        ) {
            Ok(watcher) => Some(watcher),
            Err(error) => {
                log_warn!(
                    "Failed to start filesystem watcher, falling back to periodic scan: {error}"
                );
                None
            }
        };
        let mut watched_roots = Vec::new();
        sync_filesystem_watches(filesystem_watcher.as_mut(), &mut watched_roots, &cfg);

        if cfg.root_is_set() {
            start_background_fingerprint(
                cfg.clone(),
                generation,
                baseline.clone(),
                active_reads.clone(),
                proxy.clone(),
                &mut active_cancel,
                startup_started,
                true,
                false,
            );
        } else if let Ok(mut state) = baseline.lock() {
            state.value = Some(0);
        }

        log_info!(
            "Checking fingerprints every {} min and watching roots for changes",
            cfg.interval.as_secs() / 60
        );
        let mut next_periodic = Instant::now() + cfg.interval;
        let mut observed_activity = None;
        let mut quiet_deadline = None;
        let mut max_deadline = None;
        let mut fs_refresh_due = false;

        loop {
            update_fs_batch_deadlines(
                &latest_activity,
                &mut observed_activity,
                &mut quiet_deadline,
                &mut max_deadline,
            );
            let now = Instant::now();
            if quiet_deadline
                .zip(max_deadline)
                .map(|(quiet, max)| now >= quiet.min(max))
                .unwrap_or(false)
            {
                quiet_deadline = None;
                max_deadline = None;
                fs_refresh_due = true;
            }

            let (value, scanning, failed, retry_after) = baseline
                .lock()
                .map(|state| (state.value, state.scanning, state.failed, state.retry_after))
                .unwrap_or((None, false, false, None));

            if cfg.root_is_set() && !scanning {
                let retry_ready = retry_after.map(|at| now >= at).unwrap_or(true);
                let should_retry = (failed && retry_ready) || value.is_none();
                let scan_for_fs_change = fs_refresh_due;
                let periodic_scan = now >= next_periodic;
                if scan_for_fs_change || should_retry || periodic_scan {
                    let compare_existing = value.is_some();
                    if scan_for_fs_change {
                        event_queued.store(false, Ordering::Relaxed);
                        log_debug!("Detected root changes, starting coalesced fingerprint scan");
                    }
                    start_background_fingerprint(
                        cfg.clone(),
                        generation,
                        baseline.clone(),
                        active_reads.clone(),
                        proxy.clone(),
                        &mut active_cancel,
                        startup_started,
                        false,
                        compare_existing,
                    );
                    fs_refresh_due = false;
                    next_periodic = now + cfg.interval;
                }
            } else if !cfg.root_is_set() && now >= next_periodic {
                next_periodic = now + cfg.interval;
            }

            let baseline_pending = scanning || failed || value.is_none();
            let mut next_wake = next_periodic;
            if baseline_pending {
                next_wake = next_wake.min(now + Duration::from_secs(1));
            }
            if let Some(deadline) = quiet_deadline
                .zip(max_deadline)
                .map(|(quiet, max)| quiet.min(max))
            {
                next_wake = next_wake.min(deadline);
            }
            let wait = next_wake.saturating_duration_since(Instant::now());

            match rx.recv_timeout(wait) {
                Ok(WatcherCommand::Config(new_cfg)) => {
                    // 配置变更是 spec 中的流程入口：每次变更开始一个新的流程
                    let _flow = docgrove::trace::flow(docgrove::trace::FLOW_CONFIG_CHANGE);
                    let reload_page = settings_save::requires_page_reload(&cfg, &new_cfg);
                    let roots_changed = cfg.roots != new_cfg.roots;
                    let indexing_scope_changed = roots_changed
                        || cfg.output != new_cfg.output
                        || cfg.extensions != new_cfg.extensions
                        || cfg.exclude != new_cfg.exclude;
                    cfg = *new_cfg;
                    if let Ok(mut current_filter) = filter.lock() {
                        current_filter.update(&cfg);
                    }
                    if roots_changed {
                        sync_filesystem_watches(
                            filesystem_watcher.as_mut(),
                            &mut watched_roots,
                            &cfg,
                        );
                    }
                    next_periodic = Instant::now() + cfg.interval;
                    if indexing_scope_changed {
                        generation = generation.wrapping_add(1);
                        fs_refresh_due = false;
                        quiet_deadline = None;
                        max_deadline = None;
                        log_info!(
                            "Index scope updated ({} roots), recomputing fingerprint",
                            cfg.roots.len()
                        );
                        if cfg.root_is_set() {
                            start_background_fingerprint(
                                cfg.clone(),
                                generation,
                                baseline.clone(),
                                active_reads.clone(),
                                proxy.clone(),
                                &mut active_cancel,
                                startup_started,
                                false,
                                false,
                            );
                        } else {
                            if let Some(previous) = active_cancel.take() {
                                previous.store(true, Ordering::Relaxed);
                            }
                            if let Ok(mut state) = baseline.lock() {
                                state.generation = generation;
                                state.value = Some(0);
                                state.scanning = false;
                                state.processed = 0;
                                state.failed = false;
                                state.retry_after = None;
                            }
                        }
                    } else {
                        log_debug!(
                            "Config updated, index scope unchanged, skipping fingerprint scan"
                        );
                    }
                    if reload_page {
                        send_reload(&proxy);
                    }
                }
                Ok(WatcherCommand::FilesystemChanged) => {
                    update_fs_batch_deadlines(
                        &latest_activity,
                        &mut observed_activity,
                        &mut quiet_deadline,
                        &mut max_deadline,
                    );
                    next_periodic = Instant::now() + cfg.interval;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
}

/// 把 JSON 嵌入 <script>，防止 </script> 提前闭合
fn script_json(value: &serde_json::Value) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "null".into())
        .replace("</", "<\\/")
}

/// 导航回调：只拦截 app:// 地址，其余放行
fn intercept(
    proxy: EventLoopProxy<UserEvent>,
    make: fn(String) -> UserEvent,
) -> impl Fn(String) -> bool + 'static {
    move |url: String| {
        if url.starts_with(APP_SCHEME) {
            let _ = proxy.send_event(make(url));
            false
        } else {
            true
        }
    }
}

/// 解析 `app://save?root=...&intervalMinutes=...` 形式的表单提交
/// 读取 app:// 地址中的查询参数
fn query_value(url: &str, key: &str) -> Option<String> {
    url::Url::parse(url)
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

fn settings_from_url(url: &str) -> Result<SettingsInput> {
    let parsed = url::Url::parse(url).context("Failed to parse settings URL")?;
    let get = |key: &str| -> Result<String> {
        parsed
            .query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
            .ok_or_else(|| keyed_error("err.formField", &[key]))
    };
    let interval_minutes: u64 = get("intervalMinutes")?
        .trim()
        .parse()
        .map_err(|_| keyed_error("err.intervalInt", &[]))?;
    let max_size_kb: u64 = get("maxSizeKb")?
        .trim()
        .parse()
        .map_err(|_| keyed_error("err.embedInt", &[]))?;
    let recent_max: u64 = get("recentMax")?
        .trim()
        .parse()
        .map_err(|_| keyed_error("err.recentInt", &[]))?;
    // 根目录可能出现多次（每个目录一个 root 参数）
    let roots: Vec<String> = parsed
        .query_pairs()
        .filter(|(k, _)| k == "root")
        .map(|(_, v)| v.into_owned())
        .collect();
    Ok(SettingsInput {
        roots,
        interval_minutes,
        theme: get("theme")?,
        max_size_kb,
        recent_max,
        extensions: get("extensions")?,
        exclude: parsed
            .query_pairs()
            .find(|(k, _)| k == "exclude")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default(),
        log_dir: get("logDir")?,
        // 旧表单可能没有该字段，缺省为跟随系统
        language: parsed
            .query_pairs()
            .find(|(k, _)| k == "language")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default(),
        close_behavior: parsed
            .query_pairs()
            .find(|(k, _)| k == "closeBehavior")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_else(|| "exit".into()),
        check_updates: parsed
            .query_pairs()
            .find(|(k, _)| k == "checkUpdates")
            .map(|(_, v)| v == "true")
            .unwrap_or(true),
        log_level: parsed
            .query_pairs()
            .find(|(k, _)| k == "logLevel")
            .map(|(_, v)| v.into_owned())
            .unwrap_or_default(),
        log_timing: parsed
            .query_pairs()
            .find(|(k, _)| k == "logTiming")
            .map(|(_, v)| v == "true")
            .unwrap_or(false),
    })
}

impl Ui {
    fn open_settings(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        if let Some(s) = &self.settings {
            s.window.set_visible(true);
            s.window.set_focus();
            return;
        }
        let mut extra_excludes: Vec<String> = self
            .cfg
            .exclude
            .iter()
            .filter(|entry| !docgrove::config::DEFAULT_EXCLUDE.contains(&entry.as_str()))
            .cloned()
            .collect();
        extra_excludes.sort();
        let init = serde_json::json!({
            "roots": self.cfg.roots.iter().map(|r| r.path.to_string_lossy().into_owned()).collect::<Vec<_>>(),
            "maxRoots": docgrove::config::MAX_ROOTS,
            "maxExcludes": docgrove::config::MAX_EXTRA_EXCLUDES,
            "intervalMinutes": self.cfg.interval.as_secs() / 60,
            "theme": self.cfg.theme.as_str(),
            "maxSizeKb": self.cfg.max_size / 1024,
            "recentMax": self.cfg.recent_max,
            "extensions": self.cfg.extensions.iter().cloned().collect::<Vec<_>>().join(", "),
            "exclude": extra_excludes.join("\n"),
            "logDir": self.cfg.log_dir.to_string_lossy(),
            "logDirMode": if docgrove::config::system_log_dir().ok().as_ref() == Some(&self.cfg.log_dir) { "system" } else { "custom" },
            "systemLogDir": docgrove::config::system_log_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
            "language": self.cfg.lang_setting.map(|l| l.code()).unwrap_or("auto"),
            "closeBehavior": self.cfg.close_behavior.as_str(),
            "checkUpdates": self.cfg.check_updates,
            "logLevel": self.cfg.log_level.code(),
            "logTiming": self.cfg.log_timing,
            "lang": self.cfg.lang.code(),
            "i18n": docgrove::i18n::table(self.cfg.lang),
        });
        let html = SETTINGS_HTML.replacen("/*__INIT__*/null", &script_json(&init), 1);

        let result: Result<SettingsWindow> = (|| {
            let window = popup_window_builder()
                .with_title(docgrove::i18n::tr(self.cfg.lang, "s.title"))
                .with_inner_size(LogicalSize::new(560.0, 620.0))
                .with_min_inner_size(LogicalSize::new(520.0, 460.0))
                .with_resizable(true)
                .build(target)?;
            let webview = WebViewBuilder::new()
                .with_html(&html)
                .with_navigation_handler(intercept(self.proxy.clone(), UserEvent::SettingsNav))
                .build(&window)?;
            Ok(SettingsWindow { window, webview })
        })();

        match result {
            Ok(s) => {
                let size = s.window.inner_size();
                self.settings = Some(s);
                log_debug!(
                    "Settings window opened ({}x{} physical px)",
                    size.width,
                    size.height
                );
            }
            Err(e) => log_error!("Failed to open settings window: {e:#}"),
        }
    }

    fn eval_settings(&self, script: &str) {
        if let Some(s) = &self.settings
            && let Err(e) = s.webview.evaluate_script(script)
        {
            log_error!("Settings page IPC failed: {e}");
        }
    }

    /// 处理设置页面的导航请求：app://pick-root / app://cancel / app://save?...
    fn on_settings_nav(&mut self, url: &str) {
        let action = url::Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_string))
            .unwrap_or_default();
        match action.as_str() {
            "pick-log" => {
                let picked = rfd::FileDialog::new()
                    .set_directory(&self.cfg.log_dir)
                    .pick_folder();
                if let Some(p) = picked {
                    let js = format!(
                        "onLogDirPicked({})",
                        serde_json::to_string(&p.to_string_lossy()).unwrap_or_default()
                    );
                    self.eval_settings(&js);
                }
            }
            "pick-root" => {
                // 「添加目录」触发系统选择器；index 随回调返回，页面会把选中的路径追加到列表
                let index: usize = url::Url::parse(url)
                    .ok()
                    .and_then(|u| {
                        u.query_pairs()
                            .find(|(k, _)| k == "index")
                            .and_then(|(_, v)| v.parse().ok())
                    })
                    .unwrap_or(0);
                let start = self
                    .cfg
                    .roots
                    .last()
                    .map(|r| r.path.clone())
                    .or_else(dirs::home_dir)
                    .unwrap_or_default();
                let picked = rfd::FileDialog::new().set_directory(&start).pick_folder();
                if let Some(p) = picked {
                    let js = format!(
                        "onRootPicked({index}, {})",
                        serde_json::to_string(&p.to_string_lossy()).unwrap_or_default()
                    );
                    self.eval_settings(&js);
                }
            }
            "cancel" => self.settings = None,
            "save" => self.request_save_settings(url),
            other => log_warn!("Unknown settings action: {other}"),
        }
    }

    /// 日志目录没有写入权限：弹窗提示，并让用户选择一个可写目录（选中后填入设置表单）
    fn pick_writable_log_dir(&self, bad: &std::path::Path) {
        let lang = self.cfg.lang;
        let shown = bad.to_string_lossy().into_owned();
        rfd::MessageDialog::new()
            .set_title(APP_TITLE)
            .set_description(docgrove::i18n::trf(
                lang,
                "dlg.logDirNotWritable",
                &[shown.as_str()],
            ))
            .set_level(rfd::MessageLevel::Warning)
            .show();
        let start = bad
            .ancestors()
            .find(|p| p.is_dir())
            .map(std::path::Path::to_path_buf)
            .or_else(dirs::home_dir)
            .unwrap_or_default();
        if let Some(p) = rfd::FileDialog::new().set_directory(&start).pick_folder() {
            let js = format!(
                "onLogDirPicked({})",
                serde_json::to_string(&p.to_string_lossy()).unwrap_or_default()
            );
            self.eval_settings(&js);
        }
    }

    /// 保存设置请求：先询问主窗口是否有未保存的编辑（BHV-settings-save-006），结果回到事件循环后再保存
    fn request_save_settings(&mut self, url: &str) {
        self.pending_settings = Some(url.to_string());
        let proxy = self.proxy.clone();
        let check = self.webview.evaluate_script_with_callback(
            "window.__docDeskIsDirty ? window.__docDeskIsDirty() : false",
            move |value| {
                let _ = proxy.send_event(UserEvent::SettingsDirtyChecked(value.trim() == "true"));
            },
        );
        if let Err(e) = check {
            // 无法确认是否有未保存的编辑时不保存，避免静默丢失编辑内容
            self.pending_settings = None;
            log_error!("Failed to check unsaved edits before saving settings: {e}");
            let text = docgrove::i18n::ui_error_text(self.cfg.lang, &anyhow::Error::from(e));
            let js = format!(
                "onSaveResult(false, {})",
                serde_json::to_string(&text).unwrap_or_default()
            );
            self.eval_settings(&js);
        }
    }

    /// 继续保存等待中的设置（无未保存编辑，或用户在提示中选择了保存/放弃）
    fn continue_pending_settings(&mut self) {
        if let Some(url) = self.pending_settings.take() {
            self.save_settings(&url);
        }
    }

    fn save_settings(&mut self, url: &str) {
        let result: Result<Config> = (|| {
            let input = settings_from_url(url)?;
            let new_cfg = self.cfg.with_settings(&input)?;
            new_cfg.save()?;
            Ok(new_cfg)
        })();

        match result {
            Ok(new_cfg) => {
                let language_changed = new_cfg.lang != self.cfg.lang;
                let recent_max_changed = new_cfg.recent_max != self.cfg.recent_max;
                apply_logging(&new_cfg);
                if new_cfg.log_dir != self.cfg.log_dir {
                    // 日志目录变化：切换到新目录（init_log 会在新位置继续写日志）
                    if let Err(e) = docgrove::init_log(&new_cfg.log_dir) {
                        log_error!("Failed to switch log directory: {e:#}");
                    }
                }
                log_info!(
                    "Settings saved to {}: {} roots, interval {} min, language {}, log dir {}, check updates {}",
                    new_cfg.config_path.display(),
                    new_cfg.roots.len(),
                    new_cfg.interval.as_secs() / 60,
                    new_cfg.lang.code(),
                    new_cfg.log_dir.display(),
                    new_cfg.check_updates
                );
                self.cfg = new_cfg.clone();
                if let Ok(mut g) = self.shared_cfg.lock() {
                    *g = new_cfg.clone();
                }
                if language_changed && self.tray.is_some() {
                    self.tray = None;
                    self.update_menu_item = None;
                    if let Err(e) = self.ensure_tray() {
                        log_error!("Failed to update system tray: {e:#}");
                    }
                }
                if recent_max_changed {
                    // 最近文件数量只影响页面内的列表：页面内更新，不重载（ADR-shared-00003）
                    let _ = self.webview.evaluate_script(&format!(
                        "window.__docDeskSetRecentMax && window.__docDeskSetRecentMax({})",
                        self.cfg.recent_max
                    ));
                }
                let _ = self.tx.send(WatcherCommand::Config(Box::new(new_cfg)));
                let _ = self.update_tx.send(self.cfg.clone());
                // 保存成功后关闭设置窗口，索引完成后主窗口会自动刷新
                self.settings = None;
            }
            Err(e) => {
                if let Some(bad) = e.downcast_ref::<docgrove::config::LogDirNotWritable>() {
                    let bad_path = bad.path.clone();
                    self.pick_writable_log_dir(&bad_path);
                }
                let text = docgrove::i18n::ui_error_text(self.cfg.lang, &e);
                let js = format!(
                    "onSaveResult(false, {})",
                    serde_json::to_string(&text).unwrap_or_default()
                );
                self.eval_settings(&js);
            }
        }
    }

    /// 打开内容区全屏窗口：整个屏幕全屏，页面地址带 ?view=<路径>，只显示该文档
    fn open_fullview(&mut self, target: &EventLoopWindowTarget<UserEvent>, path: &str) {
        if let Some(f) = &self.fullview {
            f.window.set_focus();
            return;
        }
        let result: Result<FullviewWindow> = (|| {
            let mut url = url::Url::parse(APP_PAGE_URL)?;
            url.query_pairs_mut().append_pair("view", path);
            let window = WindowBuilder::new()
                .with_title(APP_TITLE)
                .with_fullscreen(Some(Fullscreen::Borderless(None)))
                .build(target)?;
            let webview = WebViewBuilder::new()
                .with_url(url.as_str())
                .with_initialization_script(inject_js(self.cfg.lang))
                .with_navigation_handler(intercept(self.proxy.clone(), UserEvent::FullviewNav))
                .with_custom_protocol(
                    "doc-reader".into(),
                    save_protocol(
                        self.shared_cfg.clone(),
                        self.store.clone(),
                        self.active_reads.clone(),
                        self.scan_status.clone(),
                        self.self_changes.clone(),
                        Instant::now(),
                    ),
                )
                .build(&window)?;
            Ok(FullviewWindow {
                window,
                webview,
                path: path.to_string(),
                lang_code: self.cfg.lang.code().to_string(),
                theme_name: self.cfg.theme.as_str().to_string(),
            })
        })();
        match result {
            Ok(f) => {
                self.fullview = Some(f);
                self.sync_tray_visibility();
                log_debug!("Opened content fullscreen window: {path}");
            }
            Err(e) => log_error!("Failed to open content fullscreen window: {e:#}"),
        }
    }

    /// 关闭内容区全屏窗口（主窗口不受影响）
    fn close_fullview(&mut self) {
        if self.fullview.take().is_some() {
            self.sync_tray_visibility();
            log_debug!("Closed content fullscreen window");
        }
    }

    /// 语言或主题改变后，重新打开已打开的全文视图，使其与主窗口一致（BHV-settings-save-007）
    fn sync_fullview_settings(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        let Some(f) = &self.fullview else { return };
        if settings_save::fullview_needs_reopen(
            &f.lang_code,
            &f.theme_name,
            self.cfg.lang.code(),
            self.cfg.theme.as_str(),
        ) {
            let path = f.path.clone();
            self.close_fullview();
            self.open_fullview(target, &path);
        }
    }

    /// 托盘图标的可见性（BHV-settings-save-008）
    fn sync_tray_visibility(&self) {
        if let Some(tray) = &self.tray {
            let visible =
                settings_save::tray_visible(self.fullview.is_some(), self.window.is_visible());
            if let Err(e) = tray.set_visible(visible) {
                log_error!("Failed to update system tray visibility: {e}");
            }
        }
    }

    fn ensure_tray(&mut self) -> Result<()> {
        if self.tray.is_some() {
            return Ok(());
        }
        let lang = self.cfg.lang;
        let menu = Menu::new();
        let open = tray_menu_item(
            "docdesk.open",
            docgrove::i18n::tr(lang, "tray.open"),
            true,
            TRAY_ICON_OPEN,
        )?;
        let settings = tray_menu_item(
            "docdesk.settings",
            docgrove::i18n::tr(lang, "tray.settings"),
            true,
            TRAY_ICON_SETTINGS,
        )?;
        let about = tray_menu_item(
            "docdesk.about",
            docgrove::i18n::tr(lang, "tray.about"),
            true,
            TRAY_ICON_ABOUT,
        )?;
        let check_updates = tray_menu_item(
            "docdesk.check-updates",
            docgrove::i18n::tr(lang, "tray.checkUpdates"),
            true,
            TRAY_ICON_CHECK_UPDATES,
        )?;
        let update_item = tray_menu_item(
            "docdesk.update",
            &self.update_menu_text(),
            self.update_notice.is_some(),
            TRAY_ICON_UPDATE,
        )?;
        let quit = tray_menu_item(
            "docdesk.quit",
            docgrove::i18n::tr(lang, "tray.quit"),
            true,
            TRAY_ICON_QUIT,
        )?;
        menu.append(&open).context("Failed to add tray menu item")?;
        menu.append(&settings)
            .context("Failed to add tray menu item")?;
        menu.append(&about)
            .context("Failed to add tray menu item")?;
        menu.append(&check_updates)
            .context("Failed to add tray menu item")?;
        menu.append(&update_item)
            .context("Failed to add tray menu item")?;
        menu.append(&quit).context("Failed to add tray menu item")?;

        let tray = TrayIconBuilder::new()
            .with_tooltip(APP_TITLE)
            .with_icon(app_tray_icon()?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(!cfg!(target_os = "linux"))
            .build()
            .context("Failed to create system tray icon")?;
        self.tray = Some(tray);
        self.sync_tray_visibility();
        self.update_menu_item = Some(update_item);
        log_info!("System tray icon created");
        Ok(())
    }

    fn update_menu_text(&self) -> String {
        match &self.update_notice {
            Some(release) => {
                docgrove::i18n::trf(self.cfg.lang, "tray.updateAvailable", &[&release.version])
            }
            None if matches!(&self.update_view, UpdateView::Current) => {
                docgrove::i18n::tr(self.cfg.lang, "tray.upToDate").into()
            }
            None if matches!(&self.update_view, UpdateView::Checking) => {
                docgrove::i18n::tr(self.cfg.lang, "tray.checking").into()
            }
            None => docgrove::i18n::tr(self.cfg.lang, "tray.updateUnknown").into(),
        }
    }

    fn update_status_text(&self) -> String {
        match &self.update_view {
            UpdateView::NotChecked => {
                docgrove::i18n::tr(self.cfg.lang, "about.update.notChecked").into()
            }
            UpdateView::Checking => {
                docgrove::i18n::tr(self.cfg.lang, "about.update.checking").into()
            }
            UpdateView::Current => docgrove::i18n::tr(self.cfg.lang, "about.update.current").into(),
            UpdateView::Available(version) => {
                docgrove::i18n::trf(self.cfg.lang, "about.update.available", &[version])
            }
            UpdateView::Failed => docgrove::i18n::tr(self.cfg.lang, "about.update.failed").into(),
        }
    }

    fn set_update_view(&mut self, view: UpdateView) {
        self.update_view = view;
        if let Some(item) = &self.update_menu_item {
            item.set_text(self.update_menu_text());
            item.set_enabled(self.update_notice.is_some());
        }
        self.refresh_about_update_status();
    }

    fn refresh_about_update_status(&self) {
        if let Some(about) = &self.about {
            let text =
                serde_json::to_string(&self.update_status_text()).unwrap_or_else(|_| "\"\"".into());
            if let Err(error) = about._webview.evaluate_script(&format!(
                "document.getElementById('update-status').textContent = {text};"
            )) {
                log_warn!("Failed to update about page status: {error}");
            }
        }
    }

    fn start_manual_update_check(&mut self) {
        self.set_update_view(UpdateView::Checking);
        send_update_check(
            self.proxy.clone(),
            self.update_cache_path.clone(),
            true,
            true,
        );
    }

    fn refresh_indexed_data(&mut self) {
        const SCRIPT: &str =
            "window.__docDeskRefreshIndexedData && window.__docDeskRefreshIndexedData()";
        if let Err(error) = self.webview.evaluate_script(SCRIPT) {
            log_warn!("Failed to notify main page to refresh index: {error}");
        }
        if let Some(fullview) = &self.fullview
            && let Err(error) = fullview.webview.evaluate_script(SCRIPT)
        {
            log_warn!("Failed to notify fullscreen page to refresh index: {error}");
        }
    }

    fn open_update_release(&self) {
        if let Some(release) = &self.update_notice {
            let url = release.url.clone();
            docgrove::trace::spawn_in_flow(move || {
                if let Err(error) = open::that(&url) {
                    log_error!("Failed to open GitHub Release page: {error}");
                }
            });
        }
    }

    fn handle_update_result(
        &mut self,
        manual: bool,
        result: std::result::Result<CheckOutcome, String>,
    ) {
        match result {
            Ok(CheckOutcome::Available(release)) => {
                let version = release.version.clone();
                self.update_notice = Some(release);
                self.set_update_view(UpdateView::Available(version));
            }
            Ok(CheckOutcome::UpToDate) => {
                self.update_notice = None;
                self.set_update_view(UpdateView::Current);
            }
            Err(error) => {
                log_warn!("Update check failed: {error:#}");
                self.set_update_view(if manual {
                    UpdateView::Failed
                } else {
                    UpdateView::NotChecked
                });
            }
        }
    }

    #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
    fn hide_to_tray(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        #[cfg(target_os = "macos")]
        target.set_dock_visibility(false);
        self.window.set_visible(false);
        if let Some(settings) = &self.settings {
            settings.window.set_visible(false);
        }
        if let Some(fullview) = &self.fullview {
            fullview.window.set_visible(false);
        }
        if let Some(about) = &self.about {
            about.window.set_visible(false);
        }
        self.sync_tray_visibility();
        log_info!("Main window hidden to system tray");
    }

    #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
    fn show_main(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        #[cfg(target_os = "macos")]
        target.set_dock_visibility(true);
        self.window.set_visible(true);
        self.window.set_focus();
        self.sync_tray_visibility();
        log_info!("Main window restored from system tray");
    }

    #[cfg(target_os = "linux")]
    fn handle_tray_icon(
        &mut self,
        event: TrayIconEvent,
        target: &EventLoopWindowTarget<UserEvent>,
    ) {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            self.show_main(target);
        }
    }

    fn open_about(&mut self, target: &EventLoopWindowTarget<UserEvent>) {
        if let Some(about) = &self.about {
            about.window.set_visible(true);
            about.window.set_focus();
            return;
        }
        let lang = self.cfg.lang;
        let update_status = self.update_status_text();
        let result: Result<AboutWindow> = (|| {
            let window = popup_window_builder()
                .with_title(docgrove::i18n::tr(lang, "about.title"))
                .with_inner_size(LogicalSize::new(420.0, 220.0))
                .with_resizable(false)
                .build(target)?;
            let webview = WebViewBuilder::new()
                .with_html(about_html(lang, &update_status))
                .build(&window)?;
            Ok(AboutWindow {
                window,
                _webview: webview,
            })
        })();
        match result {
            Ok(about) => self.about = Some(about),
            Err(e) => log_error!("Failed to open about window: {e:#}"),
        }
    }

    fn handle(
        &mut self,
        event: UserEvent,
        target: &EventLoopWindowTarget<UserEvent>,
        control_flow: &mut ControlFlow,
    ) {
        match event {
            #[cfg(target_os = "linux")]
            UserEvent::TrayIcon(event) => self.handle_tray_icon(event, target),
            UserEvent::TrayMenu(event) => match event.id().as_ref() {
                "docdesk.open" => self.show_main(target),
                "docdesk.settings" => {
                    self.show_main(target);
                    self.open_settings(target);
                }
                "docdesk.about" => self.open_about(target),
                "docdesk.check-updates" => self.start_manual_update_check(),
                "docdesk.update" => self.open_update_release(),
                "docdesk.quit" => *control_flow = ControlFlow::Exit,
                _ => {}
            },
            UserEvent::UpdateCheckStarted => self.set_update_view(UpdateView::Checking),
            UserEvent::UpdateCheckCompleted { manual, result } => {
                self.handle_update_result(manual, result)
            }
            UserEvent::IndexChanged => self.refresh_indexed_data(),
            UserEvent::Reload(url) => {
                // 先向页面读取浏览状态，结果回到事件循环后再整页重载（BHV-settings-save-002）
                let proxy = self.proxy.clone();
                let read = self.webview.evaluate_script_with_callback(
                    "window.__docDeskBrowseState ? window.__docDeskBrowseState() : null",
                    move |json| {
                        let _ = proxy.send_event(UserEvent::ReloadWithState(json));
                    },
                );
                if let Err(e) = read {
                    // 读取失败时仍重载，但没有可恢复的状态
                    log_error!("Failed to read browsing state before reload: {e}");
                    if let Err(e) = self.webview.load_url(&url) {
                        log_error!("Failed to reload page: {e}");
                    }
                }
            }
            UserEvent::ReloadWithState(json) => {
                let state = settings_save::parse_browse_state(&json);
                match settings_save::reload_url(APP_PAGE_URL, state.as_ref()) {
                    Ok(url) => {
                        if let Err(e) = self.webview.load_url(&url) {
                            log_error!("Failed to reload page: {e}");
                        }
                    }
                    Err(e) => log_error!("Failed to build reload address: {e:#}"),
                }
                // 语言或主题可能已改变：已打开的全文视图需要以新设置重新打开（BHV-settings-save-007）
                self.sync_fullview_settings(target);
            }
            UserEvent::SettingsDirtyChecked(dirty) => {
                if dirty {
                    // 提示框在主窗口里：先把主窗口拉到前面，否则会被设置窗口挡住
                    if self.window.is_visible() {
                        self.window.set_focus();
                    } else {
                        self.show_main(target);
                    }
                    // 与切换文件相同的「另存 / 放弃 / 取消」提示；确认后页面导航到 app://settings-continue
                    let _ = self.webview.evaluate_script(
                        "window.__docDeskAskSettingsSave && window.__docDeskAskSettingsSave()",
                    );
                } else {
                    self.continue_pending_settings();
                }
            }
            UserEvent::MainNav(url) => {
                if url
                    .trim_start_matches(APP_SCHEME)
                    .starts_with("settings-continue")
                {
                    // 未保存编辑已保存或放弃，继续保存设置
                    self.continue_pending_settings();
                } else if url.trim_start_matches(APP_SCHEME).starts_with("settings") {
                    log_debug!("Clicked Settings, opening settings window");
                    self.open_settings(target);
                } else if url.trim_start_matches(APP_SCHEME).starts_with("fullview") {
                    if self.window.fullscreen().is_some() {
                        // 主窗口已是全屏：直接在主窗口内切换为内容区模式，避免再开一个全屏窗口（macOS 会表现为两个窗口）
                        let _ = self
                            .webview
                            .evaluate_script("window.__contentFs && window.__contentFs(true)");
                    } else {
                        let path = query_value(&url, "path").unwrap_or_default();
                        self.open_fullview(target, &path);
                    }
                } else {
                    log_warn!("Unknown main window action: {url}");
                }
            }
            UserEvent::SettingsNav(url) => self.on_settings_nav(&url),
            UserEvent::FullviewNav(url) => {
                if url
                    .trim_start_matches(APP_SCHEME)
                    .starts_with("fullview-close")
                {
                    self.close_fullview();
                }
            }
            UserEvent::Debug => {
                // 自测步骤：0 进入内容区全屏；1 检查全屏界面与顶部按钮；2 模拟 Esc；3 检查已退出全屏
                let step = self.dbg_step;
                self.dbg_step += 1;
                match step {
                    0 => {
                        // 先打开一篇文档，再点击内容区全屏
                        // 页面按层加载：先沿路径读取自测用到的文档所在目录，再打开
                        let _ = self.webview.evaluate_script(
                            "Promise.all([ensureNode('docs/TVO-10949/draft/HLD.md'), ensureNode('docs/tools/superpowers/superpowers-guide.md'), ensureNode('docs/Mac/INDEX.md')]).then(() => showFile(NODE_BY_PATH.get('docs/TVO-10949/draft/HLD.md')))",
                        );
                    }
                    1 => {
                        let _ = self
                            .webview
                            .evaluate_script("document.getElementById('fullscreen').click()");
                    }
                    2 => match &self.fullview {
                        Some(fv) => {
                            let js = "JSON.stringify({fs: document.body.classList.contains('fs'), view: location.search, head: document.getElementById('viewer-head').textContent})";
                            let _ = fv.webview.evaluate_script_with_callback(js, |r| {
                                log_debug!("[debug] fullscreen window: {r}");
                            });
                        }
                        None => log_debug!("[debug] fullscreen window not open"),
                    },
                    3 => {
                        if let Some(fv) = &self.fullview {
                            let _ = fv.webview.evaluate_script("document.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape'}))");
                        }
                    }
                    6 => {
                        // 打开含 Mermaid 流程图的文档
                        let _ = self.webview.evaluate_script(
                            "showFile(NODE_BY_PATH.get('docs/TVO-10949/draft/HLD.md'))",
                        );
                    }
                    8 => {
                        // 逐个解析 HLD.md 里的 Mermaid 代码块，记录每个的错误信息（结果存到 window.__mm）
                        let js = "(async () => { const src = DATA.files['docs/TVO-10949/draft/HLD.md'] || ''; const blocks = [...src.matchAll(/^```mermaid\\s*\\n([\\s\\S]*?)\\n```/gm)].map((m) => m[1]); const out = []; for (let i = 0; i < blocks.length; i++) { try { await mermaid.parse(blocks[i]); } catch (e) { out.push({i: i, err: String(e && (e.message || e.str || e)).slice(0, 300), head: blocks[i].split('\\n').slice(0, 2).join(' | ')}); } } window.__mm = JSON.stringify({blocks: blocks.length, errors: out}); })()";
                        let _ = self.webview.evaluate_script(js);
                    }
                    9 => {
                        let js = "window.__mm || 'not ready'";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] Mermaid parse: {r}");
                        });
                    }
                    7 => {
                        let js = "JSON.stringify({svg: document.querySelectorAll('#rendered svg').length, errorSvg: [...document.querySelectorAll('#rendered svg')].filter((s) => s.textContent.includes('Syntax error')).length, mermaidLoaded: typeof mermaid !== 'undefined'})";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] Mermaid render: {r}");
                        });
                    }
                    5 => {
                        // 最近浏览 / 收藏：打开文档 → 收藏 → 切换标签 → 检查结果，最后清理测试数据
                        let js = "(() => { const f = NODE_BY_PATH.get('docs/tools/superpowers/superpowers-guide.md'); showFile(f); const recentAfterOpen = recent.length; const title = recent[0] && recent[0].title; toggleFav(f); const favCount = favs.length; const btn = $('fav').textContent; document.querySelector('#tabs .tab[data-tab=recent]').click(); const rows = document.querySelectorAll('#doclist tbody tr').length; const tab = state.tab; document.querySelector('#tabs .tab[data-tab=fav]').click(); const favRows = document.querySelectorAll('#doclist tbody tr').length; toggleFav(f); const emptyAfterDel = document.getElementById('doclist').textContent.includes('暂无收藏'); toggleFav(f); const rowsAfterAdd = document.querySelectorAll('#doclist tbody tr').length; const addedShown = document.getElementById('doclist').textContent.includes(f.name || '') && !document.getElementById('doclist').textContent.includes('暂无收藏'); toggleFav(f); recent = recent.filter((r) => r.path !== f.path); saveLists(); if (LAZY) post({ op: 'drop', path: f.path }); document.querySelector('#tabs .tab[data-tab=dir]').click(); return JSON.stringify({recentAfterOpen, title, favCount, btn, recentRows: rows, tab, favRows, emptyAfterDel, rowsAfterAdd, addedShown}); })()";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] recent/favorites: {r}");
                        });
                    }
                    4 => {
                        // 模拟拖动分隔条：按下 → 向下移动到距顶部 300px → 松开
                        let js = "(() => { const list = document.getElementById('filelist'); const sp = document.getElementById('splitter'); const top = document.getElementById('right').getBoundingClientRect().top; const before = list.offsetHeight; sp.dispatchEvent(new MouseEvent('mousedown', {bubbles: true, clientY: top + before})); document.dispatchEvent(new MouseEvent('mousemove', {clientY: top + 300})); document.dispatchEvent(new MouseEvent('mouseup', {})); const sb = document.getElementById('sidebar'); const grip = document.getElementById('sidebar-grip'); const gr = grip.getBoundingClientRect(); const sbStart = sb.getBoundingClientRect().left; grip.dispatchEvent(new MouseEvent('mousedown', {bubbles: true, clientX: gr.left + 3})); document.dispatchEvent(new MouseEvent('mousemove', {clientX: 5000})); document.dispatchEvent(new MouseEvent('mouseup', {})); const wideVar = document.documentElement.style.getPropertyValue('--side-w'); grip.dispatchEvent(new MouseEvent('mousedown', {bubbles: true, clientX: gr.left + 3})); document.dispatchEvent(new MouseEvent('mousemove', {clientX: sbStart + 50})); document.dispatchEvent(new MouseEvent('mouseup', {})); const narrowVar = document.documentElement.style.getPropertyValue('--side-w'); return JSON.stringify({before: before, after: list.offsetHeight, sidebarWideDrag: wideVar, sidebarNarrowDrag: narrowVar, half: Math.floor(window.innerWidth / 2)}); })()";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] splitter drag: {r}");
                        });
                    }
                    10 => {
                        // 内容区最大化：点击工具栏「最大化」
                        let _ = self
                            .webview
                            .evaluate_script("document.getElementById('max').click()");
                    }
                    11 => {
                        let js = "JSON.stringify({max: document.body.classList.contains('max'), sidebarHidden: getComputedStyle(document.getElementById('sidebar')).display === 'none', headerHidden: getComputedStyle(document.querySelector('header')).display === 'none', viewerShown: getComputedStyle(document.getElementById('viewer')).display !== 'none', btn: document.getElementById('max').textContent})";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] content maximize: {r}");
                        });
                    }
                    12 => {
                        // 再点一次还原
                        let _ = self
                            .webview
                            .evaluate_script("document.getElementById('max').click()");
                    }
                    13 => {
                        // 文件列表：图标模式 / 列表模式 / 隐藏与显示
                        let js = "(() => { document.getElementById('view-icon').click(); const cards = document.querySelectorAll('#filelist .card').length; const iconOn = document.getElementById('view-icon').classList.contains('on'); document.getElementById('view-list').click(); const rows = document.querySelectorAll('#filelist tbody tr').length; document.getElementById('list-toggle').click(); const hiddenDisp = getComputedStyle(document.getElementById('filelist')).display; const hiddenLabel = document.getElementById('list-toggle').textContent; document.getElementById('list-toggle').click(); const shownDisp = getComputedStyle(document.getElementById('filelist')).display; return JSON.stringify({cards, iconOn, rows, hiddenDisp, hiddenLabel, shownDisp}); })()";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] file list: {r}");
                        });
                    }
                    14 => {
                        // 保存协议：不存在的文件与越界路径都应被拒绝（返回 ok:false），验证页面能经自定义协议与 Rust 通信
                        let js = "window.__saveTest = 'pending'; Promise.all([fetch('doc-reader://localhost/save', {method: 'POST', headers: {'Content-Type': 'text/plain'}, body: JSON.stringify({path: 'docs/no-such-file.md', content: 'x'})}).then(r => r.text()), fetch('doc-reader://localhost/save', {method: 'POST', headers: {'Content-Type': 'text/plain'}, body: JSON.stringify({path: 'docs/../Cargo.toml', content: 'x'})}).then(r => r.text())]).then(v => { window.__saveTest = JSON.stringify(v); }).catch(e => { window.__saveTest = 'ERR ' + e; });";
                        let _ = self.webview.evaluate_script(js);
                    }
                    15 => {
                        let _ = self.webview.evaluate_script_with_callback(
                            "String(window.__saveTest)",
                            |r| {
                                log_debug!("[debug] save protocol: {r}");
                            },
                        );
                    }
                    16 => {
                        // 编辑流程：修改后切换文档弹出确认框；「放弃修改」后继续切换（测试不写入文件）
                        let js = "(() => { showFile(NODE_BY_PATH.get('docs/TVO-10949/draft/HLD.md')); state.mode = 'source'; renderViewer(); const ta = document.getElementById('editor'); const hidden0 = document.getElementById('save-btn').classList.contains('hidden'); ta.value = ta.value + ' '; ta.dispatchEvent(new Event('input')); const shown = !document.getElementById('save-btn').classList.contains('hidden'); const before = state.file; showFile(NODE_BY_PATH.get('docs/Mac/INDEX.md')); const dialog = !!document.getElementById('save-ask'); const blocked = state.file === before; document.querySelectorAll('#save-ask button')[1].click(); const discarded = state.file && state.file.path === 'docs/Mac/INDEX.md'; ta && (ta.value = ta.value); return JSON.stringify({editor: !!ta, hidden0, shown, dialog, blocked, discarded, dialogGone: !document.getElementById('save-ask')}); })()";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] edit flow: {r}");
                        });
                    }
                    17 => {
                        // 放弃修改后切回源码：应显示原文，而不是被放弃的草稿（测试后不写入文件）
                        let js = "(() => { const path = 'docs/TVO-10949/draft/HLD.md'; showFile(NODE_BY_PATH.get(path)); state.mode = 'source'; renderViewer(); const ta = document.getElementById('editor'); ta.value = ta.value + ' DRAFT'; ta.dispatchEvent(new Event('input')); document.getElementById('mode-render').click(); document.querySelectorAll('#save-ask button')[1].click(); document.getElementById('mode-source').click(); const back = document.getElementById('editor'); const restored = back && back.value === DATA.files[path]; return JSON.stringify({restored, mode: state.mode}); })()";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] discard and switch: {r}");
                        });
                    }
                    18 => {
                        // 文件管理协议：在 docs 下建临时目录，依次新建 / 非法扩展名 / 重命名 / 移动 / 删除，最后全部清理
                        let js = "(async () => { const post = (b) => fetch('doc-reader://localhost/op', {method: 'POST', headers: {'Content-Type': 'text/plain'}, body: JSON.stringify(b)}).then(r => r.json()); const out = []; out.push(await post({op: 'mkdir', path: 'docs', name: '.dr-selftest'})); out.push(await post({op: 'mkfile', path: 'docs/.dr-selftest', name: 't.md'})); out.push(await post({op: 'mkfile', path: 'docs/.dr-selftest', name: 't.txt'})); out.push(await post({op: 'rename', path: 'docs/.dr-selftest/t.md', name: 'u.md'})); out.push(await post({op: 'move', path: 'docs/.dr-selftest/u.md', dest: 'docs'})); out.push(await post({op: 'delete', path: 'docs/.dr-selftest'})); out.push(await post({op: 'delete', path: 'docs/u.md'})); window.__opTest = JSON.stringify(out.map((o) => o.ok)); })()";
                        let _ = self.webview.evaluate_script(js);
                    }
                    19 => {
                        let _ = self.webview.evaluate_script_with_callback(
                            "String(window.__opTest)",
                            |r| {
                                log_debug!("[debug] file management: {r}");
                            },
                        );
                    }
                    20 => {
                        // 最近浏览 / 收藏随文件操作同步：改名（目录移动）、删除、清理已不存在的根目录记录；测试后还原
                        let js = "(() => { const sr = recent, sf = favs; recent = [{path:'docs/A/x.md',title:'x',t:1},{path:'docs/B/y.md',title:'y',t:2}]; favs = [{path:'docs/A/x.md',title:'x'},{path:'docs/A/sub/z.md',title:'z'}]; remapListPaths('docs/A','docs/C'); const remapped = [recent.map((r) => r.path), favs.map((r) => r.path)]; dropListPaths('docs/C/sub'); const dropped = favs.map((r) => r.path); recent = [{path:'nope/w.md',title:'w',t:3}]; favs = [{path:'nope/w.md',title:'w'}]; pruneListsToRoots(); const pruned = [recent.length, favs.length]; recent = sr; favs = sf; saveLists(); window.__listSync = JSON.stringify({remapped, dropped, pruned}); })()";
                        let _ = self.webview.evaluate_script(js);
                    }
                    21 => {
                        let _ = self.webview.evaluate_script_with_callback(
                            "String(window.__listSync)",
                            |r| {
                                log_debug!("[debug] favorites/recent sync: {r}");
                            },
                        );
                    }
                    22 => {
                        // 图标视图 + 列表高度压到很小
                        let _ = self.webview.evaluate_script("(() => { $('view-icon').click(); $('filelist').style.height = '90px'; })()");
                    }
                    23 => {
                        let js = "JSON.stringify((() => { const f = $('filelist'); return { sh: f.scrollHeight, ch: f.clientHeight, ov: getComputedStyle(f).overflowY, cards: f.querySelectorAll('.card').length, h: Math.round(f.getBoundingClientRect().height) }; })())";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] icon view height: {r}");
                        });
                    }
                    24 => {
                        // 回到列表视图，名称列点击一次（从升序切换为降序）
                        let _ = self.webview.evaluate_script("(() => { $('view-list').click(); $('filelist').style.height = ''; setListSort('name'); })()");
                    }
                    25 => {
                        let js = "(() => { const r = JSON.stringify({heads: [...document.querySelectorAll('#filelist thead th')].map((t) => t.textContent), first: [...document.querySelectorAll('#filelist tbody tr td:first-child')].slice(0, 4).map((t) => t.textContent)}); localStorage.setItem('doc-reader-list-sort', JSON.stringify({key: 'name', dir: 1})); return r; })()";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] list sort: {r}");
                        });
                    }
                    26 => {
                        // 完整路径（复制按钮所用）与复制按钮是否存在
                        let js = "JSON.stringify({abs: absPath('docs/TVO-10949/draft/HLD.md'), copyBtn: !!document.querySelector('#viewer-head .copy-path'), crumbCopy: !!document.querySelector('#crumb .copy-path, #crumb .copy-btn'), toggle: document.getElementById('toggle').textContent, modes: [document.getElementById('mode-render').textContent, document.getElementById('mode-source').textContent], max: document.getElementById('max').textContent, fav: document.getElementById('fav').textContent})";
                        let _ = self.webview.evaluate_script_with_callback(js, |r| {
                            log_debug!("[debug] copy path: {r}");
                        });
                    }
                    _ => {}
                }
                let js = "JSON.stringify({fs: document.body.classList.contains('fs'), exitBtnShown: document.getElementById('fs-exit').classList.contains('show'), toolbarHidden: getComputedStyle(document.getElementById('viewer-bar')).display === 'none'})";
                let _ = self.webview.evaluate_script_with_callback(js, move |r| {
                    log_debug!("[debug step {step}] page state: {r}");
                });
            }
        }
    }
}

/// macOS 上 WKWebView 不会自己处理 Cmd+C/V/A 等编辑快捷键，需要应用菜单提供对应的 accelerator。
/// 这里注册原生的「复制」和「粘贴」：复制让预览区/iframe 中的选中文本触发 `copy` 事件，
/// 粘贴让 Cmd+V 通过 `paste:` 触发页面 `paste` 事件。全选仍由页面 keydown 处理，避免菜单
/// 抢占页面自定义的渲染区全选行为。
#[cfg(target_os = "macos")]
fn install_macos_edit_menu() {
    let app_menu = Submenu::new("DocGrove", true);
    let _ = app_menu.append_items(&[
        &PredefinedMenuItem::about(None, None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::hide(None),
        &PredefinedMenuItem::hide_others(None),
        &PredefinedMenuItem::separator(),
        &PredefinedMenuItem::quit(None),
    ]);

    let edit_menu = Submenu::new("Edit", true);
    let _ = edit_menu.append_items(&[
        &PredefinedMenuItem::copy(None),
        &PredefinedMenuItem::paste(None),
    ]);

    let menu = Menu::new();
    let _ = menu.append_items(&[&app_menu, &edit_menu]);
    menu.init_for_nsapp();
    // 释放 Menu 会把 NSApp.mainMenu 清空，需要让菜单在应用运行期间一直存活。
    std::mem::forget(menu);
}

fn main() {
    docgrove::trace::init_tracing();
    docgrove::install_panic_log();
    // GUI 程序没有终端可以显示错误，启动失败时用原生弹窗提示
    if let Err(e) = run() {
        log_error!("Startup failed: {e:#}");
        rfd::MessageDialog::new()
            .set_title(APP_TITLE)
            .set_description(docgrove::i18n::trf(
                docgrove::i18n::system_lang(),
                "dlg.startFail",
                &[&docgrove::i18n::ui_error_text(
                    docgrove::i18n::system_lang(),
                    &e,
                )],
            ))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}

fn run() -> Result<()> {
    // 启动流程：配置、窗口与 WebView 的创建；进入事件循环前结束（见下方 drop）
    let startup = docgrove::trace::flow("startup");
    let startup_started = Instant::now();
    let cli = Cli::parse();
    // 更名前的数据（Doc Reader 目录）：首次启动新版本时复制到新的数据目录
    match config::migrate_legacy_data() {
        Ok(true) => log_info!("Copied settings and favorites from legacy data directory"),
        Ok(false) => {}
        Err(e) => log_warn!("Warning: failed to migrate legacy data directory: {e:#}"),
    }
    // 设置文件默认位于用户数据目录（不随应用包变化）；--config 仍然优先
    let default_config = config::app_data_dir()?.join(config::CONFIG_FILE_NAME);
    let mut cfg = config::resolve_with(cli, Some(default_config))?;
    apply_logging(&cfg);
    log_startup_profile(startup_started, "config loaded");
    // 语言未设置：只在第一次启动时侦测系统语言并写入配置文件，之后直接使用保存的语言
    if cfg.lang_setting.is_none() {
        match config::persist_language(&cfg.config_path, cfg.lang) {
            Ok(()) => {
                cfg.lang_setting = Some(cfg.lang);
                log_info!(
                    "First launch, set UI language from system locale: {}",
                    cfg.lang.code()
                );
            }
            Err(e) => log_warn!("Warning: failed to save language setting: {e:#}"),
        }
    }
    if let Err(e) = docgrove::init_log(&cfg.log_dir) {
        log_warn!("Warning: {e:#} (logging to terminal only)");
    }
    docgrove::log_environment(&cfg);
    for r in &cfg.roots {
        log_info!("Root [{}]: {}", r.label, r.path.display());
    }

    // 已设置根目录：页面由协议按需生成，初始指纹在后台计算；
    // 未设置：主窗口显示占位页，并自动弹出设置窗口
    let root_set = cfg.root_is_set();
    let scan_status = Arc::new(Mutex::new(scan::FingerprintBaseline {
        scanning: root_set,
        ..scan::FingerprintBaseline::default()
    }));
    let start_url = APP_PAGE_URL.to_string();

    let event_loop = EventLoopBuilder::<UserEvent>::with_user_event().build();
    log_startup_profile(startup_started, "event loop created");
    #[cfg(target_os = "macos")]
    install_macos_edit_menu();
    let proxy = event_loop.create_proxy();
    let menu_proxy = proxy.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event| {
        let _ = menu_proxy.send_event(UserEvent::TrayMenu(event));
    })));
    #[cfg(target_os = "linux")]
    {
        let tray_proxy = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let _ = tray_proxy.send_event(UserEvent::TrayIcon(event));
        }));
    }

    let window = WindowBuilder::new()
        .with_title(APP_TITLE)
        .with_window_icon(app_window_icon())
        .with_inner_size(LogicalSize::new(1280.0, 800.0))
        .with_min_inner_size(LogicalSize::new(1000.0, 600.0))
        .build(&event_loop)?;
    log_startup_profile(startup_started, "main window created");

    let shared_cfg = Arc::new(Mutex::new(cfg.clone()));
    let active_reads = Arc::new(AtomicUsize::new(0));
    let self_changes = SelfChangeRegistry::default();
    // 收藏与最近浏览：保存在用户数据目录的 SQLite 数据库中，更新应用不会丢失
    let shared_store: SharedStore = Arc::new(Mutex::new(
        match store::default_path().and_then(|p| {
            log_info!("Database: {}", p.display());
            Store::open(&p)
        }) {
            Ok(s) => Some(s),
            Err(e) => {
                log_warn!(
                    "Warning: failed to open database, favorites and recent items will not be saved: {e:#}"
                );
                None
            }
        },
    ));
    log_startup_profile(startup_started, "favorites database opened");
    let base = WebViewBuilder::new()
        .with_initialization_script(inject_js(cfg.lang))
        .with_navigation_handler(intercept(proxy.clone(), UserEvent::MainNav))
        .with_custom_protocol(
            "doc-reader".into(),
            save_protocol(
                shared_cfg.clone(),
                shared_store.clone(),
                active_reads.clone(),
                scan_status.clone(),
                self_changes.clone(),
                startup_started,
            ),
        );
    let webview = if root_set {
        base.with_url(&start_url)
    } else {
        base.with_html(placeholder_html(cfg.lang))
    }
    .build(&window)?;
    log_startup_profile(startup_started, "WebView created");

    if !root_set {
        // 事件循环启动后立即打开设置窗口，让用户选择根目录
        let _ = proxy.send_event(UserEvent::MainNav("app://settings".into()));
    }

    // 自测钩子：DOCDESK_UI_SELFTEST=1 时，启动后自动查询页面状态并触发一次「设置」导航
    if std::env::var_os("DOCDESK_UI_SELFTEST").is_some() {
        let p = proxy.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_secs(3));
            for _ in 0..27 {
                let _ = p.send_event(UserEvent::Debug);
                thread::sleep(Duration::from_secs(2));
            }
        });
    }

    let (tx, rx) = mpsc::channel::<WatcherCommand>();
    spawn_watcher(
        cfg.clone(),
        rx,
        tx.clone(),
        self_changes.clone(),
        proxy.clone(),
        active_reads.clone(),
        scan_status.clone(),
        startup_started,
    );
    log_startup_profile(startup_started, "initial fingerprint moved to background");

    let update_cache_path = config::app_data_dir()?.join(docgrove::update::CACHE_FILE_NAME);
    let (update_tx, update_rx) = mpsc::channel::<Config>();
    spawn_update_scheduler(
        cfg.clone(),
        update_rx,
        proxy.clone(),
        update_cache_path.clone(),
    );

    let mut ui = Ui {
        cfg,
        shared_cfg,
        store: shared_store.clone(),
        active_reads,
        scan_status,
        self_changes,
        tx,
        update_tx,
        update_cache_path,
        update_view: UpdateView::NotChecked,
        update_notice: None,
        update_menu_item: None,
        proxy,
        window,
        webview,
        settings: None,
        tray: None,
        about: None,
        dbg_step: 0,
        fullview: None,
        pending_settings: None,
    };

    // 启动流程在进入事件循环前结束；之后每个事件各自开始流程
    drop(startup);
    event_loop.run(move |event, target, control_flow| {
        // 每个事件循环事件是一个执行流程（UI 请求、托盘、更新结果等）
        let _flow = docgrove::trace::flow("ui-event");
        *control_flow = ControlFlow::Wait;
        match event {
            Event::NewEvents(StartCause::Init) => {
                if let Err(error) = ui.ensure_tray() {
                    log_error!("Failed to create system tray icon at startup: {error:#}");
                }
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                window_id,
                ..
            } => {
                if window_id == ui.window.id() {
                    if ui.cfg.close_behavior == config::CloseBehavior::Exit {
                        *control_flow = ControlFlow::Exit;
                    } else {
                        match ui.ensure_tray() {
                            Ok(()) => ui.hide_to_tray(target),
                            Err(e) => log_error!("Failed to switch to background mode, keeping main window open: {e:#}"),
                        }
                    }
                } else if ui.settings.as_ref().map(|s| s.window.id()) == Some(window_id) {
                    ui.settings = None;
                } else if ui.fullview.as_ref().map(|f| f.window.id()) == Some(window_id) {
                    ui.close_fullview();
                } else if ui.about.as_ref().map(|a| a.window.id()) == Some(window_id) {
                    ui.about = None;
                }
            }
            Event::UserEvent(ev) => ui.handle(ev, target, control_flow),
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_settings_form_url_with_encoded_values() {
        // 与 settings.html 中 URLSearchParams 的编码方式一致
        let q = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("root", "/Users/a b/中文 目录")
            .append_pair("root", "/tmp/second")
            .append_pair("intervalMinutes", "30")
            .append_pair("theme", "dark")
            .append_pair("maxSizeKb", "256")
            .append_pair("recentMax", "50")
            .append_pair("extensions", "md, txt")
            .append_pair("logDir", "/tmp/logs dir")
            .finish();
        let input = settings_from_url(&format!("app://save?{q}")).unwrap();
        assert_eq!(
            input.roots,
            vec![
                "/Users/a b/中文 目录".to_string(),
                "/tmp/second".to_string()
            ]
        );
        assert_eq!(input.interval_minutes, 30);
        assert_eq!(input.theme, "dark");
        assert_eq!(input.max_size_kb, 256);
        assert_eq!(input.recent_max, 50);
        assert_eq!(input.extensions, "md, txt");
        assert_eq!(input.log_dir, "/tmp/logs dir");
    }

    #[test]
    fn rejects_non_numeric_interval() {
        let url = "app://save?root=%2Ftmp&intervalMinutes=abc&theme=auto&maxSizeKb=512&extensions=md&logDir=";
        assert!(settings_from_url(url).is_err());
    }
}

#[cfg(test)]
mod app_icon_tests {
    use super::*;

    #[test]
    fn embedded_app_icon_decodes_to_rgba() {
        let (rgba, width, height) = app_icon_rgba().expect("embedded icon must decode");
        assert_eq!((width, height), (256, 256));
        assert_eq!(rgba.len(), (width * height * 4) as usize);
        assert!(app_tray_icon().is_ok());
        assert!(app_window_icon().is_some());
    }

    #[test]
    fn embedded_tray_menu_icons_decode_to_rgba() {
        let icons = [
            ("open", TRAY_ICON_OPEN),
            ("settings", TRAY_ICON_SETTINGS),
            ("about", TRAY_ICON_ABOUT),
            ("check-updates", TRAY_ICON_CHECK_UPDATES),
            ("update", TRAY_ICON_UPDATE),
            ("quit", TRAY_ICON_QUIT),
        ];
        for (name, png) in icons {
            let (rgba, width, height) =
                decode_rgba_png(png).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((width, height), (36, 36), "{name}");
            assert_eq!(rgba.len(), (width * height * 4) as usize, "{name}");
            assert!(menu_icon(png).is_ok(), "{name}");
        }
    }
}
