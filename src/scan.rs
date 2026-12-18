use crate::{log_error, log_info, log_timing, log_warn};
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow, ensure};
use chardetng::EncodingDetector;
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE};
use serde::Serialize;
use walkdir::WalkDir;

use crate::config::{Config, ext_matches};

/// 用于判断二进制文件的前缀长度
const BINARY_SNIFF_BYTES: usize = 8192;

#[derive(Clone, Copy)]
enum TextDecodeError {
    Binary,
    UnknownEncoding,
}

#[derive(Serialize, Clone, Debug)]
pub struct TextEncoding {
    pub name: &'static str,
    pub bom: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct LineEnding {
    pub name: &'static str,
}

fn detect_line_ending(text: &str) -> LineEnding {
    let bytes = text.as_bytes();
    let (mut lf, mut crlf, mut cr) = (0usize, 0usize, 0usize);
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                crlf += 1;
                i += 2;
            }
            b'\r' => {
                cr += 1;
                i += 1;
            }
            b'\n' => {
                lf += 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    let kinds = (lf > 0) as usize + (crlf > 0) as usize + (cr > 0) as usize;
    let name = if kinds > 1 {
        "Mixed"
    } else if crlf > 0 {
        "CRLF"
    } else if cr > 0 {
        "CR"
    } else {
        "LF"
    };
    LineEnding { name }
}

pub struct DecodedText {
    pub text: String,
    pub encoding: TextEncoding,
}

/// Decode UTF-8, marked or detectable UTF-16, or a legacy encoding detected from the file bytes.
fn decode_text(data: &[u8]) -> std::result::Result<DecodedText, TextDecodeError> {
    if let Some(payload) = data.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        let text =
            String::from_utf8(payload.to_vec()).map_err(|_| TextDecodeError::UnknownEncoding)?;
        return Ok(DecodedText {
            text,
            encoding: TextEncoding {
                name: encoding_rs::UTF_8.name(),
                bom: true,
            },
        });
    }

    let utf16 = if data.starts_with(&[0xFF, 0xFE]) {
        Some((UTF_16LE, &data[2..]))
    } else if data.starts_with(&[0xFE, 0xFF]) {
        Some((UTF_16BE, &data[2..]))
    } else {
        None
    };
    if let Some((encoding, payload)) = utf16 {
        return decode_with_encoding(encoding, payload, true, false);
    }

    // UTF-16 without a BOM can only be identified confidently when one byte
    // lane is mostly zero (common for ASCII text). Leave ambiguous files to
    // the regular detector instead of guessing their encoding.
    if let Some(encoding) = detect_bomless_utf16(data) {
        return decode_with_encoding(encoding, data, false, true);
    }

    if data[..data.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
        return Err(TextDecodeError::Binary);
    }

    if let Ok(text) = std::str::from_utf8(data) {
        return Ok(DecodedText {
            text: text.strip_prefix('\u{FEFF}').unwrap_or(text).to_owned(),
            encoding: TextEncoding {
                name: encoding_rs::UTF_8.name(),
                bom: false,
            },
        });
    }

    let mut detector = EncodingDetector::new();
    detector.feed(data, true);
    let detected = detector.guess(None, false);
    match decode_with_encoding(detected, data, false, true) {
        Ok(text) => Ok(text),
        Err(TextDecodeError::Binary) => Err(TextDecodeError::Binary),
        Err(TextDecodeError::UnknownEncoding) => {
            // Latin-1 files are frequently labeled Windows-1252 in practice;
            // this fallback also handles short files with too little signal for detection.
            decode_with_encoding(encoding_rs::WINDOWS_1252, data, false, true)
        }
    }
}

fn detect_bomless_utf16(data: &[u8]) -> Option<&'static Encoding> {
    if data.len() < 4 || !data.len().is_multiple_of(2) {
        return None;
    }
    let sample_len = data.len().min(BINARY_SNIFF_BYTES) & !1;
    let sample = &data[..sample_len];
    let pairs = sample.len() / 2;
    let (mut even_zeros, mut odd_zeros) = (0usize, 0usize);
    for pair in sample.chunks_exact(2) {
        if pair[0] == 0 {
            even_zeros += 1;
        }
        if pair[1] == 0 {
            odd_zeros += 1;
        }
    }
    let threshold = pairs.div_ceil(4);
    let little_endian = odd_zeros >= threshold && odd_zeros > even_zeros.saturating_mul(2);
    let big_endian = even_zeros >= threshold && even_zeros > odd_zeros.saturating_mul(2);
    match (little_endian, big_endian) {
        (true, false) => Some(UTF_16LE),
        (false, true) => Some(UTF_16BE),
        _ => None,
    }
}

/// Return true only when the regular reader can identify these bytes as the
/// requested BOM-less UTF-16 encoding. Saving uses this to avoid writing a
/// file that would become ambiguous or unreadable on the next open.
pub(crate) fn reliably_decodes_as_bomless_utf16(data: &[u8], expected: &str) -> bool {
    decode_text(data)
        .map(|decoded| {
            !decoded.encoding.bom && decoded.encoding.name.eq_ignore_ascii_case(expected)
        })
        .unwrap_or(false)
}

/// Confirm a byte sequence still decodes to the text already shown in the UI,
/// allowing the line ending representation to differ.
pub(crate) fn decoded_text_matches_ignoring_line_endings(data: &[u8], expected: &str) -> bool {
    decode_text(data)
        .map(|decoded| normalize_line_endings(&decoded.text) == normalize_line_endings(expected))
        .unwrap_or(false)
}

fn normalize_line_endings(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            result.push('\n');
        } else {
            result.push(ch);
        }
    }
    result
}

pub(crate) fn decoded_text(data: &[u8]) -> Option<String> {
    decode_text(data).ok().map(|decoded| decoded.text)
}

fn decode_with_encoding(
    encoding: &'static Encoding,
    data: &[u8],
    bom: bool,
    reject_binary: bool,
) -> std::result::Result<DecodedText, TextDecodeError> {
    let (decoded, _, had_errors) = encoding.decode(data);
    if had_errors {
        return Err(TextDecodeError::UnknownEncoding);
    }
    let text = decoded.into_owned();
    if reject_binary
        && text
            .chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\n' | '\r' | '\t' | '\u{000C}'))
    {
        return Err(TextDecodeError::Binary);
    }
    Ok(DecodedText {
        text,
        encoding: TextEncoding {
            name: encoding.name(),
            bom,
        },
    })
}

#[derive(Serialize, Clone, Copy, Debug, Default)]
pub struct Stats {
    pub dirs: u64,
    pub files: u64,
    pub text: u64,
    pub binary: u64,
    pub large: u64,
    pub embedded_bytes: u64,
}

/// 目录树节点（与前端 JS 约定的结构一致）
#[derive(Serialize, Debug)]
pub struct Node {
    pub name: String,
    pub path: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub children: Vec<Node>,
    /// 懒加载：目录的子节点尚未读取（仅 GUI 按层加载时使用）
    #[serde(skip_serializing_if = "is_false")]
    pub lazy: bool,
    /// 修改时间（毫秒，UTC）；无法读取时不输出
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modified: Option<i64>,
    /// 创建时间（毫秒，UTC）；平台不支持或无法读取时不输出
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<i64>,
}

/// 从文件系统读取修改时间与创建时间
fn stamp_times(node: &mut Node, path: &Path) {
    if let Ok(meta) = fs::metadata(path) {
        node.modified = meta.modified().ok().and_then(to_ms);
        node.created = meta.created().ok().and_then(to_ms);
    }
}

fn to_ms(t: std::time::SystemTime) -> Option<i64> {
    t.duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_millis() as i64)
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// 一次完整索引的结果
pub struct Snapshot {
    pub tree: Node,
    /// 相对路径 -> 文本内容（仅嵌入可显示的文本文件）
    pub files: BTreeMap<String, String>,
    /// 相对路径 -> 源文件编码
    pub encodings: BTreeMap<String, TextEncoding>,
    /// 相对路径 -> 文件换行格式
    pub line_endings: BTreeMap<String, LineEnding>,
    pub stats: Stats,
}

struct Scanner<'a> {
    cfg: &'a Config,
    files: BTreeMap<String, String>,
    encodings: BTreeMap<String, TextEncoding>,
    line_endings: BTreeMap<String, LineEnding>,
    stats: Stats,
}

impl Scanner<'_> {
    /// 扫描目录（包括空目录）。读取目录失败时仍返回节点，不会返回 None。
    fn dir(&mut self, path: &Path, rel: &str, name: String) -> Option<Node> {
        let mut entries: Vec<fs::DirEntry> = match fs::read_dir(path) {
            Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
            Err(e) => {
                log_warn!("Failed to read directory {}: {e}", path.display());
                Vec::new()
            }
        };
        // 目录在前，其次按名称（忽略大小写）排序
        entries.sort_by_cached_key(|e| {
            let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
            (!is_dir, e.file_name().to_string_lossy().to_lowercase())
        });

        let mut children = Vec::new();
        for entry in entries {
            let child_name = entry.file_name().to_string_lossy().into_owned();
            if self.cfg.exclude.contains(&child_name) {
                continue;
            }
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            let child_path = entry.path();
            if child_path == self.cfg.output {
                continue; // 不索引自己生成的输出文件
            }
            let child_rel = if rel.is_empty() {
                child_name.clone()
            } else {
                format!("{rel}/{child_name}")
            };
            if ft.is_dir() {
                if let Some(mut node) = self.dir(&child_path, &child_rel, child_name) {
                    stamp_times(&mut node, &child_path);
                    children.push(node);
                }
            } else if ft.is_file() && ext_matches(&self.cfg.extensions, &child_name) {
                let mut node = self.file(&child_path, &child_rel, child_name);
                stamp_times(&mut node, &child_path);
                children.push(node);
            }
        }

        // 空目录也保留在树中（便于在界面中新建、重命名、移动目录）
        self.stats.dirs += 1;
        Some(Node {
            name,
            path: rel.to_string(),
            kind: "dir",
            size: None,
            note: None,
            children,
            lazy: false,
            modified: None,
            created: None,
        })
    }

    fn file(&mut self, path: &Path, rel: &str, name: String) -> Node {
        self.stats.files += 1;
        let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        let mut node = Node {
            name,
            path: rel.to_string(),
            kind: "file",
            size: Some(size),
            note: None,
            children: Vec::new(),
            lazy: false,
            modified: None,
            created: None,
        };

        if size > self.cfg.max_size {
            self.stats.large += 1;
            node.note = Some(crate::i18n::trf(
                self.cfg.lang,
                "note.large",
                &[&size.to_string()],
            ));
            return node;
        }

        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                log_warn!("Failed to read file {}: {e}", path.display());
                node.note = Some(crate::i18n::trf(
                    self.cfg.lang,
                    "note.readFail",
                    &[&e.to_string()],
                ));
                return node;
            }
        };

        match decode_text(&data) {
            Ok(decoded) => {
                self.stats.text += 1;
                self.stats.embedded_bytes += decoded.text.len() as u64;
                self.line_endings
                    .insert(rel.to_string(), detect_line_ending(&decoded.text));
                self.files.insert(rel.to_string(), decoded.text);
                self.encodings
                    .insert(rel.to_string(), decoded.encoding.clone());
            }
            Err(error) => {
                self.stats.binary += 1;
                let key = match error {
                    TextDecodeError::Binary => "note.binary",
                    TextDecodeError::UnknownEncoding => "note.encodingUnknown",
                };
                node.note = Some(crate::i18n::tr(self.cfg.lang, key).into());
            }
        }
        node
    }
}

/// 完整索引：遍历目录并读取文本内容
pub fn full_scan(cfg: &Config) -> Result<Snapshot> {
    let mut scanner = Scanner {
        cfg,
        files: BTreeMap::new(),
        encodings: BTreeMap::new(),
        line_endings: BTreeMap::new(),
        stats: Stats::default(),
    };
    // 每个根目录的路径键以它的唯一标签开头（如 "docs/TVO-10949/x.md"）
    let mut root_nodes: Vec<Node> = Vec::new();
    for r in &cfg.roots {
        let node = scanner
            .dir(&r.path, &r.label, r.label.clone())
            .unwrap_or(Node {
                name: r.label.clone(),
                path: r.label.clone(),
                kind: "dir",
                size: None,
                note: None,
                children: Vec::new(),
                lazy: false,
                modified: None,
                created: None,
            });
        root_nodes.push(node);
    }
    let tree = if root_nodes.len() == 1 {
        root_nodes.pop().unwrap()
    } else {
        // 多个根目录：顶层为虚拟节点，其子节点即各个根目录
        Node {
            name: String::new(),
            path: String::new(),
            kind: "dir",
            size: None,
            note: None,
            children: root_nodes,
            lazy: false,
            modified: None,
            created: None,
        }
    };
    Ok(Snapshot {
        tree,
        files: scanner.files,
        encodings: scanner.encodings,
        line_endings: scanner.line_endings,
        stats: scanner.stats,
    })
}

/// 轻量指纹：记录目录路径，以及被索引文件的路径 / 大小 / 修改时间，不读取内容。
/// 目录路径用于捕获空文件夹的增删；目录修改时间和不支持的文件变化不会触发重新索引。
pub fn fingerprint(cfg: &Config) -> Result<u64> {
    let cancelled = AtomicBool::new(false);
    let active_reads = AtomicUsize::new(0);
    fingerprint_cancellable(cfg, &cancelled, &active_reads, |_| {})?
        .context("Fingerprint scan interrupted unexpectedly")
}

/// 计算轻量指纹；取消时返回 `None`，供 GUI 在配置更改时丢弃过期扫描。
pub fn fingerprint_cancellable(
    cfg: &Config,
    cancelled: &AtomicBool,
    active_reads: &AtomicUsize,
    mut report_progress: impl FnMut(u64),
) -> Result<Option<u64>> {
    let mut entries: Vec<(String, u64, u128, u8)> = Vec::new();
    let mut examined = 0u64;
    for r in &cfg.roots {
        let walker = WalkDir::new(&r.path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !cfg.exclude.contains(name.as_ref()) && e.path() != cfg.output
            });
        for entry in walker {
            if cancelled.load(Ordering::Relaxed) {
                return Ok(None);
            }
            while active_reads.load(Ordering::Relaxed) > 0 {
                if cancelled.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            examined += 1;
            if examined.is_multiple_of(256) {
                report_progress(examined);
            }
            let Ok(entry) = entry else { continue };
            let path = entry.path().to_string_lossy().into_owned();
            if entry.file_type().is_dir() {
                entries.push((path, 0, 0, 0));
                continue;
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy();
            if !ext_matches(&cfg.extensions, &name) {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            entries.push((path, meta.len(), mtime, 1));
        }
    }
    if cancelled.load(Ordering::Relaxed) {
        return Ok(None);
    }
    report_progress(examined);
    entries.sort();
    let mut hasher = DefaultHasher::new();
    entries.hash(&mut hasher);
    Ok(Some(hasher.finish()))
}

/// 供 render 使用的上下文检查（输出目录必须存在）
pub fn ensure_output_dir(cfg: &Config) -> Result<()> {
    if let Some(parent) = cfg.output.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create output directory: {}", parent.display()))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// 按层加载（GUI 使用）：只读取一层，不读取正文；正文按文件单独读取
// ---------------------------------------------------------------------------

/// 把「标签/相对路径」解析为磁盘路径。
/// 拒绝 `..`、空分量、反斜杠，并拒绝经过符号链接的路径，防止越出根目录。
pub fn resolve_rel(cfg: &Config, rel: &str) -> Option<PathBuf> {
    let mut parts = rel.split('/');
    let label = parts.next()?;
    let root = cfg.roots.iter().find(|r| r.label == label)?;
    let mut p = root.path.clone();
    for part in parts {
        if part.is_empty() || part == "." || part == ".." || part.contains('\\') {
            return None;
        }
        p.push(part);
        match fs::symlink_metadata(&p) {
            Ok(m) if !m.file_type().is_symlink() => {}
            _ => return None,
        }
    }
    Some(p)
}

/// 列出某个目录的直接子项（目录标记为 lazy，文件只带大小）
pub fn list_children(cfg: &Config, rel: &str) -> Result<Vec<Node>> {
    let dir = resolve_rel(cfg, rel).ok_or_else(|| anyhow!("Invalid directory path"))?;
    ensure!(dir.is_dir(), "Not a directory");
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(&dir)
        .with_context(|| format!("Failed to read directory: {}", dir.display()))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_cached_key(|e| {
        let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
        (!is_dir, e.file_name().to_string_lossy().to_lowercase())
    });
    let mut out = Vec::new();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if cfg.exclude.contains(&name) {
            continue;
        }
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let child = entry.path();
        if child == cfg.output {
            continue;
        }
        let child_rel = format!("{rel}/{name}");
        if ft.is_dir() {
            out.push(Node {
                name,
                path: child_rel,
                kind: "dir",
                size: None,
                note: None,
                children: Vec::new(),
                lazy: true,
                modified: None,
                created: None,
            });
        } else if ft.is_file() && ext_matches(&cfg.extensions, &name) {
            let size = fs::metadata(&child).map(|m| m.len()).unwrap_or(0);
            out.push(Node {
                name,
                path: child_rel,
                kind: "file",
                size: Some(size),
                note: None,
                children: Vec::new(),
                lazy: false,
                modified: None,
                created: None,
            });
        }
    }
    for n in out.iter_mut() {
        stamp_times(n, &dir.join(&n.name));
    }
    Ok(out)
}

/// 启动页面的树骨架：只包含根目录，第一层目录项由页面异步读取
pub fn shallow_tree(cfg: &Config) -> Node {
    let mut roots: Vec<Node> = cfg
        .roots
        .iter()
        .map(|r| Node {
            name: r.label.clone(),
            path: r.label.clone(),
            kind: "dir",
            size: None,
            note: None,
            children: Vec::new(),
            lazy: true,
            modified: None,
            created: None,
        })
        .collect();
    if roots.len() == 1 {
        // 单根目录：根节点直接读取第一层，子目录保持 lazy
        let mut root = roots.pop().unwrap();
        root.lazy = false;
        root.children = match list_children(cfg, &root.path) {
            Ok(children) => children,
            Err(e) => {
                log_warn!("Failed to read root directory: {e:#}");
                Vec::new()
            }
        };
        return root;
    }
    Node {
        name: String::new(),
        path: String::new(),
        kind: "dir",
        size: None,
        note: None,
        children: roots,
        lazy: false,
        modified: None,
        created: None,
    }
}

/// 单个文件的正文内容（与完整索引的规则一致：扩展名、大小上限、二进制与编码检查）
pub enum Content {
    Text {
        text: String,
        encoding: TextEncoding,
        line_ending: LineEnding,
    },
    Note(String),
}

pub fn read_content(cfg: &Config, rel: &str) -> Result<Content> {
    let path = resolve_rel(cfg, rel).ok_or_else(|| anyhow!("Invalid file path"))?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    ensure!(
        path.is_file() && ext_matches(&cfg.extensions, &name),
        "Not an indexable file"
    );
    ensure!(path != cfg.output, "Not an indexable file");
    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > cfg.max_size {
        return Ok(Content::Note(crate::i18n::trf(
            cfg.lang,
            "note.large",
            &[&size.to_string()],
        )));
    }
    let data = match fs::read(&path) {
        Ok(d) => d,
        Err(e) => {
            return Ok(Content::Note(crate::i18n::trf(
                cfg.lang,
                "note.readFail",
                &[&e.to_string()],
            )));
        }
    };
    Ok(match decode_text(&data) {
        Ok(decoded) => Content::Text {
            line_ending: detect_line_ending(&decoded.text),
            text: decoded.text,
            encoding: decoded.encoding,
        },
        Err(TextDecodeError::Binary) => {
            Content::Note(crate::i18n::tr(cfg.lang, "note.binary").into())
        }
        Err(TextDecodeError::UnknownEncoding) => {
            Content::Note(crate::i18n::tr(cfg.lang, "note.encodingUnknown").into())
        }
    })
}

#[cfg(test)]
mod lazy_tests {
    use super::*;
    use crate::config::{CloseBehavior, Config, RootDir, Theme};
    use crate::i18n::Lang;
    use std::collections::HashSet;
    use std::time::Duration;

    fn setup() -> (PathBuf, Config) {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base =
            std::env::temp_dir().join(format!("docdesk-lazy-{}-{nanos}", std::process::id()));
        let root = base.join("docs");
        fs::create_dir_all(root.join("a/deep")).unwrap();
        fs::write(root.join("a/x.md"), "x").unwrap();
        fs::write(root.join("a/deep/y.md"), "y").unwrap();
        fs::write(root.join("top.md"), "# 顶层").unwrap();
        fs::write(root.join("bin.dat"), "nope").unwrap();
        let cfg = Config {
            roots: vec![RootDir {
                label: "docs".into(),
                path: fs::canonicalize(&root).unwrap(),
            }],
            output: base.join("out.html"),
            interval: Duration::from_secs(600),
            theme: Theme::Auto,
            max_size: 1024 * 1024,
            recent_max: 100,
            extensions: ["md", "html"]
                .iter()
                .map(|s| s.to_string())
                .collect::<HashSet<_>>(),
            exclude: HashSet::new(),
            once: true,
            config_path: base.join("docdesk.toml"),
            log_dir: base.clone(),
            lang_setting: None,
            lang: Lang::En,
            close_behavior: CloseBehavior::Exit,
            check_updates: true,
            log_level: crate::LogLevel::Info,
            log_timing: false,
        };
        (base, cfg)
    }

    #[test]
    fn shallow_tree_loads_only_first_level() {
        let (base, cfg) = setup();
        let tree = shallow_tree(&cfg);
        // 单根目录：根节点即 docs，其第一层已读取，子目录保持 lazy
        assert_eq!(tree.path, "docs");
        assert!(!tree.lazy);
        let a = tree.children.iter().find(|c| c.name == "a").unwrap();
        assert!(a.lazy && a.children.is_empty(), "子目录不应在启动时读取");
        assert!(tree.children.iter().any(|c| c.name == "top.md" && !c.lazy));
        assert!(
            !tree.children.iter().any(|c| c.name == "bin.dat"),
            "不可索引的扩展名应被忽略"
        );
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn list_children_one_level_at_a_time() {
        let (base, cfg) = setup();
        let kids = list_children(&cfg, "docs/a").unwrap();
        let names: Vec<&str> = kids.iter().map(|k| k.name.as_str()).collect();
        assert_eq!(names, vec!["deep", "x.md"], "目录在前，且只列出直接子项");
        assert!(kids[0].lazy);
        assert_eq!(kids[0].path, "docs/a/deep");
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn rejects_escaping_paths() {
        let (base, cfg) = setup();
        assert!(resolve_rel(&cfg, "docs/../etc").is_none());
        assert!(resolve_rel(&cfg, "docs/a/..").is_none());
        assert!(resolve_rel(&cfg, "docs//a").is_none());
        assert!(resolve_rel(&cfg, "nope/a").is_none());
        assert!(list_children(&cfg, "docs/../..").is_err());
        assert!(resolve_rel(&cfg, "docs/a/x.md").is_some());
        let _ = fs::remove_dir_all(base);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_directories() {
        let (base, cfg) = setup();
        let outside = base.join("outside");
        fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, base.join("docs/link")).unwrap();
        assert!(resolve_rel(&cfg, "docs/link").is_none());
        assert!(list_children(&cfg, "docs/link").is_err());
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn read_content_matches_scanner_rules() {
        let (base, cfg) = setup();
        match read_content(&cfg, "docs/a/x.md").unwrap() {
            Content::Text { text, .. } => assert_eq!(text, "x"),
            Content::Note(n) => panic!("应读取正文，得到说明: {n}"),
        }
        assert!(
            read_content(&cfg, "docs/bin.dat").is_err(),
            "不可索引的扩展名不读取"
        );
        assert!(read_content(&cfg, "docs/a").is_err(), "目录不读取正文");
        let _ = fs::remove_dir_all(base);
    }
}

/// 后台指纹扫描的状态（UI 与扫描线程共享）。
#[derive(Default)]
pub struct FingerprintBaseline {
    pub generation: u64,
    pub value: Option<u64>,
    pub scanning: bool,
    pub processed: u64,
    pub failed: bool,
    pub retry_after: Option<std::time::Instant>,
}

/// 在独立的执行流程中运行一次后台指纹扫描（每次扫描开始自己的 trace id，见 BHV-logging-005）。
/// 结果写入 `baseline`；指纹相对上次变化时调用 `on_changed`。
/// `scan` 接收进度回调，通常是 `fingerprint_cancellable`。
pub fn spawn_fingerprint_scan<F>(
    scan: F,
    generation: u64,
    baseline: std::sync::Arc<std::sync::Mutex<FingerprintBaseline>>,
    on_changed: impl FnOnce() + Send + 'static,
    startup_started: std::time::Instant,
    log_startup_completion: bool,
) -> std::thread::JoinHandle<()>
where
    F: FnOnce(&mut dyn FnMut(u64)) -> Result<Option<u64>> + Send + 'static,
{
    crate::trace::spawn_flow(crate::trace::FLOW_SCAN, move || {
        log_info!("Background fingerprint scan started (generation {generation})");
        let scan_started = std::time::Instant::now();
        let progress_state = baseline.clone();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            scan(&mut |processed| {
                if let Ok(mut state) = progress_state.lock()
                    && state.generation == generation
                {
                    state.processed = processed;
                }
            })
        }));
        let result = match result {
            Ok(result) => result,
            Err(_) => {
                if let Ok(mut state) = baseline.lock()
                    && state.generation == generation
                {
                    state.scanning = false;
                    state.failed = true;
                    state.retry_after = Some(std::time::Instant::now() + Duration::from_secs(5));
                }
                log_warn!("Background fingerprint scan interrupted unexpectedly; retrying in 5s");
                return;
            }
        };
        let completed = match result {
            Ok(Some(fingerprint)) => {
                let mut changed = false;
                if let Ok(mut state) = baseline.lock()
                    && state.generation == generation
                {
                    changed = state.value.is_some_and(|previous| previous != fingerprint);
                    state.value = Some(fingerprint);
                    state.scanning = false;
                    state.failed = false;
                    state.retry_after = None;
                }
                if changed {
                    on_changed();
                }
                true
            }
            Ok(None) => {
                if let Ok(mut state) = baseline.lock()
                    && state.generation == generation
                {
                    state.scanning = false;
                    state.failed = true;
                    state.retry_after = Some(std::time::Instant::now() + Duration::from_secs(5));
                }
                false
            }
            Err(error) => {
                if let Ok(mut state) = baseline.lock()
                    && state.generation == generation
                {
                    state.scanning = false;
                    state.failed = true;
                    state.retry_after = Some(std::time::Instant::now() + Duration::from_secs(5));
                }
                log_error!("Background fingerprint scan failed: {error:#}");
                false
            }
        };
        if completed && crate::timing_log_enabled() && log_startup_completion {
            log_timing!(
                "[startup] background fingerprint done: scan={:.1} ms, process={:.1} ms",
                scan_started.elapsed().as_secs_f64() * 1000.0,
                startup_started.elapsed().as_secs_f64() * 1000.0
            );
        }
    })
}
