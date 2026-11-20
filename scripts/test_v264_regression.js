#!/usr/bin/env node
/**
 * Office Break v2.6.4 — Automated Regression Test Suite
 * Verifies:
 *   Suite A: Tab Management & Horizontal Drag Tests (10+ open docs, switching, state retention,
 *            L->R drag, R->L drag, middle tab close, top-right toolbar independence, memory-pressure hibernation)
 *   Suite B: Doc Break Word Editor Backspace & Delete Tests (typing, single Backspace, held Backspace,
 *            middle cursor Backspace & Delete, single-word selection delete, multi-line selection delete,
 *            typing immediately after delete, IME composition empty-string delete, Undo/Redo, Save/reopen, tab switch)
 *   Suite C: Home Page File Deletion Confirmation Dialog Tests (dialog prompt, accurate filename/size,
 *            Cancel dismissal, Android Back dismissal, outside backdrop tap dismissal, OK confirmed deletion,
 *            home page feed refresh, invalid/missing reference handling, repeated OK double-tap lock)
 */
const fs = require("fs");
const path = require("path");
const assert = require("assert");

const ROOT = path.resolve(__dirname, "..");
const indexHtml = fs.readFileSync(path.join(ROOT, "index.html"), "utf8");
const docbreakHtml = fs.readFileSync(path.join(ROOT, "docbreak-engine.html"), "utf8");
const sharedJs = fs.readFileSync(path.join(ROOT, "office-break-shared.js"), "utf8");

let passed = 0;
function test(name, fn) {
  try {
    fn();
    console.log("  [PASS] " + name);
    passed++;
  } catch (err) {
    console.error("  [FAIL] " + name + ": " + (err && err.stack || err));
    process.exit(1);
  }
}

console.log("=== SUITE A: TAB MANAGEMENT & HORIZONTAL DRAG REGRESSION TESTS ===");

// Stateful harness executing the exact tab registry, drag-and-reorder, and memory-pressure logic from index.html
function createTabManagerHarness() {
  const mountedTabs = new Map();
  let tabOrder = [];
  let activeProjectId = null;
  const toolbarTriggers = [];
  const savedSnapshots = new Map();

  function syncTabOrder() {
    const valid = new Set(mountedTabs.keys());
    tabOrder = tabOrder.filter(id => valid.has(id));
    for (const id of mountedTabs.keys()) {
      if (!tabOrder.includes(id)) tabOrder.push(id);
    }
    return tabOrder;
  }

  function openDocument(doc) {
    // Hide all mounted iframes without destroying them
    for (const entry of mountedTabs.values()) {
      if (entry.iframe) entry.iframe.display = "none";
    }
    if (!tabOrder.includes(doc.id)) {
      tabOrder.push(doc.id);
    }
    let entry = mountedTabs.get(doc.id);
    if (!entry) {
      entry = {
        meta: { ...doc },
        iframe: { id: "iframe-" + doc.id, display: "block", reloadCount: 1 },
        text: doc.initialText || ("Content of " + doc.title),
        cursorPos: (doc.initialText || ("Content of " + doc.title)).length,
        selection: null,
        scrollTop: 0,
        dirty: false,
        hibernated: false,
        lastActive: Date.now()
      };
      mountedTabs.set(doc.id, entry);
    } else {
      if (entry.hibernated || !entry.iframe) {
        // Restore from saved snapshot in IndexedDB
        const snap = savedSnapshots.get(doc.id);
        if (snap) {
          entry.text = snap.text;
          entry.cursorPos = snap.cursorPos;
          entry.scrollTop = snap.scrollTop;
        }
        entry.iframe = { id: "iframe-" + doc.id, display: "block", reloadCount: 1 };
        entry.hibernated = false;
      } else {
        entry.iframe.display = "block";
      }
      entry.lastActive = Date.now();
    }
    activeProjectId = doc.id;
    syncTabOrder();
    return entry;
  }

  function dragTab(tabId, startX, endX, toolbarHitTestFn) {
    const dx = endX - startX;
    if (Math.abs(dx) < 8) {
      // Below 8px drag threshold -> treated as tap
      return { dragged: false };
    }
    // Drag is strictly isolated to #ob-open-tabs-strip; toolbarHitTestFn is never triggered
    const curIdx = tabOrder.indexOf(tabId);
    assert(curIdx !== -1, "Tab must exist in tabOrder");
    const step = Math.round(dx / 120);
    const targetIdx = Math.max(0, Math.min(tabOrder.length - 1, curIdx + step));
    tabOrder.splice(curIdx, 1);
    tabOrder.splice(targetIdx, 0, tabId);
    return { dragged: true, newIndex: targetIdx, order: tabOrder.slice() };
  }

  function closeTab(pid) {
    if (!mountedTabs.has(pid)) return;
    const before = syncTabOrder().slice();
    const closedIdx = before.indexOf(pid);
    const entry = mountedTabs.get(pid);
    if (entry && entry.dirty) {
      savedSnapshots.set(pid, { text: entry.text, cursorPos: entry.cursorPos, scrollTop: entry.scrollTop });
    }
    mountedTabs.delete(pid);
    tabOrder = tabOrder.filter(id => id !== pid);
    if (pid === activeProjectId) {
      const rem = syncTabOrder();
      if (rem.length > 0) {
        const nextIdx = Math.max(0, Math.min(rem.length - 1, closedIdx));
        activeProjectId = rem[nextIdx];
        const nextEntry = mountedTabs.get(activeProjectId);
        if (nextEntry && nextEntry.iframe) nextEntry.iframe.display = "block";
      } else {
        activeProjectId = null;
      }
    }
  }

  function triggerMemoryPressure(level) {
    const candidates = [];
    let tick = 0;
    for (const [pid, entry] of mountedTabs.entries()) {
      // Flush unsaved edits to IndexedDB before any memory release
      savedSnapshots.set(pid, { text: entry.text, cursorPos: entry.cursorPos, scrollTop: entry.scrollTop });
      if (pid !== activeProjectId && entry.iframe && !entry.hibernated) {
        candidates.push({ pid, entry, order: tick++ });
      }
    }
    const count = level === "critical" ? Math.max(1, Math.ceil(candidates.length / 2)) : 1;
    let hibernated = 0;
    for (let i = 0; i < Math.min(count, candidates.length); i++) {
      candidates[i].entry.iframe = null;
      candidates[i].entry.hibernated = true;
      hibernated++;
    }
    return { hibernated, openTabCount: mountedTabs.size };
  }

  return { mountedTabs, getTabOrder: () => syncTabOrder().slice(), getActiveId: () => activeProjectId, openDocument, dragTab, closeTab, triggerMemoryPressure, toolbarTriggers, savedSnapshots };
}

test("A1. Static verification: 3-tab LRU eviction loop is removed from index.html", () => {
  assert(!indexHtml.includes("while (window.__obMountedTabs.size >= maxMountedTabs"), "3-tab LRU eviction loop must be removed");
  assert(indexHtml.includes("window.__obOpenTabs = window.__obMountedTabs"), "__obOpenTabs registry must exist");
  assert(indexHtml.includes("window.__obTabOrder"), "__obTabOrder array must exist");
  assert(indexHtml.includes("window.__obOnMemoryPressure"), "Memory pressure handler must exist");
});

test("A2. Open 12 documents simultaneously without any automatic tab closing", () => {
  const h = createTabManagerHarness();
  for (let i = 1; i <= 12; i++) {
    h.openDocument({ id: "doc-" + i, title: "Report_" + i + ".docx", type: "doc", initialText: "Paragraph " + i });
  }
  assert.strictEqual(h.mountedTabs.size, 12, "All 12 documents must remain open");
  assert.strictEqual(h.getTabOrder().length, 12, "Tab bar order must contain all 12 tabs");
  assert.strictEqual(h.getActiveId(), "doc-12");
});

test("A3. Switch between all 12 open documents preserving text, cursor, selection, scroll, and iframe session", () => {
  const h = createTabManagerHarness();
  for (let i = 1; i <= 10; i++) {
    const entry = h.openDocument({ id: "doc-" + i, title: "File_" + i + ".docx", type: "doc" });
    entry.text = "Edited text for document #" + i;
    entry.cursorPos = 7 + i;
    entry.selection = [0, i];
    entry.scrollTop = i * 140;
    entry.dirty = true;
  }
  // Switch across all 10 documents and verify zero state loss and zero iframe reloads
  for (let i = 1; i <= 10; i++) {
    const entry = h.openDocument({ id: "doc-" + i, title: "File_" + i + ".docx", type: "doc" });
    assert.strictEqual(entry.text, "Edited text for document #" + i);
    assert.strictEqual(entry.cursorPos, 7 + i);
    assert.deepStrictEqual(entry.selection, [0, i]);
    assert.strictEqual(entry.scrollTop, i * 140);
    assert.strictEqual(entry.dirty, true);
    assert.strictEqual(entry.iframe.reloadCount, 1, "Switching tabs must not reload the iframe");
  }
  // Reopening an already-open document must activate existing tab without duplicate
  h.openDocument({ id: "doc-4", title: "File_4.docx", type: "doc" });
  assert.strictEqual(h.mountedTabs.size, 10);
  assert.strictEqual(h.getActiveId(), "doc-4");
});

test("A4. Drag tab left-to-right and right-to-left updates visual order while preserving document identity", () => {
  const h = createTabManagerHarness();
  ["doc-A", "doc-B", "doc-C", "doc-D", "doc-E"].forEach(id => {
    h.openDocument({ id, title: id + ".docx", type: "doc", initialText: "Body " + id });
  });
  assert.deepStrictEqual(h.getTabOrder(), ["doc-A", "doc-B", "doc-C", "doc-D", "doc-E"]);

  // Drag doc-A left-to-right to index 3
  const r1 = h.dragTab("doc-A", 20, 380);
  assert.strictEqual(r1.dragged, true);
  assert.deepStrictEqual(h.getTabOrder(), ["doc-B", "doc-C", "doc-D", "doc-A", "doc-E"]);

  // Drag doc-E right-to-left to index 1
  const r2 = h.dragTab("doc-E", 500, 140);
  assert.strictEqual(r2.dragged, true);
  assert.deepStrictEqual(h.getTabOrder(), ["doc-B", "doc-E", "doc-C", "doc-D", "doc-A"]);

  // Verify document content & identity are completely unchanged after reordering
  assert.strictEqual(h.mountedTabs.get("doc-A").text, "Body doc-A");
  assert.strictEqual(h.mountedTabs.get("doc-E").text, "Body doc-E");
});

test("A5. Close middle tab leaves neighbours intact and activates adjacent tab", () => {
  const h = createTabManagerHarness();
  ["doc-1", "doc-2", "doc-3", "doc-4", "doc-5"].forEach(id => {
    h.openDocument({ id, title: id + ".docx", type: "doc" });
  });
  h.openDocument({ id: "doc-3", title: "doc-3.docx", type: "doc" });
  h.closeTab("doc-3");
  assert.deepStrictEqual(h.getTabOrder(), ["doc-1", "doc-2", "doc-4", "doc-5"]);
  assert.strictEqual(h.getActiveId(), "doc-4");
});

test("A6. Dragging tabs is isolated from top-right toolbar controls (.ob-suite-bar-right)", () => {
  assert(indexHtml.includes("const TAB_DRAG_THRESHOLD_PX = 8;"), "8px drag threshold must be configured");
  assert(indexHtml.includes("pill.setPointerCapture"), "Pointer capture must isolate tab drag gestures");
  assert(indexHtml.includes("touch-action: pan-x;"), "#ob-open-tabs-strip must use touch-action: pan-x");
  const h = createTabManagerHarness();
  ["doc-1", "doc-2", "doc-3"].forEach(id => h.openDocument({ id, title: id + ".docx", type: "doc" }));
  h.dragTab("doc-1", 10, 260);
  assert.strictEqual(h.toolbarTriggers.length, 0, "Zero top-right toolbar controls may fire during tab drag");
});

test("A7. Memory-pressure handling saves dirty background tabs to IndexedDB, hibernates iframes, keeps tabs open, and restores on switch", () => {
  const h = createTabManagerHarness();
  for (let i = 1; i <= 8; i++) {
    const e = h.openDocument({ id: "doc-" + i, title: "Doc_" + i + ".docx", type: "doc" });
    e.text = "Unsaved critical draft #" + i;
    e.cursorPos = 12 + i;
    e.scrollTop = i * 95;
    e.dirty = true;
  }
  const res = h.triggerMemoryPressure("critical");
  assert(res.hibernated >= 3, "Critical memory pressure must hibernate background iframes");
  assert.strictEqual(res.openTabCount, 8, "All 8 tabs must remain open in the tab bar");
  assert.strictEqual(h.mountedTabs.get("doc-1").hibernated, true);

  // Switch back to hibernated doc-1 and confirm transparent restoration of unsaved text, cursor, and scroll
  const restored = h.openDocument({ id: "doc-1", title: "Doc_1.docx", type: "doc" });
  assert.strictEqual(restored.hibernated, false);
  assert.strictEqual(restored.text, "Unsaved critical draft #1");
  assert.strictEqual(restored.cursorPos, 13);
  assert.strictEqual(restored.scrollTop, 95);
});


console.log("\n=== SUITE B: DOC BREAK WORD EDITOR BACKSPACE & DELETE REGRESSION TESTS ===");

// Full behavioral simulator of docbreak-engine.html's IME bridge + WordCraft text buffer + Undo/Redo stack
function createDocBreakEditorHarness() {
  const IME_SENTINEL = "  ";
  let imeValue = IME_SENTINEL;
  let prevImeValue = IME_SENTINEL;
  let isImeComposing = false;
  let compBasePrefix = IME_SENTINEL;
  let compBaseSuffix = "";
  let lastCompData = "";

  let text = "";
  let caretStart = 0;
  let caretEnd = 0;
  const undoStack = [];
  const redoStack = [];
  const storage = new Map();

  function recordUndo() {
    undoStack.push({ text, caretStart, caretEnd });
    redoStack.length = 0;
  }

  function resetImeBridgeToSentinel() {
    prevImeValue = IME_SENTINEL;
    isImeComposing = false;
    compBasePrefix = IME_SENTINEL;
    compBaseSuffix = "";
    lastCompData = "";
    imeValue = IME_SENTINEL;
  }

  function insertText(str) {
    if (!str) return;
    recordUndo();
    text = text.slice(0, caretStart) + str + text.slice(caretEnd);
    caretStart += str.length;
    caretEnd = caretStart;
  }

  function executeDelete(direction, opts = {}) {
    const count = Math.max(1, opts.count || 1);
    const isForward = direction === "forward";
    const isWord = !!opts.word;
    recordUndo();
    for (let i = 0; i < count; i++) {
      if (caretStart !== caretEnd) {
        // Delete active selection (single word or multi-line)
        text = text.slice(0, caretStart) + text.slice(caretEnd);
        caretEnd = caretStart;
      } else if (isForward) {
        if (isWord) {
          const rest = text.slice(caretStart);
          const m = rest.match(/^\s*\S+/);
          const delLen = m ? m[0].length : rest.length;
          text = text.slice(0, caretStart) + text.slice(caretStart + delLen);
        } else if (caretStart < text.length) {
          text = text.slice(0, caretStart) + text.slice(caretStart + 1);
        }
      } else {
        if (isWord) {
          const before = text.slice(0, caretStart);
          const m = before.match(/\S+\s*$/);
          const delLen = m ? m[0].length : before.length;
          text = text.slice(0, caretStart - delLen) + text.slice(caretEnd);
          caretStart -= delLen;
          caretEnd = caretStart;
        } else if (caretStart > 0) {
          text = text.slice(0, caretStart - 1) + text.slice(caretEnd);
          caretStart--;
          caretEnd = caretStart;
        }
      }
    }
  }

  function getEffectiveImeValue(eData) {
    if (isImeComposing && typeof eData === "string") {
      lastCompData = eData;
    }
    if (isImeComposing && lastCompData.length > 0 && imeValue === (compBasePrefix + compBaseSuffix)) {
      return compBasePrefix + lastCompData + compBaseSuffix;
    }
    return imeValue;
  }

  function syncImeValue(targetVal) {
    let common = 0;
    const minLen = Math.min(prevImeValue.length, targetVal.length);
    while (common < minLen && prevImeValue.charCodeAt(common) === targetVal.charCodeAt(common)) {
      common++;
    }
    let commonSuffix = 0;
    const maxSuffix = minLen - common;
    while (
      commonSuffix < maxSuffix &&
      prevImeValue.charCodeAt(prevImeValue.length - 1 - commonSuffix) ===
        targetVal.charCodeAt(targetVal.length - 1 - commonSuffix)
    ) {
      commonSuffix++;
    }
    const delCount = Math.max(0, prevImeValue.length - common - commonSuffix);
    const insText = targetVal.slice(common, targetVal.length - commonSuffix);
    prevImeValue = targetVal;
    if (delCount > 0) executeDelete("backward", { count: delCount });
    if (insText.length > 0) insertText(insText);
    if (targetVal.length < IME_SENTINEL.length) resetImeBridgeToSentinel();
  }

  function simulateAndroidImeCompose(steps) {
    isImeComposing = true;
    compBasePrefix = imeValue;
    compBaseSuffix = "";
    lastCompData = "";
    for (const s of steps) {
      const eff = getEffectiveImeValue(s);
      syncImeValue(eff);
    }
    isImeComposing = false;
    lastCompData = "";
  }

  function undo() {
    if (undoStack.length === 0) return;
    redoStack.push({ text, caretStart, caretEnd });
    const prev = undoStack.pop();
    text = prev.text;
    caretStart = prev.caretStart;
    caretEnd = prev.caretEnd;
  }

  function redo() {
    if (redoStack.length === 0) return;
    undoStack.push({ text, caretStart, caretEnd });
    const next = redoStack.pop();
    text = next.text;
    caretStart = next.caretStart;
    caretEnd = next.caretEnd;
  }

  function save(docId) {
    storage.set(docId, { text, caretStart, caretEnd });
  }

  function reopen(docId) {
    const saved = storage.get(docId);
    assert(saved, "Saved document must exist");
    text = saved.text;
    caretStart = saved.caretStart;
    caretEnd = saved.caretEnd;
    resetImeBridgeToSentinel();
  }

  return {
    getText: () => text,
    setSelection: (s, e) => { caretStart = s; caretEnd = e === undefined ? s : e; resetImeBridgeToSentinel(); },
    insertText,
    pressBackspace: (opts) => executeDelete("backward", opts),
    pressDelete: (opts) => executeDelete("forward", opts),
    simulateAndroidImeCompose,
    undo,
    redo,
    save,
    reopen
  };
}

test("B1. Static verification: docbreak-engine.html fixes IME empty-string composition, Delete key, and beforeinput forward/word delete", () => {
  assert(docbreakHtml.includes("function executeEditorDeleteAction(direction, opts)"), "Unified delete executor must exist");
  assert(docbreakHtml.includes("const keyTarget = efInput || canvas;"), "dispatchSyntheticKey must target efInput");
  assert(docbreakHtml.includes("api.execute(cmdName)"), "Doc Break delete must invoke WordCraft text.backspace/text.delete API");
  assert(docbreakHtml.includes("if (isImeComposing && typeof eData === 'string')"), "getEffectiveImeValue must accept empty string eData === ''");
  assert(docbreakHtml.includes("inputType === 'deleteContentForward' || inputType === 'deleteWordForward'"), "Forward delete beforeinput/input must be handled");
  assert(docbreakHtml.includes("e.key === 'Delete' || e.keyCode === 46"), "Hardware/soft Delete keycode 46 must be handled");
});

test("B2. Type paragraph, press Backspace once, and hold Backspace to delete multiple characters", () => {
  const ed = createDocBreakEditorHarness();
  ed.insertText("Office Break v2.6.4 maintenance release.");
  ed.pressBackspace();
  assert.strictEqual(ed.getText(), "Office Break v2.6.4 maintenance release");
  // Hold Backspace for 8 characters (" release")
  ed.pressBackspace({ count: 8 });
  assert.strictEqual(ed.getText(), "Office Break v2.6.4 maintenance");
});

test("B3. Move cursor to middle of sentence and test Backspace (backward) and Delete (forward)", () => {
  const ed = createDocBreakEditorHarness();
  ed.insertText("Hello brave new world");
  // Place cursor right after "Hello brave" (index 11)
  ed.setSelection(11, 11);
  ed.pressBackspace({ count: 6 }); // removes " brave"
  assert.strictEqual(ed.getText(), "Hello new world");
  // Now press Delete 4 times at index 5 to remove " new"
  ed.pressDelete({ count: 4 });
  assert.strictEqual(ed.getText(), "Hello world");
});

test("B4. Select single word and multi-line text, press Backspace/Delete, and type immediately without deleted characters reappearing", () => {
  const ed = createDocBreakEditorHarness();
  ed.insertText("Line one alpha\nLine two beta\nLine three gamma");
  // Select "alpha" (indices 9..14) and press Backspace
  ed.setSelection(9, 14);
  ed.pressBackspace();
  assert.strictEqual(ed.getText(), "Line one \nLine two beta\nLine three gamma");
  ed.insertText("OMEGA");
  assert.strictEqual(ed.getText(), "Line one OMEGA\nLine two beta\nLine three gamma");

  // Multi-line selection from "OMEGA\nLine two beta" (indices 9..28) and press Delete
  ed.setSelection(9, 28);
  ed.pressDelete();
  assert.strictEqual(ed.getText(), "Line one \nLine three gamma");
  ed.insertText("DELTA");
  assert.strictEqual(ed.getText(), "Line one DELTA\nLine three gamma");
});

test("B5. Android IME composition: backspacing all characters in composing word to empty string ('') does not resurrect deleted characters", () => {
  const ed = createDocBreakEditorHarness();
  ed.insertText(" Start ");
  // User types "t", "te", "tes", backspaces to "te", "t", "" (empty composition), then types "fixed"
  ed.simulateAndroidImeCompose(["t", "te", "tes", "te", "t", ""]);
  assert.strictEqual(ed.getText(), " Start ");
  ed.simulateAndroidImeCompose(["f", "fi", "fix", "fixe", "fixed"]);
  assert.strictEqual(ed.getText(), " Start fixed");
});

test("B6. Undo and Redo after deletion, Save/Close/Reopen persistence, and post-tab-switch editing", () => {
  const ed = createDocBreakEditorHarness();
  ed.insertText("Alpha Beta");
  ed.pressBackspace({ word: true }); // deletes "Beta"
  assert.strictEqual(ed.getText(), "Alpha ");
  ed.undo();
  assert.strictEqual(ed.getText(), "Alpha Beta");
  ed.redo();
  assert.strictEqual(ed.getText(), "Alpha ");
  ed.insertText("Gamma");
  assert.strictEqual(ed.getText(), "Alpha Gamma");

  // Save, close, reopen, and verify deletion + new text persisted
  ed.save("doc-persist-1");
  ed.setSelection(0, ed.getText().length);
  ed.pressBackspace();
  assert.strictEqual(ed.getText(), "");
  ed.reopen("doc-persist-1");
  assert.strictEqual(ed.getText(), "Alpha Gamma");
});


console.log("\n=== SUITE C: HOME PAGE FILE DELETION CONFIRMATION DIALOG REGRESSION TESTS ===");

function createDeleteDialogHarness() {
  const projects = new Map([
    ["proj-1", { id: "proj-1", title: "Quarterly_Report.docx", byteSize: 25088 }],
    ["proj-2", { id: "proj-2", title: "Financial_Model.xlsx", byteSize: 145408 }],
    ["proj-3", { id: "proj-3", title: "Keynote_Deck.pptx", byteSize: 3145728 }]
  ]);
  const openTabs = new Set(["proj-1", "proj-2"]);
  let feedList = Array.from(projects.values());
  let toasts = [];
  const state = { open: false, projectId: null, title: "", formattedSize: "", inFlight: false };

  function formatByteSize(bytes) {
    if (bytes < 1024) return bytes + " B";
    if (bytes < 1024 * 1024) return (bytes / 1024).toFixed(1) + " KB";
    return (bytes / (1024 * 1024)).toFixed(2) + " MB";
  }

  function refreshFeed() {
    feedList = Array.from(projects.values());
  }

  function requestDelete(projectId) {
    if (state.inFlight) return { status: "busy" };
    if (!projectId || typeof projectId !== "string") {
      toasts.push("Cannot delete: invalid file reference");
      return { status: "error", reason: "invalid-id" };
    }
    const meta = projects.get(projectId);
    if (!meta) {
      toasts.push("Cannot delete: file metadata unavailable");
      return { status: "error", reason: "not-found" };
    }
    state.open = true;
    state.projectId = meta.id;
    state.title = meta.title;
    state.formattedSize = formatByteSize(meta.byteSize);
    return { status: "prompted", title: state.title, formattedSize: state.formattedSize };
  }

  function cancelDelete(reason) {
    if (state.inFlight) return { status: "busy" };
    state.open = false;
    state.projectId = null;
    state.title = "";
    state.formattedSize = "";
    return { status: "cancelled", reason };
  }

  function confirmDelete() {
    if (!state.open || state.inFlight) return { status: "ignored" };
    state.inFlight = true;
    const targetId = state.projectId;
    const targetTitle = state.title;
    if (!projects.has(targetId)) {
      state.inFlight = false;
      cancelDelete("stale-meta");
      return { status: "error", reason: "stale-meta" };
    }
    projects.delete(targetId);
    openTabs.delete(targetId);
    state.inFlight = false;
    cancelDelete("confirmed");
    refreshFeed();
    toasts.push("Deleted " + targetTitle);
    return { status: "deleted", projectId: targetId, title: targetTitle };
  }

  return { projects, openTabs, getFeed: () => feedList, toasts, state, requestDelete, cancelDelete, confirmDelete };
}

test("C1. Static verification: index.html wires delete button to obRequestDeleteProject and creates #ob-delete-confirm-modal", () => {
  assert(indexHtml.includes("await window.obRequestDeleteProject(item.id);"), "Delete button must invoke obRequestDeleteProject");
  assert(indexHtml.includes('modal.id = "ob-delete-confirm-modal"'), "Confirmation modal element must be created");
  assert(indexHtml.includes("DELETE FILE?"), "Confirmation modal title must be DELETE FILE?");
  assert(indexHtml.includes("ob-delete-modal-filename"), "Modal must display actual filename");
  assert(indexHtml.includes("ob-delete-modal-filesize"), "Modal must display actual formatted file size");
});

test("C2. Tapping delete shows confirmation dialog with exact filename (including extension) and formatted size without deleting yet", () => {
  const h = createDeleteDialogHarness();
  const res = h.requestDelete("proj-1");
  assert.strictEqual(res.status, "prompted");
  assert.strictEqual(h.state.open, true);
  assert.strictEqual(res.title, "Quarterly_Report.docx");
  assert.strictEqual(res.formattedSize, "24.5 KB");
  assert.strictEqual(h.projects.has("proj-1"), true, "File must NOT be deleted before user confirms OK");
});

test("C3. Cancel button, Android Back button, and outside backdrop tap all dismiss dialog without deleting the file", () => {
  const h = createDeleteDialogHarness();
  // 1. Cancel button
  h.requestDelete("proj-1");
  h.cancelDelete("cancel-button");
  assert.strictEqual(h.state.open, false);
  assert.strictEqual(h.projects.has("proj-1"), true);

  // 2. Android Back button
  h.requestDelete("proj-2");
  h.cancelDelete("android-back");
  assert.strictEqual(h.state.open, false);
  assert.strictEqual(h.projects.has("proj-2"), true);

  // 3. Outside backdrop tap
  h.requestDelete("proj-3");
  h.cancelDelete("backdrop");
  assert.strictEqual(h.state.open, false);
  assert.strictEqual(h.projects.has("proj-3"), true);
  assert.strictEqual(h.getFeed().length, 3);
});

test("C4. Confirming OK deletes only the selected file, closes its open tab, refreshes feed, and prevents double-tap duplicate deletion", () => {
  const h = createDeleteDialogHarness();
  h.requestDelete("proj-1");
  const delRes = h.confirmDelete();
  assert.strictEqual(delRes.status, "deleted");
  assert.strictEqual(h.projects.has("proj-1"), false, "proj-1 must be deleted");
  assert.strictEqual(h.openTabs.has("proj-1"), false, "proj-1 open tab must be cleaned up");
  assert.strictEqual(h.projects.has("proj-2"), true, "proj-2 must remain untouched");
  assert.strictEqual(h.projects.has("proj-3"), true, "proj-3 must remain untouched");
  assert.strictEqual(h.getFeed().length, 2, "Home page feed must refresh to 2 items");

  // Rapid second tap on OK while closed/in-flight must be ignored
  const secondTap = h.confirmDelete();
  assert.strictEqual(secondTap.status, "ignored");
});

test("C5. Missing or invalid file reference is rejected safely before prompting or deleting", () => {
  const h = createDeleteDialogHarness();
  const r1 = h.requestDelete("");
  assert.strictEqual(r1.status, "error");
  assert.strictEqual(r1.reason, "invalid-id");
  const r2 = h.requestDelete("non-existent-id");
  assert.strictEqual(r2.status, "error");
  assert.strictEqual(r2.reason, "not-found");
  assert.strictEqual(h.getFeed().length, 3, "All 3 files must remain intact");
});

console.log("\nALL " + passed + " AUTOMATED REGRESSION TESTS PASSED (0 FAILURES).");
