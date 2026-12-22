(function (root, factory) {
  const shortcuts = factory();
  root.DocDeskKeyboardShortcuts = shortcuts;
  if (typeof module === "object" && module.exports) module.exports = shortcuts;
})(globalThis, function () {
  "use strict";

  function actionFor(event, platform) {
    const mac = /Mac/i.test(platform || "");
    if (mac ? (!event.metaKey || event.ctrlKey) : (!event.ctrlKey || event.metaKey)) return null;
    if (event.altKey || event.shiftKey) return null;
    switch (String(event.key || "").toLowerCase()) {
      case "a": return "selectAll";
      case "c": return "copy";
      case "v": return "paste";
      default: return null;
    }
  }

  function copySelection(event, text) {
    if (!text || !event.clipboardData || typeof event.clipboardData.setData !== "function") return false;
    event.clipboardData.setData("text/plain", text);
    event.preventDefault();
    return true;
  }

  function selectAllPreview(event, platform, root, doc) {
    if (actionFor(event, platform) !== "selectAll" || !root || !doc) return false;
    const selection = doc.getSelection && doc.getSelection();
    const range = doc.createRange && doc.createRange();
    if (!selection || !range) return false;
    range.selectNodeContents(root);
    selection.removeAllRanges();
    selection.addRange(range);
    event.preventDefault();
    return true;
  }

  function copyEditorSelection(event, editor) {
    if (!editor || typeof editor.selectionStart !== "number" || typeof editor.selectionEnd !== "number") return false;
    const start = Math.min(editor.selectionStart, editor.selectionEnd);
    const end = Math.max(editor.selectionStart, editor.selectionEnd);
    if (start === end) return false;
    return copySelection(event, editor.value.slice(start, end));
  }

  function replaceEditorSelection(editor, text, onInput) {
    if (!editor || typeof editor.setRangeText !== "function") return false;
    const start = Math.min(editor.selectionStart, editor.selectionEnd);
    const end = Math.max(editor.selectionStart, editor.selectionEnd);
    editor.setRangeText(text, start, end, "end");
    if (typeof onInput === "function") onInput();
    return true;
  }

  function pasteIntoEditor(event, editor, onInput) {
    const clipboard = event.clipboardData;
    if (!editor || !clipboard || typeof clipboard.getData !== "function") return false;
    if (clipboard.types && !Array.from(clipboard.types).some((type) => type.toLowerCase() === "text/plain")) return false;
    const text = clipboard.getData("text/plain");
    if (text == null) return false;
    event.preventDefault();
    return replaceEditorSelection(editor, text, onInput);
  }

  function selectAllEditor(event, platform, editor) {
    if (actionFor(event, platform) !== "selectAll" || !editor || typeof editor.select !== "function") return false;
    event.preventDefault();
    editor.select();
    return true;
  }

  function handleEditorShortcut(event, platform, editor, clipboard, onInput) {
    const action = actionFor(event, platform);
    if (action === "selectAll") return selectAllEditor(event, platform, editor);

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
        // The caller's clipboard writer may have its own fallback.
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

  function htmlPreviewRelay() {
    return `(function(){
      function post(message){try{parent.postMessage(Object.assign({__docReader:true},message),"*")}catch(e){}}
      function primary(event){var mac=/Mac/i.test(navigator.platform||navigator.userAgent);return mac?event.metaKey&&!event.ctrlKey:event.ctrlKey&&!event.metaKey}
      document.addEventListener("copy",function(event){var selection=window.getSelection(),text=selection&&selection.toString();if(text&&event.clipboardData){event.clipboardData.setData("text/plain",text);event.preventDefault()}});
      document.addEventListener("keydown",function(event){
        if(event.key==="Escape")post({type:"esc"});
        if(primary(event)&&!event.altKey&&!event.shiftKey&&event.key.toLowerCase()==="a"){
          var target=event.target;
          if(target&&(target.isContentEditable||/^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)))return;
          var selection=window.getSelection(),range=document.createRange();
          if(!selection||!range||!document.body)return;
          event.preventDefault();range.selectNodeContents(document.body);selection.removeAllRanges();selection.addRange(range)
        }
      });
      document.addEventListener("mousemove",function(event){post({type:"move",y:event.clientY})});
    })();`;
  }

  return { actionFor, copySelection, selectAllPreview, copyEditorSelection, pasteIntoEditor, selectAllEditor, handleEditorShortcut, htmlPreviewRelay };
});
