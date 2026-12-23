use std::fs;

use anyhow::{Context, Result};
use serde_json::json;

use crate::config::{Config, Theme};
use crate::scan::{Snapshot, ensure_output_dir};

const TEMPLATE: &str = include_str!("template.html");
const KEYBOARD_SHORTCUTS_JS: &str = include_str!("keyboard_shortcuts.js");
/// Mermaid 流程图库（MIT 许可，见 assets/mermaid.LICENSE）
const MERMAID_JS: &str = include_str!("../assets/mermaid.min.js");
const MERMAID_PLACEHOLDER: &str = "<!--__MERMAID__-->";
const DATA_PLACEHOLDER: &str = "/*__DATA__*/null";
const KEYBOARD_SHORTCUTS_PLACEHOLDER: &str = "/*__KEYBOARD_SHORTCUTS__*/";
/// Highlight.js 语法高亮（BSD-3-Clause，见 assets/highlight.LICENSE），只含支持的语言
const HIGHLIGHT_JS: &str = include_str!("../assets/highlight.bundle.min.js");
const HIGHLIGHT_PLACEHOLDER: &str = "<!--__HIGHLIGHT__-->";

fn embed_keyboard_shortcuts(html: &str) -> String {
    html.replacen(KEYBOARD_SHORTCUTS_PLACEHOLDER, KEYBOARD_SHORTCUTS_JS, 1)
}

/// 把 JSON 安全地嵌入 <script>：防止 </script>、<!-- 以及行分隔符破坏解析
fn to_script_json(value: &serde_json::Value) -> Result<String> {
    let s = serde_json::to_string(value)?;
    Ok(s.replace("</", "<\\/")
        .replace("<!--", "\\u003c!--")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

fn theme_str(theme: Theme) -> &'static str {
    theme.as_str()
}

/// 渲染并原子写入输出 HTML（先写临时文件，再 rename）
/// 组装页面数据（嵌入 <script> 的 DATA）
#[allow(clippy::too_many_arguments)]
fn page_json(
    cfg: &Config,
    tree: &crate::scan::Node,
    files: &std::collections::BTreeMap<String, String>,
    encodings: &std::collections::BTreeMap<String, crate::scan::TextEncoding>,
    line_endings: &std::collections::BTreeMap<String, crate::scan::LineEnding>,
    stats: Option<&crate::scan::Stats>,
    generated: &str,
    lazy: bool,
) -> Result<String> {
    let mut extensions: Vec<String> = cfg.extensions.iter().cloned().collect();
    extensions.sort();
    let data = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "roots": cfg.roots.iter().map(|r| json!({"label": r.label, "path": root_for_js(&r.path)})).collect::<Vec<_>>(),
        "lang": cfg.lang.code(),
        "extensions": extensions,
        "dateLocale": cfg.lang.date_locale(),
        "i18n": crate::i18n::table(cfg.lang),
        "theme": theme_str(cfg.theme),
        "generated": generated,
        "recentMax": cfg.recent_max,
        "lazy": lazy,
        "tree": tree,
        "files": files,
        "encodings": encodings,
        "lineEndings": line_endings,
        "stats": stats,
        "startupProfile": crate::timing_log_enabled(),
    });
    to_script_json(&data)
}

/// 文档中是否有需要语法高亮的代码文件（可编辑文本中排除标记语言与纯文本）。
/// 对应 ADR-document-viewer-00003：只有这时才内嵌 Highlight.js。
pub(crate) fn needs_highlight<'a>(paths: impl IntoIterator<Item = &'a str>) -> bool {
    const NON_CODE: &[&str] = &[
        "md", "markdown", "htm", "html", "xml", "txt", "text", "log", "csv", "tsv",
    ];
    paths.into_iter().any(|p| {
        std::path::Path::new(p)
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .is_some_and(|ext| {
                crate::config::TEXT_EXTENSIONS.contains(&ext.as_str())
                    && !NON_CODE.contains(&ext.as_str())
            })
    })
}

/// 页面中的 Highlight.js 脚本标签；不需要时为空
fn highlight_tag(needed: bool) -> String {
    if needed {
        format!("<script>{HIGHLIGHT_JS}</script>")
    } else {
        String::new()
    }
}

/// 页面中的 Mermaid 脚本标签：只有文档里真的有 mermaid 代码块时才需要
fn mermaid_tag(needed: bool) -> String {
    if needed {
        format!("<script>{MERMAID_JS}</script>")
    } else {
        String::new()
    }
}

/// 渲染并原子写入输出 HTML（先写临时文件，再 rename）
pub fn write_html(cfg: &Config, snap: &Snapshot, generated: &str) -> Result<()> {
    let json = page_json(
        cfg,
        &snap.tree,
        &snap.files,
        &snap.encodings,
        &snap.line_endings,
        Some(&snap.stats),
        generated,
        false,
    )?;
    let mut html = TEMPLATE.replacen(DATA_PLACEHOLDER, &json, 1);
    html = embed_keyboard_shortcuts(&html);
    // 只有文档里真的有 mermaid 代码块时才嵌入 Mermaid，避免其他页面变大
    let needs_mermaid = snap.files.values().any(|text| {
        text.lines()
            .any(|l| l.trim_start().starts_with("```mermaid"))
    });
    html = html.replacen(MERMAID_PLACEHOLDER, &mermaid_tag(needs_mermaid), 1);
    let needs_highlight = needs_highlight(snap.files.keys().map(String::as_str));
    html = html.replacen(HIGHLIGHT_PLACEHOLDER, &highlight_tag(needs_highlight), 1);

    ensure_output_dir(cfg)?;
    let tmp = cfg.output.with_extension("html.tmp");
    fs::write(&tmp, html.as_bytes())
        .with_context(|| format!("Failed to write temporary file: {}", tmp.display()))?;
    fs::rename(&tmp, &cfg.output)
        .with_context(|| format!("Failed to replace output file: {}", cfg.output.display()))?;
    Ok(())
}

/// GUI 使用的按层加载页面：只包含每个根目录的第一层，不嵌入正文。
/// 目录的子节点与文件正文通过自定义协议按需读取。
/// Mermaid 脚本通过协议加载（doc-reader://localhost/mermaid.js），不嵌入页面。
pub fn app_html(cfg: &Config, generated: &str) -> Result<String> {
    let tree = crate::scan::shallow_tree(cfg);
    let files = std::collections::BTreeMap::new();
    let encodings = std::collections::BTreeMap::new();
    let line_endings = std::collections::BTreeMap::new();
    let json = page_json(
        cfg,
        &tree,
        &files,
        &encodings,
        &line_endings,
        None,
        generated,
        true,
    )?;
    let html = TEMPLATE.replacen(DATA_PLACEHOLDER, &json, 1);
    let html = embed_keyboard_shortcuts(&html);
    let html = html.replacen(HIGHLIGHT_PLACEHOLDER, &highlight_tag(true), 1);
    Ok(html.replacen(
        MERMAID_PLACEHOLDER,
        "<script src=\"doc-reader://localhost/mermaid.js\"></script>",
        1,
    ))
}

/// Mermaid 脚本内容（供 GUI 协议返回）
pub fn mermaid_js() -> &'static str {
    MERMAID_JS
}

/// 把根目录转换为前端可用的形式：统一使用 `/` 分隔符，
/// Windows 盘符路径补前导 `/`（例如 `C:\a` -> `/C:/a`），便于拼接 file:// URL。
fn root_for_js(root: &std::path::Path) -> String {
    let s = root.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        s
    } else {
        format!("/{s}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn script_json_cannot_close_script_tag() {
        let out = to_script_json(&json!({"text": "</script><!-- x \u{2028}"})).unwrap();
        assert!(!out.contains("</"), "输出不得包含 </: {out}");
        assert!(!out.contains("<!--"), "输出不得包含 <!--: {out}");
        assert!(!out.contains('\u{2028}'));
        // 仍然是合法 JSON，解析回来内容不变
        let back: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(back["text"], "</script><!-- x \u{2028}");
    }

    #[test]
    fn mermaid_script_only_when_needed() {
        assert!(mermaid_tag(false).is_empty());
        let tag = mermaid_tag(true);
        assert!(tag.starts_with("<script>") && tag.ends_with("</script>"));
        assert!(!mermaid_js().is_empty());
    }

    #[test]
    fn root_paths_use_forward_slashes_for_urls() {
        assert_eq!(root_for_js(std::path::Path::new("/tmp/docs")), "/tmp/docs");
        assert_eq!(
            root_for_js(std::path::Path::new("C:\\docs\\a")),
            "/C:/docs/a"
        );
    }

    #[test]
    fn theme_names_match_settings_values() {
        assert_eq!(theme_str(Theme::Dark), "dark");
        assert_eq!(theme_str(Theme::Light), "light");
    }

    #[test]
    fn keyboard_shortcut_runtime_is_embedded_in_rendered_html() {
        let html = embed_keyboard_shortcuts(TEMPLATE);
        assert!(!html.contains(KEYBOARD_SHORTCUTS_PLACEHOLDER));
        assert!(html.contains("DocDeskKeyboardShortcuts"));
    }
}

#[cfg(test)]
#[path = "render/tests.rs"]
mod document_viewer_tests;
