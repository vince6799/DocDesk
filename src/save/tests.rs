//! BHV-document-viewer-009 tests: plain text files are written back through the save path.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;

use crate::config::{RootDir, normalize_extensions};
use super::write_document;

fn temp_root(name: &str) -> (PathBuf, Vec<RootDir>) {
    let base = std::env::temp_dir().join(format!(
        "docdesk-text-files-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let root = base.join("docs");
    fs::create_dir_all(&root).unwrap();
    let roots = vec![RootDir {
        label: "docs".into(),
        path: root.canonicalize().unwrap(),
    }];
    (base, roots)
}

#[test]
fn bhv_document_viewer_009_plain_text_files_are_written_back() {
    let (base, roots) = temp_root("write");
    fs::write(roots[0].path.join("notes.txt"), "old").unwrap();
    let exts: HashSet<String> = normalize_extensions(["txt"]).unwrap();

    write_document(&roots, &exts, "docs/notes.txt", "new text").unwrap();

    assert_eq!(
        fs::read_to_string(roots[0].path.join("notes.txt")).unwrap(),
        "new text"
    );

    fs::write(roots[0].path.join("main.rs"), "fn main() {}").unwrap();
    let rs_exts: HashSet<String> = normalize_extensions(["rs"]).unwrap();
    write_document(&roots, &rs_exts, "docs/main.rs", "fn main() { }").unwrap();
    assert_eq!(
        fs::read_to_string(roots[0].path.join("main.rs")).unwrap(),
        "fn main() { }"
    );
    fs::remove_dir_all(base).ok();
}
