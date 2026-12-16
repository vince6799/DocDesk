use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use anyhow::{anyhow, ensure, Context, Result};
use serde::Serialize;
use walkdir::WalkDir;

use crate::config::{ext_matches, Config};

/// 用于判断二进制文件的前缀长度
const BINARY_SNIFF_BYTES: usize = 8192;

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
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_millis() as i64)
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// 一次完整索引的结果
pub struct Snapshot {
    pub tree: Node,
    /// 相对路径 -> 文本内容（仅嵌入可显示的文本文件）
    pub files: BTreeMap<String, String>,
    pub stats: Stats,
}

struct Scanner<'a> {
    cfg: &'a Config,
    files: BTreeMap<String, String>,
    stats: Stats,
}

impl Scanner<'_> {
    /// 扫描目录（包括空目录）。读取目录失败时仍返回节点，不会返回 None。
    fn dir(&mut self, path: &Path, rel: &str, name: String) -> Option<Node> {
        let mut entries: Vec<fs::DirEntry> = match fs::read_dir(path) {
            Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
            Err(_) => Vec::new(),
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
            node.note = Some(crate::i18n::trf(self.cfg.lang, "note.large", &[&size.to_string()]));
            return node;
        }

        let data = match fs::read(path) {
            Ok(d) => d,
            Err(e) => {
                node.note = Some(crate::i18n::trf(self.cfg.lang, "note.readFail", &[&e.to_string()]));
                return node;
            }
        };

        if data[..data.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
            self.stats.binary += 1;
            node.note = Some(crate::i18n::tr(self.cfg.lang, "note.binary").into());
            return node;
        }

        match String::from_utf8(data) {
            Ok(text) => {
                self.stats.text += 1;
                self.stats.embedded_bytes += text.len() as u64;
                self.files.insert(rel.to_string(), text);
            }
            Err(_) => {
                self.stats.binary += 1;
                node.note = Some(crate::i18n::tr(self.cfg.lang, "note.nonUtf8").into());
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
        stats: Stats::default(),
    };
    // 每个根目录的路径键以它的唯一标签开头（如 "docs/TVO-10949/x.md"）
    let mut root_nodes: Vec<Node> = Vec::new();
    for r in &cfg.roots {
        let node = scanner.dir(&r.path, &r.label, r.label.clone()).unwrap_or(Node {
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
        stats: scanner.stats,
    })
}

/// 轻量指纹：只看「被索引的文件」的 路径 / 大小 / 修改时间，不读取内容。
/// 指纹变化即认为需要重新索引。扩展名不匹配的文件变化不会触发重新索引。
pub fn fingerprint(cfg: &Config) -> Result<u64> {
    let mut entries: Vec<(String, u64, u128)> = Vec::new();
    for r in &cfg.roots {
        let walker = WalkDir::new(&r.path)
            .follow_links(false)
            .into_iter()
            .filter_entry(|e| {
                let name = e.file_name().to_string_lossy();
                !cfg.exclude.contains(name.as_ref()) && e.path() != cfg.output
            });
        for entry in walker {
            let Ok(entry) = entry else { continue };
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
            entries.push((entry.path().to_string_lossy().into_owned(), meta.len(), mtime));
        }
    }
    entries.sort();
    let mut hasher = DefaultHasher::new();
    entries.hash(&mut hasher);
    Ok(hasher.finish())
}

/// 供 render 使用的上下文检查（输出目录必须存在）
pub fn ensure_output_dir(cfg: &Config) -> Result<()> {
    if let Some(parent) = cfg.output.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("无法创建输出目录 {}", parent.display()))?;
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
    let dir = resolve_rel(cfg, rel).ok_or_else(|| anyhow!("无效的目录路径"))?;
    ensure!(dir.is_dir(), "不是目录");
    let mut entries: Vec<fs::DirEntry> = fs::read_dir(&dir)
        .with_context(|| format!("无法读取目录 {}", dir.display()))?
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

/// 启动时的浅层树：每个根目录只展开第一层，其余目录保持 lazy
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
            children: list_children(cfg, &r.label).unwrap_or_default(),
            lazy: false,
            modified: None,
            created: None,
        })
        .collect();
    if roots.len() == 1 {
        return roots.pop().unwrap();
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
    Text(String),
    Note(String),
}

pub fn read_content(cfg: &Config, rel: &str) -> Result<Content> {
    let path = resolve_rel(cfg, rel).ok_or_else(|| anyhow!("无效的文件路径"))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    ensure!(path.is_file() && ext_matches(&cfg.extensions, &name), "不是可索引的文件");
    ensure!(path != cfg.output, "不是可索引的文件");
    let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    if size > cfg.max_size {
        return Ok(Content::Note(crate::i18n::trf(cfg.lang, "note.large", &[&size.to_string()])));
    }
    let data = match fs::read(&path) {
        Ok(d) => d,
        Err(e) => return Ok(Content::Note(crate::i18n::trf(cfg.lang, "note.readFail", &[&e.to_string()]))),
    };
    if data[..data.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
        return Ok(Content::Note(crate::i18n::tr(cfg.lang, "note.binary").into()));
    }
    Ok(match String::from_utf8(data) {
        Ok(text) => Content::Text(text),
        Err(_) => Content::Note(crate::i18n::tr(cfg.lang, "note.nonUtf8").into()),
    })
}

#[cfg(test)]
mod lazy_tests {
    use super::*;
    use crate::config::{Config, RootDir, Theme};
    use crate::i18n::Lang;
    use std::collections::HashSet;
    use std::time::Duration;

    fn setup() -> (PathBuf, Config) {
        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let base = std::env::temp_dir().join(format!("explorer-lazy-{}-{nanos}", std::process::id()));
        let root = base.join("docs");
        fs::create_dir_all(root.join("a/deep")).unwrap();
        fs::write(root.join("a/x.md"), "x").unwrap();
        fs::write(root.join("a/deep/y.md"), "y").unwrap();
        fs::write(root.join("top.md"), "# 顶层").unwrap();
        fs::write(root.join("bin.dat"), "nope").unwrap();
        let cfg = Config {
            roots: vec![RootDir { label: "docs".into(), path: fs::canonicalize(&root).unwrap() }],
            output: base.join("out.html"),
            interval: Duration::from_secs(600),
            theme: Theme::Auto,
            max_size: 1024 * 1024,
            recent_max: 100,
            extensions: ["md", "html"].iter().map(|s| s.to_string()).collect::<HashSet<_>>(),
            exclude: HashSet::new(),
            once: true,
            config_path: base.join("explorer.toml"),
            log_dir: base.clone(),
            lang_setting: None,
            lang: Lang::En,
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
        assert!(!tree.children.iter().any(|c| c.name == "bin.dat"), "不可索引的扩展名应被忽略");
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
            Content::Text(t) => assert_eq!(t, "x"),
            Content::Note(n) => panic!("应读取正文，得到说明: {n}"),
        }
        assert!(read_content(&cfg, "docs/bin.dat").is_err(), "不可索引的扩展名不读取");
        assert!(read_content(&cfg, "docs/a").is_err(), "目录不读取正文");
        let _ = fs::remove_dir_all(base);
    }
}
