//! BHV-document-viewer-010 tests: configured extensions must be text files.

use super::normalize_extensions;

#[test]
fn bhv_document_viewer_010_configured_extensions_must_be_text() {
    for ext in ["md", "txt", "csv", "json", "yaml", "py", "rs", "toml"] {
        assert!(
            normalize_extensions([ext]).is_ok(),
            "{ext} should be accepted as text"
        );
    }
    for ext in ["cs", "m", "mm"] {
        assert!(
            normalize_extensions([ext]).is_ok(),
            "{ext} is a source file"
        );
    }
    assert!(
        normalize_extensions(["PDF"]).is_err(),
        "case does not make a binary type text"
    );
    for ext in ["pdf", "png", "exe", "zip", "docx"] {
        assert!(
            normalize_extensions([ext]).is_err(),
            "{ext} should be rejected: it is not a text file"
        );
    }
}
