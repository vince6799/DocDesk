const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");
const shortcuts = require("../src/keyboard_shortcuts.js");

function loadHighlighter() {
  const context = { window: {} };
  context.globalThis = context;
  vm.createContext(context);
  const source = fs.readFileSync(path.join(__dirname, "..", "assets", "highlight.bundle.min.js"), "utf8");
  vm.runInContext(source, context);
  return context.window.hljs;
}

const SAMPLES = {
  go: ["go", "func main() { fmt.Println(\"hi\") }"],
  java: ["java", "class A { int x = 1; }"],
  py: ["python", "def f(x):\n    return 'a'  # note"],
  js: ["javascript", "const a = () => 1; // note"],
  rs: ["rust", "fn main() { let x = 1; }"],
  c: ["c", "int main(void) { return 0; }"],
  cs: ["csharp", "class A { int x = 1; }"],
  cpp: ["cpp", "int x = 1; // note"],
  m: ["objectivec", "@interface A : NSObject\n@end"],
  swift: ["swift", "let x = 1\nfunc f() {}"],
};

test("BHV-document-viewer-011: requested languages map from their extensions and produce highlight tokens", () => {
  const hljs = loadHighlighter();
  assert.ok(hljs.listLanguages().length >= 190, "the bundle contains every highlight.js language");
  for (const [ext, [language, code]] of Object.entries(SAMPLES)) {
    assert.equal(shortcuts.languageFor(ext), language, `${ext} maps to ${language}`);
    const html = hljs.highlight(code, { language, ignoreIllegals: true }).value;
    assert.match(html, /class="hljs-/, `${language} produces highlight spans`);
  }
  assert.equal(shortcuts.languageFor("hs"), "hs", "unmapped extensions are resolved by highlight.js aliases");
  assert.equal(hljs.getLanguage(shortcuts.languageFor("pdf")), undefined, "unsupported extensions stay plain text");
  assert.ok(hljs.getLanguage(shortcuts.languageFor("hs")), "Haskell works without a dedicated mapping");
});

test("BHV-document-viewer-011: highlighted HTML splits into balanced lines that keep the source text", () => {
  const hljs = loadHighlighter();
  const code = "/* first\nsecond */ int x = 1;\n\nreturn \"a\\nb\";";
  const html = hljs.highlight(code, { language: "c", ignoreIllegals: true }).value;
  const lines = shortcuts.splitHighlightedHtml(html);
  assert.equal(lines.length, code.split("\n").length);
  for (const line of lines) {
    assert.equal((line.match(/<span/g) || []).length, (line.match(/<\/span>/g) || []).length, "each line is balanced");
  }
  const strip = (value) => value.replace(/<[^>]+>/g, "");
  assert.equal(lines.map(strip).join("\n"), strip(html));
});

test("BHV-document-viewer-011: extension aliases used by the file list resolve to the right language", () => {
  const hljs = loadHighlighter();
  assert.equal(shortcuts.languageFor("cs"), "csharp");
  assert.equal(shortcuts.languageFor("m"), "objectivec");
  assert.equal(shortcuts.languageFor("py"), "python");
  assert.ok(hljs.getLanguage(shortcuts.languageFor("cs")), "C# is in the bundle");
  assert.ok(hljs.getLanguage(shortcuts.languageFor("m")), "Objective-C is in the bundle");
});
