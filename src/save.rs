//! 把源码视图中的编辑结果写回原文件。
//! 只允许写入已索引根目录内的文件；路径键形如 `标签/相对路径`。

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use encoding_rs::{Encoding, UTF_8, UTF_16BE, UTF_16LE};

use crate::config::{RootDir, ext_matches};
use crate::i18n::{self, Lang};

/// 测试用的唯一后缀（进程号 + 时间）
#[cfg(test)]
pub(crate) fn tests_suffix() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// 允许编辑的扩展名（与页面中可渲染的类型一致）
const EDITABLE: &[&str] = &["md", "markdown", "htm", "html"];

#[derive(Debug)]
pub struct SourceFileMissing;

impl std::fmt::Display for SourceFileMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("source file no longer exists")
    }
}

impl std::error::Error for SourceFileMissing {}

#[derive(Debug)]
pub struct SourceParentMissing {
    pub path: PathBuf,
}

impl std::fmt::Display for SourceParentMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "parent directory no longer exists: {}",
            self.path.display()
        )
    }
}

impl std::error::Error for SourceParentMissing {}

#[derive(Debug)]
pub struct SourceRootMissing;

impl std::fmt::Display for SourceRootMissing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("index root no longer exists")
    }
}

impl std::error::Error for SourceRootMissing {}

#[derive(Debug)]
pub struct SourceFileAlreadyExists;

impl std::fmt::Display for SourceFileAlreadyExists {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a file already exists at the original path")
    }
}

impl std::error::Error for SourceFileAlreadyExists {}

/// UI save request entry point. Re-creation is allowed only after explicit user confirmation.
#[allow(clippy::too_many_arguments)]
pub fn write_document_request(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    logical: &str,
    content: &str,
    encoding_name: &str,
    bom: bool,
    line_ending: &str,
    lang: Lang,
    encoding_only: bool,
    recreate_missing: bool,
    create_missing_parents: bool,
) -> Result<(PathBuf, u64)> {
    write_document_with_policy(
        roots,
        extensions,
        logical,
        content,
        encoding_name,
        bom,
        line_ending,
        lang,
        encoding_only,
        recreate_missing,
        create_missing_parents,
    )
}

/// 把 `content` 写入路径键 `logical` 对应的文件，返回实际写入的绝对路径
pub fn write_document(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    logical: &str,
    content: &str,
) -> Result<PathBuf> {
    write_document_with_encoding(
        roots,
        extensions,
        logical,
        content,
        "UTF-8",
        false,
        "LF",
        Lang::En,
    )
    .map(|(path, _)| path)
}

/// Write edited text using the source file's detected encoding and BOM state.
#[allow(clippy::too_many_arguments)]
pub fn write_document_with_encoding(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    logical: &str,
    content: &str,
    encoding_name: &str,
    bom: bool,
    line_ending: &str,
    lang: Lang,
) -> Result<(PathBuf, u64)> {
    write_document_with_policy(
        roots,
        extensions,
        logical,
        content,
        encoding_name,
        bom,
        line_ending,
        lang,
        false,
        false,
        false,
    )
}

/// Re-encode any configured text file without allowing its displayed content to be edited.
#[allow(clippy::too_many_arguments)]
pub fn rewrite_document_encoding(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    logical: &str,
    content: &str,
    encoding_name: &str,
    bom: bool,
    line_ending: &str,
    lang: Lang,
) -> Result<(PathBuf, u64)> {
    write_document_with_policy(
        roots,
        extensions,
        logical,
        content,
        encoding_name,
        bom,
        line_ending,
        lang,
        true,
        false,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn write_document_with_policy(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    logical: &str,
    content: &str,
    encoding_name: &str,
    bom: bool,
    line_ending: &str,
    lang: Lang,
    encoding_only: bool,
    recreate_missing: bool,
    create_missing_parents: bool,
) -> Result<(PathBuf, u64)> {
    let (label, rel) = logical.split_once('/').context("路径格式错误")?;
    let root = roots
        .iter()
        .find(|r| r.label == label)
        .context("该文件不在索引根目录中")?;

    // 相对路径只能是普通的目录名，不允许 .. 或绝对路径
    let rel_path = Path::new(rel);
    if rel.is_empty()
        || !rel_path
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        bail!("非法的文件路径");
    }
    let name = rel_path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    if (!encoding_only && !EDITABLE.contains(&ext.as_str())) || !ext_matches(extensions, &name) {
        bail!("该类型的文件不支持保存");
    }
    if !matches!(line_ending, "LF" | "CRLF" | "CR" | "Mixed") {
        bail!("不支持的换行符格式");
    }

    let target = root.path.join(rel_path);
    let target_missing = match fs::symlink_metadata(&target) {
        Ok(_) => false,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => return Err(error).context("无法检查源文件状态"),
    };
    if recreate_missing && !target_missing {
        return Err(SourceFileAlreadyExists.into());
    }

    // 重建文件前逐级检查父目录。缺失目录只有在单独确认后才创建，且不跟随
    // 目录符号链接，避免路径检查与实际写入落到索引根目录之外。
    let canon_root = canonical_index_root(&root.path)?;
    let create_parent_dirs = recreate_missing && create_missing_parents;
    let relative_parent = rel_path.parent().unwrap_or_else(|| Path::new(""));
    let mut resolved_parent = None;
    let canon = if target_missing {
        match resolve_parent_directories(&canon_root, relative_parent, false) {
            Ok(parent) => resolved_parent = Some(parent),
            Err(error)
                if create_parent_dirs && error.downcast_ref::<SourceParentMissing>().is_some() => {}
            Err(error) => return Err(error),
        }
        if !recreate_missing {
            return Err(SourceFileMissing.into());
        }
        None
    } else {
        if !target.is_file() {
            bail!("目标路径不是文件：{logical}");
        }
        let canon = fs::canonicalize(&target).context("无法解析文件路径")?;
        if !canon.starts_with(&canon_root) {
            bail!("文件不在索引根目录内");
        }
        Some(canon)
    };
    let original = if !target_missing
        && (encoding_only && !EDITABLE.contains(&ext.as_str()) || line_ending == "Mixed")
    {
        Some(fs::read(canon.as_deref().context("无法解析文件路径")?).context("无法读取源文件")?)
    } else {
        None
    };
    if encoding_only
        && !target_missing
        && !EDITABLE.contains(&ext.as_str())
        && !crate::scan::decoded_text_matches_ignoring_line_endings(
            original.as_deref().context("无法读取源文件")?,
            content,
        )
    {
        bail!("{}", i18n::tr(lang, "save.encodingSourceChanged"));
    }

    let encoded_text = if line_ending == "Mixed" {
        let original_text = original.as_deref().and_then(crate::scan::decoded_text);
        preserve_line_endings(content, original_text.as_deref())
    } else {
        convert_line_endings(content, line_ending)
    };

    let encoding = Encoding::for_label(encoding_name.as_bytes()).ok_or_else(|| {
        anyhow!(i18n::trf(
            lang,
            "save.encodingUnsupported",
            &[encoding_name]
        ))
    })?;
    let (encoded, _, had_errors) = encoding.encode(&encoded_text);
    if had_errors {
        bail!(
            "{}",
            i18n::trf(lang, "save.encodingUnrepresentable", &[encoding_name])
        );
    }
    let bom_bytes: &[u8] = if !bom {
        &[]
    } else if encoding == UTF_8 {
        b"\xEF\xBB\xBF"
    } else if encoding == UTF_16LE {
        b"\xFF\xFE"
    } else if encoding == UTF_16BE {
        b"\xFE\xFF"
    } else {
        bail!("{}", i18n::tr(lang, "save.encodingBomUnsupported"));
    };
    let mut bytes = Vec::with_capacity(bom_bytes.len() + encoded.len());
    bytes.extend_from_slice(bom_bytes);
    bytes.extend_from_slice(encoded.as_ref());

    if !bom
        && (encoding == UTF_16LE || encoding == UTF_16BE)
        && !crate::scan::reliably_decodes_as_bomless_utf16(&bytes, encoding.name())
    {
        bail!("{}", i18n::tr(lang, "save.encodingBomRequired"));
    }

    let size = bytes.len() as u64;
    let canon = match canon {
        Some(path) => path,
        None => {
            let parent = if create_parent_dirs {
                resolve_parent_directories(&canon_root, relative_parent, true)?
            } else {
                resolved_parent.context("无法解析文件父目录")?
            };
            parent.join(target.file_name().context("无法解析文件名")?)
        }
    };
    if recreate_missing {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&canon)
            .map_err(|error| {
                if error.kind() == std::io::ErrorKind::AlreadyExists {
                    anyhow::Error::new(SourceFileAlreadyExists)
                } else {
                    anyhow::Error::new(error)
                }
            })
            .with_context(|| format!("无法重新创建文件：{}", canon.display()))?;
        file.write_all(&bytes)
            .with_context(|| format!("写入失败：{}", canon.display()))?;
    } else {
        fs::write(&canon, bytes).with_context(|| format!("写入失败：{}", canon.display()))?;
    }
    Ok((canon, size))
}

fn canonical_index_root(root: &Path) -> Result<PathBuf> {
    let canonical = match fs::canonicalize(root) {
        Ok(path) => path,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(SourceRootMissing.into());
        }
        Err(error) => return Err(error).context("无法解析索引根目录"),
    };
    if !canonical.is_dir() {
        bail!("索引根路径不是目录：{}", root.display());
    }
    Ok(canonical)
}

fn resolve_parent_directories(
    canonical_root: &Path,
    relative_parent: &Path,
    create_missing: bool,
) -> Result<PathBuf> {
    let mut current = canonical_root.to_path_buf();
    for component in relative_parent.components() {
        let Component::Normal(name) = component else {
            bail!("非法的父目录路径");
        };
        current.push(name);

        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && create_missing => {
                match fs::create_dir(&current) {
                    Ok(()) => fs::symlink_metadata(&current)
                        .with_context(|| format!("无法检查新建目录：{}", current.display()))?,
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                        fs::symlink_metadata(&current)
                            .with_context(|| format!("无法检查目录：{}", current.display()))?
                    }
                    Err(error) => {
                        return Err(error)
                            .with_context(|| format!("无法创建目录：{}", current.display()));
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(SourceParentMissing { path: current }.into());
            }
            Err(error) => {
                return Err(error).with_context(|| format!("无法检查目录：{}", current.display()));
            }
        };

        if metadata.file_type().is_symlink() {
            bail!("重建路径中包含符号链接：{}", current.display());
        }
        if !metadata.is_dir() {
            bail!("父路径中的项目不是目录：{}", current.display());
        }
        let canonical = fs::canonicalize(&current)
            .with_context(|| format!("无法解析父目录：{}", current.display()))?;
        if !canonical.starts_with(canonical_root) {
            bail!("父目录不在索引根目录内：{}", current.display());
        }
        current = canonical;
    }
    Ok(current)
}

fn convert_line_endings(text: &str, line_ending: &str) -> String {
    let ending = match line_ending {
        "CRLF" => "\r\n",
        "CR" => "\r",
        _ => "\n",
    };
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            result.push_str(ending);
        } else if ch == '\n' {
            result.push_str(ending);
        } else {
            result.push(ch);
        }
    }
    result
}

fn line_endings_in(text: &str) -> Vec<&'static str> {
    let bytes = text.as_bytes();
    let mut endings = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                endings.push("\r\n");
                i += 2;
            }
            b'\r' => {
                endings.push("\r");
                i += 1;
            }
            b'\n' => {
                endings.push("\n");
                i += 1;
            }
            _ => i += 1,
        }
    }
    endings
}

fn preserve_line_endings(text: &str, original: Option<&str>) -> String {
    let original_endings = original.map(line_endings_in).unwrap_or_default();
    let fallback = if original_endings.is_empty() {
        "\n"
    } else {
        let crlf = original_endings
            .iter()
            .filter(|ending| **ending == "\r\n")
            .count();
        let cr = original_endings
            .iter()
            .filter(|ending| **ending == "\r")
            .count();
        let lf = original_endings.len() - crlf - cr;
        if crlf >= cr && crlf >= lf {
            "\r\n"
        } else if cr > lf {
            "\r"
        } else {
            "\n"
        }
    };

    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut line = 0;
    while let Some(ch) = chars.next() {
        if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                chars.next();
            }
            result.push_str(original_endings.get(line).copied().unwrap_or(fallback));
            line += 1;
        } else if ch == '\n' {
            result.push_str(original_endings.get(line).copied().unwrap_or(fallback));
            line += 1;
        } else {
            result.push(ch);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn setup() -> (PathBuf, Vec<RootDir>, HashSet<String>) {
        let base = std::env::temp_dir().join(format!(
            "docdesk-save-{}-{}",
            std::process::id(),
            rand_suffix()
        ));
        let root = base.join("docs");
        fs::create_dir_all(root.join("sub")).unwrap();
        fs::write(root.join("a.md"), "old").unwrap();
        fs::write(root.join("sub/b.html"), "old").unwrap();
        fs::write(root.join("c.txt"), "old").unwrap();
        let roots = vec![RootDir {
            label: "docs".into(),
            path: fs::canonicalize(&root).unwrap(),
        }];
        let exts: HashSet<String> = ["md", "html", "txt"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        (base, roots, exts)
    }

    fn rand_suffix() -> u128 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    }

    #[test]
    fn writes_editable_files_inside_roots() {
        let (base, roots, exts) = setup();
        write_document(&roots, &exts, "docs/a.md", "new").unwrap();
        assert_eq!(
            fs::read_to_string(roots[0].path.join("a.md")).unwrap(),
            "new"
        );
        write_document(&roots, &exts, "docs/sub/b.html", "<p>x</p>").unwrap();
        assert_eq!(
            fs::read_to_string(roots[0].path.join("sub/b.html")).unwrap(),
            "<p>x</p>"
        );
        fs::remove_dir_all(base).ok();
    }

    #[test]
    fn rejects_traversal_unknown_root_and_other_types() {
        let (base, roots, exts) = setup();
        assert!(write_document(&roots, &exts, "docs/../x.md", "bad").is_err());
        assert!(write_document(&roots, &exts, "docs/sub/../../x.md", "bad").is_err());
        assert!(write_document(&roots, &exts, "other/a.md", "bad").is_err());
        assert!(write_document(&roots, &exts, "docs/c.txt", "bad").is_err());
        assert!(write_document(&roots, &exts, "docs/missing.md", "bad").is_err());
        assert_eq!(
            fs::read_to_string(roots[0].path.join("c.txt")).unwrap(),
            "old"
        );
        fs::remove_dir_all(base).ok();
    }
}

// ---- 文件管理：新建目录 / 新建文件 / 重命名 / 删除 / 移动 ----
// 路径键形如 `标签/相对路径`；标签本身（不带相对路径）表示根目录，根目录不能删除、重命名或移动。

/// 文件或目录名是否合法：非空、不含路径分隔符和控制字符、不是 . 或 ..、前后无空白
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name == name.trim()
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|c| c == '/' || c == '\\' || c.is_control())
}

/// 解析路径键为绝对路径；拒绝 .. 与绝对路径，并确认位于根目录内（含符号链接的情况）
fn resolve(roots: &[RootDir], logical: &str) -> Result<(RootDir, PathBuf, String)> {
    let (label, rel) = match logical.split_once('/') {
        Some((l, r)) => (l, r),
        None => (logical, ""),
    };
    let root = roots
        .iter()
        .find(|r| r.label == label)
        .cloned()
        .context("该位置不在索引根目录中")?;
    let rel_path = Path::new(rel);
    if !rel_path
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
    {
        bail!("非法的路径");
    }
    let abs = root.path.join(rel_path);
    let canon_root = fs::canonicalize(&root.path).context("无法解析根目录")?;
    // 已存在的路径必须规范化后仍在根目录内
    if let Ok(canon) = fs::canonicalize(&abs)
        && !canon.starts_with(&canon_root)
    {
        bail!("路径不在索引根目录内");
    }
    Ok((root, abs, rel.to_string()))
}

/// 目录是否存在（不跟随符号链接）
fn is_real_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).map(|m| m.is_dir()).unwrap_or(false)
}

fn check_file_ext(extensions: &HashSet<String>, name: &str) -> Result<()> {
    if !ext_matches(extensions, name) {
        bail!("文件扩展名只能是索引设置中的类型");
    }
    Ok(())
}

fn join_logical(parent: &str, name: &str) -> String {
    if parent.is_empty() {
        name.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// 在 parent 目录下新建子目录
pub fn create_dir(roots: &[RootDir], parent: &str, name: &str) -> Result<String> {
    if !valid_name(name) {
        bail!("目录名不合法");
    }
    let (_root, abs, _) = resolve(roots, parent)?;
    if !is_real_dir(&abs) {
        bail!("父目录不存在");
    }
    let target = abs.join(name);
    if fs::symlink_metadata(&target).is_ok() {
        bail!("同名文件或目录已存在");
    }
    fs::create_dir(&target).with_context(|| format!("创建目录失败：{}", target.display()))?;
    Ok(join_logical(parent, name))
}

/// 在 parent 目录下新建空文件（扩展名必须是索引设置中的类型）
pub fn create_file(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    parent: &str,
    name: &str,
) -> Result<String> {
    if !valid_name(name) {
        bail!("文件名不合法");
    }
    check_file_ext(extensions, name)?;
    let (_root, abs, _) = resolve(roots, parent)?;
    if !is_real_dir(&abs) {
        bail!("父目录不存在");
    }
    let target = abs.join(name);
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => anyhow::anyhow!("同名文件已存在"),
            _ => anyhow::anyhow!("新建文件失败：{e}"),
        })?;
    Ok(join_logical(parent, name))
}

/// 删除文件或目录（目录会连同内容一起删除）；根目录不能删除
pub fn delete(roots: &[RootDir], logical: &str) -> Result<()> {
    let (_root, abs, rel) = resolve(roots, logical)?;
    if rel.is_empty() {
        bail!("根目录不能删除");
    }
    let meta = fs::symlink_metadata(&abs).context("文件或目录不存在")?;
    if meta.file_type().is_symlink() {
        bail!("不能删除符号链接");
    }
    if meta.is_dir() {
        fs::remove_dir_all(&abs).with_context(|| format!("删除失败：{}", abs.display()))?;
    } else {
        fs::remove_file(&abs).with_context(|| format!("删除失败：{}", abs.display()))?;
    }
    Ok(())
}

/// 重命名：新名称在同一目录下；文件的新名称仍须是索引设置中的扩展名
pub fn rename(
    roots: &[RootDir],
    extensions: &HashSet<String>,
    logical: &str,
    new_name: &str,
) -> Result<String> {
    if !valid_name(new_name) {
        bail!("名称不合法");
    }
    let (_root, abs, rel) = resolve(roots, logical)?;
    if rel.is_empty() {
        bail!("根目录不能重命名");
    }
    let meta = fs::symlink_metadata(&abs).context("文件或目录不存在")?;
    if meta.file_type().is_symlink() {
        bail!("不能重命名符号链接");
    }
    if !meta.is_dir() {
        check_file_ext(extensions, new_name)?;
    }
    let parent_abs = abs.parent().context("无法确定父目录")?;
    let target = parent_abs.join(new_name);
    if fs::symlink_metadata(&target).is_ok() {
        bail!("同名文件或目录已存在");
    }
    fs::rename(&abs, &target).with_context(|| format!("重命名失败：{}", abs.display()))?;
    let parent_logical = logical.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
    Ok(join_logical(parent_logical, new_name))
}

/// 把 src 移动到目录 dest_dir 下（保持名称）。不能移动根目录；不能把目录移动到自己内部
pub fn move_into(roots: &[RootDir], src: &str, dest_dir: &str) -> Result<String> {
    let (_r1, src_abs, src_rel) = resolve(roots, src)?;
    if src_rel.is_empty() {
        bail!("根目录不能移动");
    }
    let (_r2, dest_abs, _) = resolve(roots, dest_dir)?;
    if !is_real_dir(&dest_abs) {
        bail!("目标目录不存在");
    }
    let src_meta = fs::symlink_metadata(&src_abs).context("源文件或目录不存在")?;
    if src_meta.file_type().is_symlink() {
        bail!("不能移动符号链接");
    }
    let name = src_abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .context("无法确定名称")?;
    if src_meta.is_dir() {
        let src_canon = fs::canonicalize(&src_abs)?;
        let dest_canon = fs::canonicalize(&dest_abs)?;
        if dest_canon.starts_with(&src_canon) {
            bail!("不能把目录移动到它自己的内部");
        }
    }
    let target = dest_abs.join(&name);
    if src_abs == target {
        return Ok(src.to_string());
    }
    if fs::symlink_metadata(&target).is_ok() {
        bail!("目标位置已有同名文件或目录");
    }
    fs::rename(&src_abs, &target)
        .with_context(|| format!("移动失败（跨磁盘的移动不支持）：{}", src_abs.display()))?;
    Ok(join_logical(dest_dir, &name))
}

#[cfg(test)]
mod ops_tests {
    use super::*;

    fn setup() -> (PathBuf, Vec<RootDir>, HashSet<String>) {
        let base = std::env::temp_dir().join(format!(
            "docdesk-ops-{}-{}",
            std::process::id(),
            super::tests_suffix()
        ));
        let root = base.join("docs");
        fs::create_dir_all(root.join("a")).unwrap();
        fs::create_dir_all(root.join("b")).unwrap();
        fs::write(root.join("a/x.md"), "x").unwrap();
        let roots = vec![RootDir {
            label: "docs".into(),
            path: fs::canonicalize(&root).unwrap(),
        }];
        let exts: HashSet<String> = ["md", "html"].iter().map(|s| s.to_string()).collect();
        (base, roots, exts)
    }

    #[test]
    fn create_rename_move_delete() {
        let (base, roots, exts) = setup();
        assert_eq!(create_dir(&roots, "docs", "new").unwrap(), "docs/new");
        assert!(create_dir(&roots, "docs", "new").is_err(), "同名目录应失败");
        assert_eq!(
            create_file(&roots, &exts, "docs/new", "n.md").unwrap(),
            "docs/new/n.md"
        );
        assert!(
            create_file(&roots, &exts, "docs/new", "bad.txt").is_err(),
            "扩展名不在设置中应失败"
        );
        assert_eq!(
            rename(&roots, &exts, "docs/a/x.md", "y.html").unwrap(),
            "docs/a/y.html"
        );
        assert!(rename(&roots, &exts, "docs/a/y.html", "y.txt").is_err());
        assert_eq!(
            move_into(&roots, "docs/a/y.html", "docs/b").unwrap(),
            "docs/b/y.html"
        );
        assert!(roots[0].path.join("b/y.html").is_file());
        assert!(
            move_into(&roots, "docs/a", "docs/a").is_err(),
            "目录不能移动到自己内部"
        );
        assert!(
            move_into(&roots, "docs/b", "docs/b/new").is_err(),
            "不能移动到自身内部"
        );
        delete(&roots, "docs/b/y.html").unwrap();
        delete(&roots, "docs/new").unwrap();
        assert!(!roots[0].path.join("new").exists());
        assert!(delete(&roots, "docs").is_err(), "根目录不能删除");
        assert!(
            rename(&roots, &exts, "docs", "other").is_err(),
            "根目录不能重命名"
        );
        fs::remove_dir_all(base).ok();
    }

    #[test]
    fn rejects_bad_names_and_traversal() {
        let (base, roots, exts) = setup();
        assert!(create_dir(&roots, "docs", "..").is_err());
        assert!(create_dir(&roots, "docs", "a/b").is_err());
        assert!(create_dir(&roots, "docs/../..", "x").is_err());
        assert!(delete(&roots, "docs/../a").is_err());
        assert!(create_file(&roots, &exts, "other", "x.md").is_err());
        fs::remove_dir_all(base).ok();
    }
}
