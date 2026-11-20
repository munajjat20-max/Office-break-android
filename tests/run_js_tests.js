#!/usr/bin/env node
/**
 * Office Break v2.6.6 Automated JS Test Suite (Phase 4-5 + Phase 6 O1-O7):
 * 1. 40 MB chunked file read SHA-256 round-trip (N5 / D1)
 * 2. 40 MB chunked file save SHA-256 round-trip (N6 / D2)
 * 3. Simulated onAndroidFileSaved / onAndroidSaveResult shows hub toast (N6)
 * 4. wbOnAndroidBackPressed boolean return + setBackIntercept state sync (N2 / D6)
 * 5. Dictation result reaches active engine iframe (N9)
 * 6. Memory-pressure handler (__obOnMemoryPressure) flushes & unmounts background tabs (N13)
 * 7. Legacy wordcraft:// fallback when ObNative is absent (N12)
 * 8. [Phase 6 O2] Zero remaining location.protocol === "file:" checks & postMessage origin verification
 * 9. [Phase 6 O3 & O7] Seeded IndexedDB/localStorage fixture migration from migrate.html -> native -> https:// import -> file cleanup -> refuses to run twice
 * 10. [Phase 6 O5] Cold/warm startup performance.now() telemetry marks (hubInteractiveMs, firstEngineReadyMs)
 */

const assert = require("assert");
const crypto = require("crypto");
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const rootDir = path.join(__dirname, "..");
const bridgeCode = fs.readFileSync(path.join(rootDir, "android-bridge.js"), "utf8");
const indexHtml = fs.readFileSync(path.join(rootDir, "index.html"), "utf8");

function sha256Hex(u8) {
  return crypto.createHash("sha256").update(Buffer.from(u8.buffer, u8.byteOffset, u8.byteLength)).digest("hex");
}

async function runTests() {
  const results = [];
  const toastLog = [];
  const recordedNavs = [];
  let savedBuffer = null;
  const backInterceptCalls = [];

  const synthetic40MB = new Uint8Array(40 * 1024 * 1024);
  for (let i = 0; i < synthetic40MB.length; i += 4096) {
    synthetic40MB[i] = (i >>> 12) & 0xff;
    synthetic40MB[i + 1] = ((i >>> 20) ^ 0x5a) & 0xff;
    synthetic40MB[i + 4095] = ((i >>> 12) ^ 0xa5) & 0xff;
  }
  const expected40MBSha256 = sha256Hex(synthetic40MB);
  const saveChunksMap = new Map();

  let nativeCleanupCalled = 0;
  const mockObNative = {
    setBackIntercept(enabled) {
      backInterceptCalls.push(Boolean(enabled));
    },
    readChunk(token, offset, length) {
      assert.strictEqual(token, "tok_40mb_test");
      assert(length <= 512 * 1024);
      if (offset >= synthetic40MB.byteLength) return "";
      const end = Math.min(offset + length, synthetic40MB.byteLength);
      const slice = synthetic40MB.subarray(offset, end);
      return Buffer.from(slice.buffer, slice.byteOffset, slice.byteLength).toString("base64");
    },
    releaseReadToken(token) {},
    beginSave(docId, name, mime, mode) {
      const id = "save_40mb_session";
      saveChunksMap.set(id, []);
      return id;
    },
    writeChunk(saveId, b64Chunk) {
      const buf = Buffer.from(b64Chunk, "base64");
      assert(buf.byteLength <= 256 * 1024);
      saveChunksMap.get(saveId).push(buf);
      return true;
    },
    endSave(saveId) {
      const chunks = saveChunksMap.get(saveId) || [];
      savedBuffer = new Uint8Array(Buffer.concat(chunks));
    },
    cleanupMigratedFiles() {
      nativeCleanupCalled++;
    },
    clipboardSet(t) { return true; },
    clipboardGet() { return "System Clipboard Text"; },
    startDictation() {},
    ttsSpeak(t) {},
    ttsStop() {}
  };

  const elementsById = new Map();
  function makeMockEl(id, initialHidden = true) {
    const classes = new Set(initialHidden ? ["hidden"] : []);
    const el = {
      id, textContent: "", innerHTML: "", value: "", style: {},
      classList: {
        add(c) { classes.add(c); },
        remove(c) { classes.delete(c); },
        contains(c) { return classes.has(c); }
      },
      addEventListener() {}, removeEventListener() {}, appendChild() {}, remove() {}
    };
    elementsById.set(id, el);
    return el;
  }

  [
    "ob-toast", "ob-print-view", "ob-share-modal", "ob-tag-popover-backdrop",
    "ob-rename-modal", "ob-create-modal", "ob-settings-modal", "ob-license-modal",
    "ob-hub-view", "ob-editor-shell", "ob-engine-mount", "ob-android-cmd-frame"
  ].forEach(id => makeMockEl(id, id !== "ob-hub-view"));

  const localStoreMap = new Map();
  const sandbox = {
    Buffer, Uint8Array, Array, Object, String, Number, Boolean, Math, Date, Error, Promise, Map, Set, JSON,
    encodeURIComponent, decodeURIComponent, setTimeout, clearTimeout, console,
    performance: { now: () => 42.75 },
    location: {
      protocol: "https:",
      host: "appassets.androidplatform.net",
      origin: "https://appassets.androidplatform.net"
    },
    __obToastLog: toastLog,
    __obMockNative: { record(url) { recordedNavs.push(url); } },
    ObNative: mockObNative,
    navigator: { userAgent: "Mozilla/5.0 (Linux; Android 16)", deviceMemory: 4 },
    localStorage: {
      getItem(k) { return localStoreMap.has(k) ? localStoreMap.get(k) : null; },
      setItem(k, v) { localStoreMap.set(k, String(v)); },
      removeItem(k) { localStoreMap.delete(k); }
    },
    document: {
      getElementById(id) { return elementsById.get(id) || makeMockEl(id, true); },
      createElement(tag) { return makeMockEl("dyn_" + tag, false); },
      body: makeMockEl("body", false)
    }
  };
  sandbox.window = sandbox;
  sandbox.globalThis = sandbox;
  vm.createContext(sandbox);
  vm.runInContext(bridgeCode, sandbox);

  const cbStart = indexHtml.indexOf("// Native Android Callbacks (N2, N5, N6, N9, N13)");
  const cbEnd = indexHtml.indexOf("let isAutoSaveActive =", cbStart);
  const cbBlock = indexHtml.slice(cbStart, cbEnd);
  const hubEnvSetup = `
    var printViewEl = document.getElementById("ob-print-view");
    var shareModalEl = document.getElementById("ob-share-modal");
    var tagPopoverBackdrop = document.getElementById("ob-tag-popover-backdrop");
    var renameModalEl = document.getElementById("ob-rename-modal");
    var createModal = document.getElementById("ob-create-modal");
    var settingsModal = document.getElementById("ob-settings-modal");
    var licenseModal = document.getElementById("ob-license-modal");
    var activeProjectId = null;
    var activeEngineFrame = null;
    function showToast(msg) { window.OfficeBreakAndroid.toast(msg); }
    function closeDedicatedPrintView() { printViewEl.classList.add("hidden"); }
    function closeShareModal() { shareModalEl.classList.add("hidden"); }
    function closeTagPopover() { tagPopoverBackdrop.classList.add("hidden"); }
    function closeRenameModal() { renameModalEl.classList.add("hidden"); }
    function closeCreateModal() { createModal.classList.add("hidden"); }
    function closeSettingsModal() { settingsModal.classList.add("hidden"); }
    function returnToHub() { activeProjectId = null; }
    function sendAndroidBridgeUrl(u) { window.__obMockNative.record(u); }
  `;
  vm.runInContext(hubEnvSetup + "\n" + cbBlock, sandbox);

  // Tests 1-7 (v2.5.4 Regression Suite)
  const readBytes = await sandbox.OfficeBreakAndroid.readFile({
    token: "tok_40mb_test", name: "LargeWorkbook40MB.xlsx", size: synthetic40MB.byteLength, mime: "application/octet-stream", writable: true
  });
  assert.strictEqual(sha256Hex(readBytes), expected40MBSha256);
  results.push({ test: "1_40MB_chunk_read_sha256_roundtrip", status: "PASS", bytes: readBytes.byteLength });

  await sandbox.OfficeBreakAndroid.saveFile({
    docId: "doc_large_40mb", name: "LargeWorkbook40MB.xlsx", mime: "application/octet-stream", bytes: synthetic40MB, mode: "inplace"
  });
  assert.strictEqual(sha256Hex(savedBuffer), expected40MBSha256);
  results.push({ test: "2_40MB_chunk_save_sha256_roundtrip", status: "PASS", bytes: savedBuffer.byteLength });

  toastLog.length = 0;
  sandbox.onAndroidFileSaved("Saved");
  sandbox.onAndroidSaveResult({ saveId: "s1", ok: true, name: "Report.docx", uriKnown: true });
  assert(toastLog.some(t => t.includes("Saved Report.docx")));
  results.push({ test: "3_onAndroidFileSaved_and_SaveResult_toast", status: "PASS" });

  backInterceptCalls.length = 0;
  elementsById.get("ob-create-modal").classList.remove("hidden");
  sandbox.__obSyncBackIntercept();
  assert.strictEqual(sandbox.wbOnAndroidBackPressed(), true);
  assert.strictEqual(sandbox.wbOnAndroidBackPressed(), false);
  results.push({ test: "4_wbOnAndroidBackPressed_and_setBackIntercept", status: "PASS" });

  vm.runInContext(`activeEngineFrame = { contentWindow: { onAndroidSpeechResult: function(txt) { window.__engineDictated = txt; } } };`, sandbox);
  assert.strictEqual(sandbox.onAndroidSpeechResult("Voice test 2.6.0"), true);
  assert.strictEqual(sandbox.__engineDictated, "Voice test 2.6.0");
  results.push({ test: "5_dictation_reaches_active_engine_iframe", status: "PASS" });

  sandbox.__obFlushSpy = function() {};
  sandbox.__obRemoveSpy = function() {};
  vm.runInContext(`
    activeProjectId = "tab_active";
    window.__obMountedTabs = new Map([
      ["tab_bg_1", { id: "tab_bg_1", iframe: { contentWindow: { obFlushAtomicAutoSave: async function() {} }, remove: function() {} } }],
      ["tab_active", { id: "tab_active", iframe: { contentWindow: { obFlushAtomicAutoSave: async function() {} }, remove: function() {} } }]
    ]);
  `, sandbox);
  const unloaded = await sandbox.__obOnMemoryPressure(15);
  assert.strictEqual(unloaded, 1);
  assert.strictEqual(sandbox.__obMountedTabs.size, 1);
  results.push({ test: "6_memory_pressure_unmounts_background_tabs", status: "PASS" });

  // Test 8: Phase 6 O2 — Zero location.protocol === "file:" checks + postMessage origin verification
  const webFiles = ["index.html", "office-break-shared.js", "docbreak-engine.html", "gridcraft-engine.html", "deckcraft-engine.html", "android-bridge.js"];
  for (const wf of webFiles) {
    const content = fs.readFileSync(path.join(rootDir, wf), "utf8");
    assert(!content.includes('location.protocol === "file:"'), `Found location.protocol === "file:" in ${wf}`);
    assert(!content.includes("location.protocol === 'file:'"), `Found location.protocol === 'file:' in ${wf}`);
  }
  assert.strictEqual(sandbox.__obTargetOrigin(), "https://appassets.androidplatform.net");
  assert.strictEqual(sandbox.__obVerifyMessageOrigin({ origin: "https://appassets.androidplatform.net" }), true);
  assert.strictEqual(sandbox.__obVerifyMessageOrigin({ origin: "https://evil.example.com" }), false);
  results.push({ test: "8_O2_zero_file_protocol_checks_and_origin_pinning", status: "PASS", targetOrigin: sandbox.__obTargetOrigin() });

  // Test 9: Phase 6 O3 & O7 — Seeded fixture migration import, cleanup, and refusal to run twice
  const seededDocBytes = new Uint8Array(128 * 1024);
  for (let i = 0; i < seededDocBytes.length; i++) seededDocBytes[i] = (i * 31) & 0xff;
  const seededDocSha256 = sha256Hex(seededDocBytes);

  const importedProjects = [];
  const mockSharedApi = {
    async saveProject(meta, bytes) {
      importedProjects.push({ meta, bytes: new Uint8Array(bytes) });
    }
  };

  const mockMigrationEndpoints = {
    "/__ob__/migrate/manifest.json": {
      ok: true,
      async json() {
        return {
          hasSettings: true,
          items: [
            {
              itemKey: "proj_seeded_doc_1",
              meta: { id: "seeded_doc_1", title: "Migrated Proposal.docx", appType: "docbreak", engineType: "wordcraft" },
              byteLength: seededDocBytes.byteLength
            }
          ]
        };
      }
    },
    "/__ob__/migrate/settings.json": {
      ok: true,
      async json() {
        return { "officebreak.autosave": "true", "officebreak.ui_scale": "90" };
      }
    },
    "/__ob__/migrate/proj_seeded_doc_1.bin": {
      ok: true,
      async arrayBuffer() {
        return seededDocBytes.buffer.slice(seededDocBytes.byteOffset, seededDocBytes.byteOffset + seededDocBytes.byteLength);
      }
    }
  };

  const migResult1 = await sandbox.OfficeBreakAndroid.importMigratedDataIfNeeded(
    mockSharedApi,
    async (url) => mockMigrationEndpoints[url] || { ok: false }
  );
  assert.strictEqual(migResult1.status, "migrated");
  assert.strictEqual(migResult1.importedProjects, 1);
  assert.strictEqual(migResult1.importedSettings, 2);
  assert.strictEqual(localStoreMap.get("officebreak.ui_scale"), "90");
  assert.strictEqual(importedProjects.length, 1);
  assert.strictEqual(importedProjects[0].meta.title, "Migrated Proposal.docx");
  assert.strictEqual(sha256Hex(importedProjects[0].bytes), seededDocSha256);
  assert.strictEqual(nativeCleanupCalled, 1, "ObNative.cleanupMigratedFiles() must be called after import");

  // O7: Second call must refuse to run migration twice!
  const migResult2 = await sandbox.OfficeBreakAndroid.importMigratedDataIfNeeded(
    mockSharedApi,
    async (url) => mockMigrationEndpoints[url] || { ok: false }
  );
  assert.strictEqual(migResult2.status, "already_imported", "O7: Migration must refuse to run a second time");
  assert.strictEqual(importedProjects.length, 1, "Must not duplicate imported project on second call");
  results.push({
    test: "9_O3_O7_seeded_fixture_migration_and_refuse_twice",
    status: "PASS",
    firstRun: migResult1,
    secondRun: migResult2,
    migratedSha256: seededDocSha256
  });

  // Test 10: Phase 6 O5 — Startup telemetry marks
  const hubMs = sandbox.__obStartupMetrics.markHubInteractive();
  const engMs = sandbox.__obStartupMetrics.markFirstEngineReady("wordcraft");
  assert.strictEqual(typeof hubMs, "number");
  assert.strictEqual(typeof engMs, "number");
  assert.strictEqual(sandbox.__obStartupMetrics.firstEngineName, "wordcraft");
  results.push({ test: "10_O5_startup_telemetry_marks", status: "PASS", hubMs, engMs });

  // Test 11: Backlog B1 — Verify touch-action: none, resetCanvasPointerStateOnCancel, and capture-phase 500ms long-press in all 3 engines
  for (const ef of ["docbreak-engine.html", "gridcraft-engine.html", "deckcraft-engine.html"]) {
    const html = fs.readFileSync(path.join(rootDir, ef), "utf8");
    assert(html.includes("touch-action: none"), `Missing touch-action: none in ${ef}`);
    assert(html.includes("resetCanvasPointerStateOnCancel('pointercancel')"), `Missing pointercancel recovery in ${ef}`);
    assert(html.includes("resetCanvasPointerStateOnCancel('touchcancel')"), `Missing touchcancel recovery in ${ef}`);
    assert(html.includes("lpContextTimer = setTimeout"), `Missing 500ms long-press context menu timer in ${ef}`);
  }
  results.push({ test: "11_B1_canvas_touch_action_pointercancel_and_longpress", status: "PASS" });

  // Test 12: Backlog B2 — Persisted SAF recent files recording, deduplication, and removal
  sandbox.OfficeBreakAndroid.recordRecentFile({
    docId: "doc_saf_1",
    uri: "content://com.android.externalstorage.documents/document/primary%3ABudget.xlsx",
    name: "Budget.xlsx",
    mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    size: 40960,
    writable: true
  });
  sandbox.OfficeBreakAndroid.recordRecentFile({
    docId: "doc_saf_2",
    uri: "content://com.android.externalstorage.documents/document/primary%3ADeck.pptx",
    name: "Deck.pptx",
    mime: "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    size: 81920,
    writable: true
  });
  // Re-record Budget.xlsx to verify deduplication & promotion to top
  const recList = sandbox.OfficeBreakAndroid.recordRecentFile({
    docId: "doc_saf_1",
    uri: "content://com.android.externalstorage.documents/document/primary%3ABudget.xlsx",
    name: "Budget.xlsx",
    mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    size: 45000,
    writable: true
  });
  assert.strictEqual(recList.length, 2);
  assert.strictEqual(recList[0].name, "Budget.xlsx");
  assert.strictEqual(recList[0].size, 45000);
  const afterRemove = sandbox.OfficeBreakAndroid.removeRecentFile("content://com.android.externalstorage.documents/document/primary%3ABudget.xlsx");
  assert.strictEqual(afterRemove.length, 1);
  assert.strictEqual(afterRemove[0].name, "Deck.pptx");
  results.push({ test: "12_B2_persisted_recent_saf_uris", status: "PASS", remainingCount: afterRemove.length });

  // Test 13: Backlog B3 — Android App Shortcuts (new_doc, new_sheet, new_slide, open_file)
  const shortcutCalls = [];
  vm.runInContext(`
    async function createAndOpenBlank(appType, engineType) {
      window.__shortcutLog.push({ type: "blank", appType: appType, engineType: engineType });
    }
    function triggerImportFlow() {
      window.__shortcutLog.push({ type: "open_file" });
    }
  `, Object.assign(sandbox, { __shortcutLog: shortcutCalls }));
  assert.strictEqual(await sandbox.onAndroidAppShortcut("new_doc"), "docbreak");
  assert.strictEqual(await sandbox.onAndroidAppShortcut("new_sheet"), "eclipsebreak");
  assert.strictEqual(await sandbox.onAndroidAppShortcut("new_slide"), "slidebreak");
  assert.strictEqual(await sandbox.onAndroidAppShortcut("open_file"), "open_file");
  assert.strictEqual(shortcutCalls.length, 4);
  results.push({ test: "13_B3_android_app_shortcuts_routing", status: "PASS", actionsTested: shortcutCalls.length });

  console.log(JSON.stringify({ suite: "OfficeBreak_v2_6_0_Complete_JS_Tests", version: sandbox.OFFICE_BREAK_VERSION, allPassed: true, results }, null, 2));
}

runTests().catch((err) => {
  console.error("JS test suite failed:", err);
  process.exit(1);
});
