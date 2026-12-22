(function (root, factory) {
  const shortcuts = factory(root.DocDeskKeyboardShortcuts);
  root.DocDeskEditorShortcuts = shortcuts;
  if (typeof module === "object" && module.exports) module.exports = shortcuts;
})(globalThis, function (keyboardShortcuts) {
  "use strict";

  function replaceEditorSelection(editor, text, onInput) {
    if (!editor || typeof editor.setRangeText !== "function") return false;
    const start = Math.min(editor.selectionStart, editor.selectionEnd);
    const end = Math.max(editor.selectionStart, editor.selectionEnd);
    editor.setRangeText(text, start, end, "end");
    if (typeof onInput === "function") onInput();
    return true;
  }

  function handleEditorClipboardShortcut(event, platform, editor, clipboard, onInput) {
    const action = keyboardShortcuts.actionFor(event, platform);

    if (action === "copy") {
      if (!editor || typeof editor.selectionStart !== "number" || typeof editor.selectionEnd !== "number") return false;
      const start = Math.min(editor.selectionStart, editor.selectionEnd);
      const end = Math.max(editor.selectionStart, editor.selectionEnd);
      const text = editor.value.slice(start, end);
      if (!text || !clipboard || typeof clipboard.writeText !== "function") return false;
      event.preventDefault();
      try {
        const pending = clipboard.writeText(text);
        if (pending && typeof pending.catch === "function") pending.catch(() => {});
      } catch {
        // The clipboard writer may provide its own fallback.
      }
      return true;
    }

    if (action === "paste") {
      if (!clipboard) return false;
      if (typeof clipboard.fallbackPaste === "function") {
        let pasted = false;
        try {
          pasted = clipboard.fallbackPaste();
        } catch {
          // Continue to the asynchronous clipboard API when native paste is unavailable.
        }
        if (pasted) {
          event.preventDefault();
          return true;
        }
      }
      if (typeof clipboard.readText !== "function") return false;

      let pending;
      try {
        pending = clipboard.readText();
      } catch {
        return false;
      }
      if (pending == null) return false;
      event.preventDefault();
      Promise.resolve(pending).then((text) => {
        if (typeof text === "string") replaceEditorSelection(editor, text, onInput);
      }).catch(() => {
        if (typeof clipboard.fallbackPaste === "function") clipboard.fallbackPaste();
      });
      return true;
    }

    return false;
  }

  return { handleEditorClipboardShortcut };
});
