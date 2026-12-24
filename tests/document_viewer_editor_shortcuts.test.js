const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const test = require("node:test");
const vm = require("node:vm");
require("../src/keyboard_shortcuts.js");
const shortcuts = require("../src/keyboard_shortcuts.js");
const template = fs.readFileSync(path.join(__dirname, "../src/template.html"), "utf8");
const editorKeydown = template.match(/ta\.onkeydown = \(e\) => \{([\s\S]*?)\n    \};/)?.[1] || "";
// BHV-004 粘贴接线在编辑器的 `ta.onpaste` 上；keydown 只处理复制。
const editorPasteListener = template.match(/ta\.onpaste = \(e\) => \{[\s\S]*?\n    \};/)?.[0] || "";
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

test("BHV-document-viewer-004: does not intercept the paste shortcut in keydown", () => {
  const event = keyEvent("v", { metaKey: true });
  const editor = { value: "before after", selectionStart: 7, selectionEnd: 7 };

  // 粘贴不再由 keydown 处理：返回 false 且不 preventDefault，交由浏览器默认粘贴事件 → ta.onpaste。
  const handled = handleEditorClipboardShortcut(event, "MacIntel", editor, {
    readText() { throw new Error("must not be called"); },
    fallbackPaste() { throw new Error("must not be called"); },
  });

  assert.equal(handled, false);
  assert.equal(event.defaultPrevented, false);
});

test("BHV-document-viewer-004: wires the editor paste shortcut through the native paste event", () => {
  assert.match(editorPasteListener, /pasteIntoEditor\(e,\s*ta,\s*\(\)\s*=>\s*ta\.dispatchEvent\(new Event\("input"/);
  // keydown 不再拦截粘贴：不再引用 readText / execCommand("paste")。
  assert.doesNotMatch(editorClipboardListener, /readText/);
  assert.doesNotMatch(editorClipboardListener, /fallbackPaste/);
  assert.doesNotMatch(editorClipboardListener, /execCommand\("paste"\)/);
});
