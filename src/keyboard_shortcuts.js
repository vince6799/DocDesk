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

  function pasteIntoEditor(event, editor, onInput) {
    const clipboard = event.clipboardData;
    if (!editor || !clipboard || typeof clipboard.getData !== "function") return false;
    if (clipboard.types && !Array.from(clipboard.types).some((type) => type.toLowerCase() === "text/plain")) return false;
    const text = clipboard.getData("text/plain");
    if (text == null) return false;
    const start = Math.min(editor.selectionStart, editor.selectionEnd);
    const end = Math.max(editor.selectionStart, editor.selectionEnd);
    event.preventDefault();
    editor.setRangeText(text, start, end, "end");
    if (typeof onInput === "function") onInput();
    return true;
  }

  function selectAllEditor(event, platform, editor) {
    if (actionFor(event, platform) !== "selectAll" || !editor || typeof editor.select !== "function") return false;
    event.preventDefault();
    editor.select();
    return true;
  }


  function historyAction(event, platform) {
    const mac = /Mac/i.test(platform || "");
    const primary = mac ? (event.metaKey && !event.ctrlKey) : (event.ctrlKey && !event.metaKey);
    if (!primary || event.altKey) return null;
    const key = String(event.key || "").toLowerCase();
    if (key === "z") return event.shiftKey ? "redo" : "undo";
    if (key === "y" && !mac && !event.shiftKey) return "redo";
    return null;
  }

  // 行号复选框：标记语言与纯文本默认不显示行号，其余（代码文件）默认显示
  const NON_CODE_EXTENSIONS = new Set(["md", "markdown", "htm", "html", "xml", "txt", "text", "log", "csv", "tsv"]);

  function lineNumbersByDefault(extension) {
    return !NON_CODE_EXTENSIONS.has(String(extension || "").toLowerCase());
  }

  // 按文件记忆行号状态，只在内存中保存：同一次运行内有效，重启后回到默认值（ADR-document-viewer-00004）
  function createLineNumberMemory() {
    const states = new Map();
    return {
      get(path, extension) {
        return states.has(path) ? states.get(path) : lineNumbersByDefault(extension);
      },
      set(path, on) {
        states.set(path, !!on);
      },
    };
  }

  // 扩展名到 highlight.js 语言名的映射；没有对应语言的扩展名返回 null（按纯文本显示）
  const HLJS_LANGUAGE = {
    py: "python", js: "javascript", mjs: "javascript", cjs: "javascript", jsx: "javascript",
    ts: "typescript", tsx: "typescript", rs: "rust", go: "go", java: "java",
    c: "c", h: "c", cc: "cpp", cpp: "cpp", hpp: "cpp", cs: "csharp",
    m: "objectivec", mm: "objectivec", swift: "swift", kt: "kotlin", php: "php", rb: "ruby",
    sql: "sql", sh: "bash", bash: "bash", xml: "xml", html: "xml", htm: "xml", css: "css",
    json: "json", yaml: "yaml", yml: "yaml", ini: "ini", cfg: "ini", conf: "ini", toml: "ini",
    md: "markdown", markdown: "markdown",
  };

  // 返回 highlight.js 的语言名：少数扩展名需要显式映射，其余直接交给 highlight.js 按名称或别名解析
  // （调用方用 hljs.getLanguage 判断是否支持，不支持时按纯文本显示）
  function languageFor(extension) {
    const ext = String(extension || "").toLowerCase();
    return Object.prototype.hasOwnProperty.call(HLJS_LANGUAGE, ext) ? HLJS_LANGUAGE[ext] : ext;
  }

  // 把 highlight.js 输出的 HTML 按换行拆成多行，每行都闭合并重新打开未结束的 span，
  // 这样每一行都是独立且结构完整的 HTML（行号可以逐行放置）。
  function splitHighlightedHtml(html) {
    const lines = [];
    const open = [];
    const tokens = String(html || "").match(/<span[^>]*>|<\/span>|[^<]+|</g) || [];
    let line = "";
    for (const token of tokens) {
      if (token.startsWith("<span")) {
        open.push(token);
        line += token;
      } else if (token === "</span>") {
        open.pop();
        line += token;
      } else {
        token.split("\n").forEach((part, index) => {
          if (index > 0) {
            lines.push(line + "</span>".repeat(open.length));
            line = open.join("");
          }
          line += part;
        });
      }
    }
    lines.push(line + "</span>".repeat(open.length));
    return lines;
  }

  // 编辑历史：记录已提交的文本与选区。连续输入（insertText）在 coalesceMs 内合并为一步。
  function createUndoHistory(initial, options) {
    const limit = (options && options.limit) || 200;
    const coalesceMs = options && typeof options.coalesceMs === "number" ? options.coalesceMs : 1000;
    const undoStack = [];
    const redoStack = [];
    let current = { ...initial };
    let lastCommit = -Infinity;
    return {
      current: () => ({ ...current }),
      commit(next, opts) {
        const now = opts && typeof opts.now === "number" ? opts.now : Date.now();
        if (next.text === current.text) {
          current = { ...next };
          return false;
        }
        const coalesce = !!(opts && opts.coalesce) && now - lastCommit < coalesceMs && undoStack.length > 0;
        if (!coalesce) {
          undoStack.push(current);
          if (undoStack.length > limit) undoStack.shift();
        }
        redoStack.length = 0;
        current = { ...next };
        lastCommit = now;
        return true;
      },
      undo() {
        if (!undoStack.length) return null;
        redoStack.push(current);
        current = undoStack.pop();
        lastCommit = -Infinity;
        return { ...current };
      },
      redo() {
        if (!redoStack.length) return null;
        undoStack.push(current);
        current = redoStack.pop();
        lastCommit = -Infinity;
        return { ...current };
      },
      reset(next) {
        current = { ...next };
        undoStack.length = 0;
        redoStack.length = 0;
        lastCommit = -Infinity;
      },
    };
  }

  // 光标位置（从 1 开始），列按 UTF-16 代码单元计数，与 textarea 的 selectionStart 一致。
  function cursorPosition(text, offset) {
    const before = String(text || "").slice(0, Math.max(0, offset || 0));
    const parts = before.split("\n");
    return { line: parts.length, column: parts[parts.length - 1].length + 1 };
  }

  function lineCount(text) {
    return String(text || "").split("\n").length;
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

  return { actionFor, copySelection, selectAllPreview, copyEditorSelection, pasteIntoEditor, selectAllEditor, historyAction, createUndoHistory, cursorPosition, lineCount, languageFor, splitHighlightedHtml, lineNumbersByDefault, createLineNumberMemory, htmlPreviewRelay };
});
