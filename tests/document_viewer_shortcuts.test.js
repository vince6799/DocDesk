const assert = require("node:assert/strict");
const test = require("node:test");
const vm = require("node:vm");
const shortcuts = require("../src/keyboard_shortcuts.js");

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

function clipboardEvent(text = "") {
  const values = new Map([["text/plain", text]]);
  return {
    clipboardData: {
      types: ["text/plain"],
      setData(type, value) { values.set(type, value); },
      getData(type) { return values.get(type) || ""; },
    },
    preventDefault() { this.defaultPrevented = true; },
    defaultPrevented: false,
  };
}

function loadHtmlPreviewHandlers(selectedText = "selected HTML text", platform = "Linux") {
  const handlers = {};
  const body = {};
  const range = {
    root: null,
    selectNodeContents(node) { this.root = node; },
  };
  const selection = {
    range: null,
    toString() { return selectedText; },
    removeAllRanges() { this.range = null; },
    addRange(value) { this.range = value; },
  };
  const document = {
    body,
    addEventListener(type, handler) { handlers[type] = handler; },
    createRange() { return range; },
    getSelection() { return selection; },
  };

  vm.runInNewContext(shortcuts.htmlPreviewRelay(), {
    document,
    navigator: { platform, userAgent: "" },
    parent: { postMessage() {} },
    window: { getSelection: () => selection },
  });

  return { handlers, body, range, selection };
}

test("BHV-document-viewer-001: copies selected rendered preview text", () => {
  assert.equal(shortcuts.actionFor(keyEvent("c", { ctrlKey: true }), "Linux"), "copy");
  const event = clipboardEvent();
  const handled = shortcuts.copySelection(event, "selected preview text");

  assert.equal(handled, true);
  assert.equal(event.clipboardData.getData("text/plain"), "selected preview text");
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-001: copies selected HTML preview text", () => {
  const { handlers } = loadHtmlPreviewHandlers();
  const event = clipboardEvent();

  handlers.copy(event);

  assert.equal(event.clipboardData.getData("text/plain"), "selected HTML text");
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-002: selects only the rendered document", () => {
  const root = { id: "rendered" };
  const range = {
    root: null,
    selectNodeContents(node) { this.root = node; },
  };
  const selection = {
    range: null,
    removeAllRanges() { this.range = null; },
    addRange(value) { this.range = value; },
  };
  const doc = {
    createRange() { return range; },
    getSelection() { return selection; },
  };
  const event = keyEvent("a", { ctrlKey: true });

  const handled = shortcuts.selectAllPreview(event, "Linux", root, doc);

  assert.equal(handled, true);
  assert.equal(range.root, root);
  assert.equal(selection.range, range);
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-002: selects only the HTML preview body", () => {
  const { handlers, body, range, selection } = loadHtmlPreviewHandlers();
  const event = keyEvent("a", { ctrlKey: true });

  handlers.keydown(event);

  assert.equal(range.root, body);
  assert.equal(selection.range, range);
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-002: uses Command+A in the HTML preview on macOS", () => {
  const { handlers, body, range } = loadHtmlPreviewHandlers("selected HTML text", "MacIntel");
  const event = keyEvent("a", { metaKey: true });

  handlers.keydown(event);

  assert.equal(range.root, body);
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-003: copies the selected editor text", () => {
  assert.equal(shortcuts.actionFor(keyEvent("c", { metaKey: true }), "MacIntel"), "copy");
  const event = clipboardEvent();
  const editor = { value: "before selected after", selectionStart: 7, selectionEnd: 15 };

  const handled = shortcuts.copyEditorSelection(event, editor);

  assert.equal(handled, true);
  assert.equal(event.clipboardData.getData("text/plain"), "selected");
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-004: replaces editor selection with pasted text", () => {
  const event = clipboardEvent("pasted");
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

  const handled = shortcuts.pasteIntoEditor(event, editor, () => { inputUpdated = true; });

  assert.equal(handled, true);
  assert.equal(editor.value, "before pastedafter");
  assert.equal(inputUpdated, true);
  assert.equal(event.defaultPrevented, true);

  const replaceEvent = clipboardEvent("DocDesk");
  const selectedEditor = {
    value: "hello world",
    selectionStart: 6,
    selectionEnd: 11,
    setRangeText(text, start, end, mode) {
      this.value = this.value.slice(0, start) + text + this.value.slice(end);
      this.selectionStart = this.selectionEnd = mode === "end" ? start + text.length : end;
    },
  };
  assert.equal(shortcuts.pasteIntoEditor(replaceEvent, selectedEditor), true);
  assert.equal(selectedEditor.value, "hello DocDesk");
});

test("BHV-document-viewer-005: selects all editor text with the platform modifier", () => {
  const event = keyEvent("a", { metaKey: true });
  const editor = { selected: false, select() { this.selected = true; } };

  const handled = shortcuts.selectAllEditor(event, "MacIntel", editor);

  assert.equal(handled, true);
  assert.equal(editor.selected, true);
  assert.equal(event.defaultPrevented, true);
});

test("BHV-document-viewer-005: maps Ctrl to the primary modifier on Windows/Linux", () => {
  assert.equal(shortcuts.actionFor(keyEvent("a", { ctrlKey: true }), "Linux"), "selectAll");
  assert.equal(shortcuts.actionFor(keyEvent("a", { metaKey: true }), "MacIntel"), "selectAll");
  assert.equal(shortcuts.actionFor(keyEvent("a", { ctrlKey: true }), "MacIntel"), null);
  assert.equal(shortcuts.actionFor(keyEvent("c", { ctrlKey: true }), "Windows"), "copy");
  assert.equal(shortcuts.actionFor(keyEvent("v", { ctrlKey: true }), "Linux"), "paste");
  assert.equal(shortcuts.actionFor(keyEvent("c", { metaKey: true }), "MacIntel"), "copy");
  assert.equal(shortcuts.actionFor(keyEvent("v", { metaKey: true }), "MacIntel"), "paste");
});
