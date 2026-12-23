const assert = require("node:assert/strict");
const test = require("node:test");
const shortcuts = require("../src/keyboard_shortcuts.js");

test("BHV-document-viewer-006: code files show line numbers by default; markup and plain text do not", () => {
  for (const ext of ["py", "js", "rs", "json", "yaml", "c", "go"]) {
    assert.equal(shortcuts.lineNumbersByDefault(ext), true, `${ext} is code`);
  }
  for (const ext of ["md", "html", "htm", "xml", "txt", "log", "csv"]) {
    assert.equal(shortcuts.lineNumbersByDefault(ext), false, `${ext} is not code`);
  }
});

test("BHV-document-viewer-006: the checkbox state is remembered per file during one run", () => {
  const memory = shortcuts.createLineNumberMemory();
  assert.equal(memory.get("/root/a.py", "py"), true, "defaults apply before any change");
  memory.set("/root/a.py", false);
  assert.equal(memory.get("/root/a.py", "py"), false, "the changed file keeps its state");
  assert.equal(memory.get("/root/b.py", "py"), true, "other files keep their defaults");
  assert.equal(memory.get("/root/c.md", "md"), false, "markdown keeps its default");
});

test("BHV-document-viewer-006: a new run starts from the defaults again (session memory only)", () => {
  const first = shortcuts.createLineNumberMemory();
  first.set("/root/a.py", false);
  const restarted = shortcuts.createLineNumberMemory();
  assert.equal(restarted.get("/root/a.py", "py"), true);
});

test("BHV-document-viewer-006: the user can turn line numbers on for a markup file", () => {
  const memory = shortcuts.createLineNumberMemory();
  memory.set("/root/doc.md", true);
  assert.equal(memory.get("/root/doc.md", "md"), true, "an explicit choice overrides the markdown default");
});
