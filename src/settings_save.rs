//! 保存设置后的刷新方式（spec: settings-save，ADR-shared-00003）。
//!
//! 页面输出依赖索引目录、排除目录、扩展名、语言与主题：这些设置变化时整页重载主窗口，
//! 重载前保存、重载后恢复浏览状态（文件路径、视图模式、滚动位置）。其余设置不重载页面。

use crate::config::Config;

/// 保存设置后是否需要整页重载主窗口（BHV-settings-save-001 至 005）。
pub fn requires_page_reload(old: &Config, new: &Config) -> bool {
    old.roots != new.roots
        || old.exclude != new.exclude
        || old.extensions != new.extensions
        || old.lang != new.lang
        || old.theme != new.theme
}

/// 整页重载前保存的浏览状态（ADR-shared-00003）。只保存文件路径、视图模式与滚动位置，
/// 不保存未保存的编辑内容（保存设置前已由提示处理，BHV-settings-save-006）。
#[derive(Debug, Clone, PartialEq)]
pub struct BrowseState {
    pub path: String,
    pub mode: String,
    pub scroll: f64,
}

/// 解析页面返回的浏览状态 JSON；没有打开文档时页面返回 null，得到 None。
pub fn parse_browse_state(json: &str) -> Option<BrowseState> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let path = value.get("path")?.as_str()?.to_string();
    if path.is_empty() {
        return None;
    }
    let mode = value
        .get("mode")
        .and_then(|m| m.as_str())
        .unwrap_or("render")
        .to_string();
    let scroll = value
        .get("scroll")
        .and_then(|s| s.as_f64())
        .unwrap_or(0.0)
        .max(0.0);
    Some(BrowseState { path, mode, scroll })
}

/// 构造重载地址：有浏览状态时以 `restore` 参数（JSON）带上，页面加载后据此恢复（BHV-settings-save-002）。
pub fn reload_url(base: &str, state: Option<&BrowseState>) -> anyhow::Result<String> {
    let mut url = url::Url::parse(base)?;
    if let Some(state) = state {
        let payload = serde_json::json!({
            "path": state.path,
            "mode": state.mode,
            "scroll": state.scroll,
        })
        .to_string();
        url.query_pairs_mut().append_pair("restore", &payload);
    }
    Ok(url.to_string())
}

/// 全文视图是否需要重新打开以显示新的语言或主题（BHV-settings-save-007）。
/// 全文视图的初始化脚本在打开时固定语言，因此只能重新打开。
pub fn fullview_needs_reopen(open_lang: &str, open_theme: &str, lang: &str, theme: &str) -> bool {
    open_lang != lang || open_theme != theme
}

/// 托盘图标是否可见（BHV-settings-save-008）：全文视图打开且主窗口可见时隐藏；
/// 主窗口隐藏到托盘时必须显示，否则无法找回窗口。
pub fn tray_visible(fullview_open: bool, main_window_visible: bool) -> bool {
    !(fullview_open && main_window_visible)
}

#[cfg(test)]
mod tests;
