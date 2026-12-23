//! ADR-document-viewer-00003: the highlighter is embedded only when a document has a code file.

use super::needs_highlight;

#[test]
fn adr_document_viewer_00003_highlight_only_for_code_files() {
    assert!(!needs_highlight(["notes.txt", "doc.md", "page.html"]));
    assert!(
        !needs_highlight(["data.pdf", "image.png"]),
        "non-text files are not code"
    );
    assert!(needs_highlight(["notes.txt", "main.rs"]));
    assert!(
        needs_highlight(["SETUP.PY"]),
        "extensions are case-insensitive"
    );
    assert!(needs_highlight(["lib/util.js"]));
}
