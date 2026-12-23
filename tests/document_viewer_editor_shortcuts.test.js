const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");
require("../src/keyboard_shortcuts.js");
const shortcuts = require("../src/keyboard_shortcuts.js");
const template = fs.readFileSync(path.join(__dirname, "../src/template.html"), "utf8");
const editorKeydown = template.match(/ta\.onkeydown = \(e\) => \{([\s\S]*?)\n    \};/)?.[1] || "";
// BHV-004 paste wiring lives in the document-level keydown listener for the editor.
const editorClipboardListener = template.match(/document\.addEventListener\("keydown", \(event\) => \{\n  const editor = event\.target;[\s\S]*?\n\}\);/)?.[0] || "";

function loadEditorClipboardHandler() {
  const source = template.match(/^function handleEditorClipboardShortcut\([\s\S]*?^\}/m)?.[0];
  assert.ok(source, "editor clipboard handler should exist in the rendered template");
  const context = { DocDeskKeyboardShortcuts: shortcuts };
  vm.runInNewContext(source, context);
  return context.handleEditorClipboardShortcut;
}

const handleEditorClipboardShortcut = loadEditorClipboardHandler();

function keyEvent(key, modifiers = {}) {
  return {
    key,
    ctrlKey: !!modifiers.ctrlKey,
    metaKey: !!modifiers.metaKey,
    altKey: !!modifiers.altKey,
    shiftKey: !!modifiers.shiftKey,
    preventDefault() { this.defaultPrevented = true; },
    defaultPrevented: false,
  };
}

test("BHV-document-viewer-003: routes the editor copy shortcut to the system clipboard", () => {
  const event = keyEvent("c", { ctrlKey: true });
  const editor = { value: "before selected after", selectionStart: 7, selectionEnd: 15 };
  let copiedText = "";

  const handled = handleEditorClipboardShortcut(event, "Linux", editor, {
    writeText(text) { copiedText = text; },
  });

  assert.equal(handled, true);
  assert.equal(copiedText, "selected");
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-003: wires editor copy shortcuts through the clipboard writer", () => {
  assert.match(editorKeydown, /selectAllEditor/);
  assert.match(template, /document\.addEventListener\("keydown"/);
  assert.match(template, /handleEditorClipboardShortcut\(event,/);
  assert.match(template, /writeText:\s*copyText/);
});

test("BHV-document-viewer-004: routes the editor paste shortcut through clipboard read", async () => {
  const event = keyEvent("v", { metaKey: true });
  const editor = {
    value: "before after",
    selectionStart: 7,
    selectionEnd: 7,
    setRangeText(text, start, end, mode) {
      this.value = this.value.slice(0, start) + text + this.value.slice(end);
      this.selectionStart = this.selectionEnd = mode === "end" ? start + text.length : end;
    },
  };
  let inputUpdated = false;

  const handled = handleEditorClipboardShortcut(event, "MacIntel", editor, {
    readText() { return Promise.resolve("pasted"); },
  }, () => { inputUpdated = true; });

  assert.equal(handled, true);
  assert.equal(event.defaultPrevented, true);
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(editor.value, "before pastedafter");
  assert.equal(inputUpdated, true);
});

test("BHV-document-viewer-004: tries native paste before asynchronous clipboard read", () => {
  const event = keyEvent("v", { ctrlKey: true });
  const editor = { value: "before after", selectionStart: 7, selectionEnd: 7 };
  const calls = [];

  const handled = handleEditorClipboardShortcut(event, "Linux", editor, {
    fallbackPaste() { calls.push("native"); return true; },
    readText() { calls.push("clipboard"); return Promise.resolve("unused"); },
  });

  assert.equal(handled, true);
  assert.deepEqual(calls, ["native"]);
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-004: wires editor paste shortcuts through clipboard read and input update", () => {
  assert.match(editorClipboardListener, /readText:\s*\(\)\s*=>\s*navigator\.clipboard/);
  assert.match(editorClipboardListener, /fallbackPaste:\s*\(\)\s*=>\s*document\.execCommand\("paste"\)/);
  assert.match(editorClipboardListener, /dispatchEvent\(new Event\("input"/);
});
