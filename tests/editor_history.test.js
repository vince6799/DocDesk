const assert = require("node:assert/strict");
const test = require("node:test");
const shortcuts = require("../src/keyboard_shortcuts.js");

function keyEvent(key, modifiers = {}) {
  return {
    key,
    ctrlKey: !!modifiers.ctrlKey,
    metaKey: !!modifiers.metaKey,
    altKey: !!modifiers.altKey,
    shiftKey: !!modifiers.shiftKey,
  };
}

test("BHV-document-viewer-007: cursor status shows 1-based line and column", () => {
  assert.deepEqual(shortcuts.cursorPosition("", 0), { line: 1, column: 1 });
  assert.deepEqual(shortcuts.cursorPosition("abc", 2), { line: 1, column: 3 });
  assert.deepEqual(shortcuts.cursorPosition("ab\ncd", 3), { line: 2, column: 1 });
  assert.deepEqual(shortcuts.cursorPosition("ab\ncd", 5), { line: 2, column: 3 });
  assert.deepEqual(shortcuts.cursorPosition("中文\nab", 3), { line: 2, column: 1 }, "after a newline the column restarts");
  assert.deepEqual(shortcuts.cursorPosition("中文\nab", 4), { line: 2, column: 2 }, "multibyte text before the cursor counts one per character");
  assert.equal(shortcuts.lineCount("a\nb\n"), 3);
  assert.equal(shortcuts.lineCount(""), 1);
});

test("BHV-document-viewer-008: undo and redo use the platform primary modifier", () => {
  assert.equal(shortcuts.historyAction(keyEvent("z", { metaKey: true }), "MacIntel"), "undo");
  assert.equal(shortcuts.historyAction(keyEvent("z", { metaKey: true, shiftKey: true }), "MacIntel"), "redo");
  assert.equal(shortcuts.historyAction(keyEvent("z", { ctrlKey: true }), "Win32"), "undo");
  assert.equal(shortcuts.historyAction(keyEvent("z", { ctrlKey: true, shiftKey: true }), "Win32"), "redo");
  assert.equal(shortcuts.historyAction(keyEvent("y", { ctrlKey: true }), "Win32"), "redo");
  assert.equal(shortcuts.historyAction(keyEvent("y", { metaKey: true }), "MacIntel"), null);
  assert.equal(shortcuts.historyAction(keyEvent("z", { ctrlKey: true }), "MacIntel"), null);
  assert.equal(shortcuts.historyAction(keyEvent("z", { ctrlKey: true, altKey: true }), "Win32"), null);
});

test("BHV-document-viewer-008: undo restores earlier text and selection, redo replays it", () => {
  const h = shortcuts.createUndoHistory({ text: "", start: 0, end: 0 });
  h.commit({ text: "a", start: 1, end: 1 }, { coalesce: false, now: 0 });
  h.commit({ text: "ab", start: 2, end: 2 }, { coalesce: true, now: 100 });
  h.commit({ text: "ab\n", start: 3, end: 3 }, { coalesce: false, now: 200 });
  assert.equal(h.undo().text, "ab");
  assert.equal(h.undo().text, "");
  assert.equal(h.undo(), null);
  assert.equal(h.redo().text, "ab");
  assert.equal(h.redo().text, "ab\n");
  assert.equal(h.redo(), null);
});

test("BHV-document-viewer-008: consecutive typing is one undo step, a new edit clears redo", () => {
  const h = shortcuts.createUndoHistory({ text: "", start: 0, end: 0 });
  h.commit({ text: "h", start: 1, end: 1 }, { coalesce: false, now: 0 });
  h.commit({ text: "he", start: 2, end: 2 }, { coalesce: true, now: 300 });
  h.commit({ text: "hel", start: 3, end: 3 }, { coalesce: true, now: 600 });
  assert.equal(h.undo().text, "", "连续输入合并为一步");
  h.redo();
  h.commit({ text: "hel!", start: 4, end: 4 }, { coalesce: false, now: 900 });
  assert.equal(h.redo(), null, "新的编辑清空重做栈");
});

test("BHV-document-viewer-008: coalescing does not merge across the coalesce window", () => {
  const h = shortcuts.createUndoHistory({ text: "", start: 0, end: 0 });
  h.commit({ text: "x", start: 1, end: 1 }, { coalesce: false, now: 0 });
  h.commit({ text: "xy", start: 2, end: 2 }, { coalesce: true, now: 5000 });
  assert.equal(h.undo().text, "x", "超过合并窗口后开始新的一步");
});

test("BHV-document-viewer-008: selection-only changes do not create undo steps", () => {
  const h = shortcuts.createUndoHistory({ text: "a", start: 0, end: 0 });
  assert.equal(h.commit({ text: "a", start: 1, end: 1 }, { now: 0 }), false);
  assert.equal(h.undo(), null);
});

test("BHV-document-viewer-008: history respects its limit and reset clears it", () => {
  const h = shortcuts.createUndoHistory({ text: "", start: 0, end: 0 }, { limit: 2 });
  h.commit({ text: "1", start: 1, end: 1 }, { now: 0 });
  h.commit({ text: "12", start: 2, end: 2 }, { now: 5000 });
  h.commit({ text: "123", start: 3, end: 3 }, { now: 10000 });
  assert.equal(h.undo().text, "12");
  assert.equal(h.undo().text, "1");
  assert.equal(h.undo(), null);
  h.reset({ text: "z", start: 0, end: 0 });
  assert.equal(h.undo(), null);
});

test("BHV-document-viewer-008: undo restores the selection saved with the earlier text", () => {
  const h = shortcuts.createUndoHistory({ text: "abc", start: 1, end: 2 }, { limit: 10 });
  h.commit({ text: "abcd", start: 4, end: 4 }, { coalesce: false, now: 0 });
  const restored = h.undo();
  assert.deepEqual(restored, { text: "abc", start: 1, end: 2 });
});
