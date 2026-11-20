/*!
 * Office Break v2.6.7 — Android Native Bridge Facade (N12, N5-N10, N2, N13, C3)
 * Single source of truth for version display and JS <-> Android native communication.
 */
(function (global) {
  "use strict";

  var OFFICE_BREAK_VERSION = "2.6.7";
  global.OFFICE_BREAK_VERSION = OFFICE_BREAK_VERSION;

  var MAX_FILE_SIZE_BYTES = 512 * 1024 * 1024; // 512 MB cap (N5)
  var READ_CHUNK_SIZE = 512 * 1024;            // 512 KB per readChunk call (N5)
  var WRITE_CHUNK_SIZE = 256 * 1024;           // 256 KB per writeChunk call (N6)
  var LEGACY_MAX_BYTES = 512 * 1024;           // 512 KB legacy URL fallback ceiling (N6)

  function getNativeInterface() {
    if (global.ObNative && typeof global.ObNative === "object") {
      return global.ObNative;
    }
    try {
      if (global.parent && global.parent !== global && global.parent.ObNative) {
        return global.parent.ObNative;
      }
    } catch (_) {
      // Cross-frame access ignored if isolated
    }
    return null;
  }

  function isAndroidEnvironment() {
    if (getNativeInterface()) return true;
    if (global.__obForceIsAndroid === true) return true;
    try {
      if (global.location && (global.location.host === "appassets.androidplatform.net" || /^file:/i.test(global.location.protocol || ""))) return true;
      if (global.navigator && /Android/i.test(global.navigator.userAgent || "")) return true;
    } catch (_) {
      // Safe fallback in headless Node environment
    }
    return false;
  }

  function base64ToBytes(b64) {
    if (!b64) return new Uint8Array(0);
    var std = String(b64).replace(/-/g, "+").replace(/_/g, "/");
    while (std.length % 4 !== 0) std += "=";
    if (typeof global.atob === "function") {
      var bin = global.atob(std);
      var out = new Uint8Array(bin.length);
      for (var i = 0; i < bin.length; i++) {
        out[i] = bin.charCodeAt(i) & 0xff;
      }
      return out;
    }
    if (typeof Buffer !== "undefined") {
      return new Uint8Array(Buffer.from(std, "base64"));
    }
    return new Uint8Array(0);
  }

  function bytesToBase64(u8, urlSafe) {
    if (!u8 || !u8.length) return "";
    var b64 = "";
    if (typeof global.btoa === "function") {
      var chunks = [];
      var step = 0x8000;
      for (var i = 0; i < u8.length; i += step) {
        chunks.push(String.fromCharCode.apply(null, u8.subarray(i, i + step)));
      }
      b64 = global.btoa(chunks.join(""));
    } else if (typeof Buffer !== "undefined") {
      b64 = Buffer.from(u8.buffer, u8.byteOffset, u8.byteLength).toString("base64");
    }
    if (urlSafe) {
      return b64.replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    }
    return b64;
  }

  function dispatchLegacyBridgeUrl(url) {
    if (global.__obMockNative && typeof global.__obMockNative.record === "function") {
      global.__obMockNative.record(url);
    }
    try {
      if (typeof document !== "undefined") {
        var frame = document.getElementById("ob-android-cmd-frame");
        if (!frame) {
          frame = document.createElement("iframe");
          frame.id = "ob-android-cmd-frame";
          frame.style.display = "none";
          if (document.body) document.body.appendChild(frame);
        }
        frame.src = url;
      }
    } catch (err) {
      if (typeof console !== "undefined" && console.warn) {
        console.warn("[OfficeBreakAndroid] Legacy bridge navigation failed:", err);
      }
    }
  }

  function showToast(msg, durationMs) {
    var text = String(msg == null ? "" : msg);
    if (!text) return;
    if (global.__obToastLog && Array.isArray(global.__obToastLog)) {
      global.__obToastLog.push(text);
    }
    try {
      if (typeof document !== "undefined") {
        var toastEl = document.getElementById("ob-toast") || document.getElementById("toast");
        if (toastEl) {
          toastEl.textContent = text;
          toastEl.classList.add("visible");
          toastEl.classList.add("show");
          clearTimeout(toastEl.__obTimer);
          toastEl.__obTimer = setTimeout(function () {
            toastEl.classList.remove("visible");
            toastEl.classList.remove("show");
          }, durationMs || 2400);
          return;
        }
      }
      if (global.parent && global.parent !== global && typeof global.parent.__obToast === "function") {
        global.parent.__obToast(text, durationMs);
      }
    } catch (_) {
      // Safe if parent frame is inaccessible
    }
  }

  global.__obToast = showToast;

  /**
   * N5: Pulls file bytes in <= 512 KB chunks via ObNative.readChunk(token, offset, length).
   */
  async function readFile(tokenOrMeta) {
    var native = getNativeInterface();
    var token = typeof tokenOrMeta === "string" ? tokenOrMeta : (tokenOrMeta && tokenOrMeta.token);
    var expectedSize = (tokenOrMeta && typeof tokenOrMeta.size === "number") ? tokenOrMeta.size : -1;

    if (!native || typeof native.readChunk !== "function") {
      throw new Error("ObNative.readChunk is not available");
    }
    if (!token) {
      throw new Error("Missing file read token");
    }
    if (expectedSize > MAX_FILE_SIZE_BYTES) {
      throw new Error("File exceeds maximum supported size of 512 MB (" + expectedSize + " bytes)");
    }

    try {
      if (expectedSize >= 0) {
        var out = new Uint8Array(expectedSize);
        var offset = 0;
        while (offset < expectedSize) {
          var reqLen = Math.min(READ_CHUNK_SIZE, expectedSize - offset);
          var b64Chunk = native.readChunk(token, offset, reqLen);
          if (!b64Chunk) {
            break;
          }
          var chunkBytes = base64ToBytes(b64Chunk);
          if (chunkBytes.byteLength === 0) {
            break;
          }
          if (offset + chunkBytes.byteLength > expectedSize) {
            throw new Error("Chunk read overflow: received more bytes than expected size " + expectedSize);
          }
          out.set(chunkBytes, offset);
          offset += chunkBytes.byteLength;
        }
        if (offset !== expectedSize) {
          throw new Error("Incomplete file read: expected " + expectedSize + " bytes, got " + offset);
        }
        return out;
      } else {
        // Unknown size: read until empty chunk up to 512 MB ceiling
        var parts = [];
        var total = 0;
        while (true) {
          var b64Part = native.readChunk(token, total, READ_CHUNK_SIZE);
          if (!b64Part) break;
          var partBytes = base64ToBytes(b64Part);
          if (partBytes.byteLength === 0) break;
          total += partBytes.byteLength;
          if (total > MAX_FILE_SIZE_BYTES) {
            throw new Error("File exceeds maximum supported size of 512 MB");
          }
          parts.push(partBytes);
        }
        var combined = new Uint8Array(total);
        var pos = 0;
        for (var i = 0; i < parts.length; i++) {
          combined.set(parts[i], pos);
          pos += parts[i].byteLength;
        }
        return combined;
      }
    } finally {
      if (typeof native.releaseReadToken === "function") {
        try { native.releaseReadToken(token); } catch (_) {}
      }
    }
  }

  /**
   * N6: Streams document bytes in <= 256 KB raw chunks via ObNative.beginSave / writeChunk / endSave.
   * Falls back to legacy wordcraft:// URL protocol only when ObNative is absent AND payload < 512 KB.
   */
  async function saveFile(options) {
    var opts = options || {};
    var docId = String(opts.docId || "");
    var suggestedName = String(opts.name || opts.suggestedName || "Document.docx");
    var mime = String(opts.mime || "application/octet-stream");
    var mode = opts.mode === "inplace" ? "inplace" : "saveas";
    var rawBytes = opts.bytes instanceof Uint8Array ? opts.bytes : new Uint8Array(opts.bytes || 0);

    var native = getNativeInterface();
    if (native && typeof native.beginSave === "function") {
      var saveId = native.beginSave(docId, suggestedName, mime, mode);
      if (!saveId) {
        throw new Error("Failed to initialize native save session");
      }
      var offset = 0;
      while (offset < rawBytes.byteLength) {
        var sliceEnd = Math.min(offset + WRITE_CHUNK_SIZE, rawBytes.byteLength);
        var slice = rawBytes.subarray(offset, sliceEnd);
        var b64 = bytesToBase64(slice, false);
        var ok = native.writeChunk(saveId, b64);
        if (ok === false) {
          throw new Error("Native writeChunk failed at offset " + offset);
        }
        offset = sliceEnd;
      }
      native.endSave(saveId);
      return { saveId: saveId, protocol: "ObNative" };
    }

    // Legacy fallback only for payloads < 512 KB
    if (rawBytes.byteLength >= LEGACY_MAX_BYTES) {
      var errMsg = "Cannot save payload >= 512 KB over legacy URL bridge (" + rawBytes.byteLength + " bytes)";
      showToast(errMsg);
      throw new Error(errMsg);
    }

    var urlSafeB64 = bytesToBase64(rawBytes, true);
    dispatchLegacyBridgeUrl("wordcraft://save-mime?" + mime);
    dispatchLegacyBridgeUrl("wordcraft://save-data?" + urlSafeB64);
    dispatchLegacyBridgeUrl("wordcraft://save-doc?" + encodeURIComponent(suggestedName));
    return { saveId: "legacy", protocol: "wordcraft-url" };
  }

  /**
   * N7: Streams document bytes into a chunked session and invokes ObNative.shareFile(name, mime, saveId).
   */
  async function shareFile(options) {
    var opts = options || {};
    var fileName = String(opts.name || opts.fileName || "Document.docx");
    var mime = String(opts.mime || "application/octet-stream");
    var rawBytes = opts.bytes instanceof Uint8Array ? opts.bytes : new Uint8Array(opts.bytes || 0);

    var native = getNativeInterface();
    if (native && typeof native.beginSave === "function" && typeof native.shareFile === "function") {
      var saveId = native.beginSave("", fileName, mime, "share");
      if (!saveId) {
        throw new Error("Failed to initialize native share session");
      }
      var offset = 0;
      while (offset < rawBytes.byteLength) {
        var sliceEnd = Math.min(offset + WRITE_CHUNK_SIZE, rawBytes.byteLength);
        var slice = rawBytes.subarray(offset, sliceEnd);
        var b64 = bytesToBase64(slice, false);
        var ok = native.writeChunk(saveId, b64);
        if (ok === false) {
          throw new Error("Native share writeChunk failed at offset " + offset);
        }
        offset = sliceEnd;
      }
      native.shareFile(fileName, mime, saveId);
      return { saveId: saveId, protocol: "ObNative" };
    }

    if (rawBytes.byteLength < LEGACY_MAX_BYTES) {
      var urlSafeB64 = bytesToBase64(rawBytes, true);
      dispatchLegacyBridgeUrl("wordcraft://save-mime?" + mime);
      dispatchLegacyBridgeUrl("wordcraft://save-data?" + urlSafeB64);
      dispatchLegacyBridgeUrl("wordcraft://share?" + encodeURIComponent(fileName));
      return { saveId: "legacy-share", protocol: "wordcraft-url" };
    }

    throw new Error("Payload too large for legacy share URL fallback");
  }

  function clipboardSet(text) {
    var str = String(text == null ? "" : text);
    if (str.length > 1024 * 1024) {
      str = str.slice(0, 1024 * 1024);
    }
    var native = getNativeInterface();
    if (native && typeof native.clipboardSet === "function") {
      return native.clipboardSet(str);
    }
    if (isAndroidEnvironment()) {
      dispatchLegacyBridgeUrl("wordcraft://clipboard-set?" + encodeURIComponent(str));
      return true;
    }
    return false;
  }

  function clipboardGet() {
    var native = getNativeInterface();
    if (native && typeof native.clipboardGet === "function") {
      try {
        return String(native.clipboardGet() || "");
      } catch (_) {
        return "";
      }
    }
    return "";
  }

  function setBackIntercept(enabled) {
    var flag = !!enabled;
    global.__obBackInterceptState = flag;
    var native = getNativeInterface();
    if (native && typeof native.setBackIntercept === "function") {
      try {
        native.setBackIntercept(flag);
      } catch (_) {}
    }
  }

  function dictate() {
    var native = getNativeInterface();
    if (native && typeof native.startDictation === "function") {
      native.startDictation();
      return true;
    }
    if (isAndroidEnvironment()) {
      dispatchLegacyBridgeUrl("wordcraft://dictate?" + Date.now());
      return true;
    }
    return false;
  }

  function ttsSpeak(text) {
    var str = String(text == null ? "" : text);
    if (!str.trim()) return false;
    var native = getNativeInterface();
    if (native && typeof native.ttsSpeak === "function") {
      native.ttsSpeak(str);
      return true;
    }
    if (isAndroidEnvironment()) {
      dispatchLegacyBridgeUrl("wordcraft://tts-speak?" + encodeURIComponent(str));
      return true;
    }
    return false;
  }

  function ttsStop() {
    var native = getNativeInterface();
    if (native && typeof native.ttsStop === "function") {
      native.ttsStop();
      return true;
    }
    if (isAndroidEnvironment()) {
      dispatchLegacyBridgeUrl("wordcraft://tts-stop?" + Date.now());
      return true;
    }
    return false;
  }

  /**
   * N13: Computes max mounted WASM tab count from navigator.deviceMemory.
   * >= 8 GB -> 5, >= 4 GB -> 3, else -> 2 (undefined treated as 4 GB -> 3).
   */
  function getMountedTabLimit(overrideDeviceMemory) {
    var mem = overrideDeviceMemory;
    if (typeof mem !== "number") {
      try {
        mem = (global.navigator && typeof global.navigator.deviceMemory === "number")
          ? global.navigator.deviceMemory
          : 4;
      } catch (_) {
        mem = 4;
      }
    }
    if (mem >= 8) return 5;
    if (mem >= 4) return 3;
    return 2;
  }


  // O2: Target origin pinning on http(s):// & safe "*" fallback on file://
  function getTargetOrigin() {
    try {
      if (global.location && typeof global.location.origin === "string" && /^https?:\/\//i.test(global.location.origin)) {
        return global.location.origin;
      }
    } catch (_) {}
    return "*";
  }

  function isTrustedMessageOrigin(ev) {
    if (!ev) return false;
    try {
      var myOrigin = global.location && global.location.origin;
      if (typeof myOrigin === "string" && /^https?:\/\//i.test(myOrigin) && ev.origin && ev.origin !== "null") {
        return ev.origin === myOrigin;
      }
    } catch (_) {}
    return true;
  }

  global.__obTargetOrigin = getTargetOrigin;
  global.__obVerifyMessageOrigin = isTrustedMessageOrigin;

  // O5: Cold/Warm Startup Performance Telemetry
  global.__obStartupMetrics = global.__obStartupMetrics || {
    navigationStartMs: (typeof performance !== "undefined" && performance.now) ? performance.now() : 0,
    hubInteractiveMs: null,
    firstEngineReadyMs: null,
    markHubInteractive: function () {
      if (this.hubInteractiveMs === null && typeof performance !== "undefined" && performance.now) {
        this.hubInteractiveMs = Math.round(performance.now() * 100) / 100;
      }
      return this.hubInteractiveMs;
    },
    markFirstEngineReady: function (engineName) {
      if (this.firstEngineReadyMs === null && typeof performance !== "undefined" && performance.now) {
        this.firstEngineReadyMs = Math.round(performance.now() * 100) / 100;
        this.firstEngineName = engineName || "unknown";
      }
      return this.firstEngineReadyMs;
    }
  };

  /**
   * O3 / O7: Imports migrated records from /__ob__/migrate/manifest.json into the new origin's
   * IndexedDB and localStorage stores, then deletes the temporary migration files.
   * Refuses to run twice in the same origin via localStorage guard + native migration_done.
   */
  async function importMigratedDataIfNeeded(sharedApi, customFetcher) {
    try {
      if (typeof localStorage !== "undefined" && localStorage.getItem("officebreak.migration_v260_imported") === "true") {
        return { status: "already_imported", importedProjects: 0, importedSettings: 0 };
      }
      var fetchFn = customFetcher || (typeof fetch === "function" ? fetch : null);
      if (!fetchFn) {
        return { status: "no_fetch", importedProjects: 0, importedSettings: 0 };
      }
      var mfResp = await fetchFn("/__ob__/migrate/manifest.json", { cache: "no-store" });
      if (!mfResp || !mfResp.ok) {
        if (typeof localStorage !== "undefined") {
          localStorage.setItem("officebreak.migration_v260_imported", "true");
        }
        return { status: "empty_or_none", importedProjects: 0, importedSettings: 0 };
      }
      var manifest = await mfResp.json();
      if (!manifest || Array.isArray(manifest)) {
        if (typeof localStorage !== "undefined") {
          localStorage.setItem("officebreak.migration_v260_imported", "true");
        }
        return { status: "empty_store", importedProjects: 0, importedSettings: 0 };
      }

      var importedSettings = 0;
      if (manifest.hasSettings) {
        var setResp = await fetchFn("/__ob__/migrate/settings.json", { cache: "no-store" });
        if (setResp && setResp.ok) {
          var settingsObj = await setResp.json();
          if (settingsObj && typeof settingsObj === "object" && typeof localStorage !== "undefined") {
            var keys = Object.keys(settingsObj);
            for (var i = 0; i < keys.length; i++) {
              localStorage.setItem(keys[i], String(settingsObj[keys[i]]));
              importedSettings++;
            }
          }
        }
      }

      var items = Array.isArray(manifest.items) ? manifest.items : [];
      var importedProjects = 0;
      for (var j = 0; j < items.length; j++) {
        var item = items[j];
        if (!item || !item.itemKey || !item.meta) continue;
        var binResp = await fetchFn("/__ob__/migrate/" + item.itemKey + ".bin", { cache: "no-store" });
        if (!binResp || !binResp.ok) {
          throw new Error("Failed to fetch migrated payload for " + item.itemKey);
        }
        var ab = await binResp.arrayBuffer();
        var bytes = new Uint8Array(ab);
        if (typeof item.byteLength === "number" && bytes.byteLength !== item.byteLength) {
          throw new Error("Migrated payload size mismatch for " + item.itemKey);
        }
        if (sharedApi && typeof sharedApi.saveProject === "function") {
          await sharedApi.saveProject(item.meta, bytes);
          importedProjects++;
        }
      }

      if (typeof localStorage !== "undefined") {
        localStorage.setItem("officebreak.migration_v260_imported", "true");
      }
      var native = getNativeInterface();
      if (native && typeof native.cleanupMigratedFiles === "function") {
        native.cleanupMigratedFiles();
      }
      return {
        status: "migrated",
        importedProjects: importedProjects,
        importedSettings: importedSettings
      };
    } catch (err) {
      showToast("Migration import warning: " + (err && err.message ? err.message : err));
      throw err;
    }
  }


  // B2: Persisted SAF Recent Files Facade (Native + localStorage mirror)
  var RECENT_URIS_KEY = "officebreak.persisted_recent_uris_v1";

  function getRecentFiles() {
    var native = getNativeInterface();
    if (native && typeof native.getRecentFilesJson === "function") {
      try {
        var parsed = JSON.parse(native.getRecentFilesJson() || "[]");
        if (Array.isArray(parsed)) return parsed;
      } catch (_) {}
    }
    try {
      if (typeof localStorage !== "undefined") {
        var raw = localStorage.getItem(RECENT_URIS_KEY);
        if (raw) {
          var arr = JSON.parse(raw);
          if (Array.isArray(arr)) return arr;
        }
      }
    } catch (_) {}
    return [];
  }

  function recordRecentFile(entry) {
    if (!entry || !entry.uri) return [];
    var list = getRecentFiles().filter(function (item) {
      return item && item.uri !== entry.uri && (!entry.docId || item.docId !== entry.docId);
    });
    list.unshift({
      docId: String(entry.docId || ""),
      uri: String(entry.uri),
      name: String(entry.name || "Document.docx"),
      mime: String(entry.mime || "application/octet-stream"),
      size: typeof entry.size === "number" ? entry.size : 0,
      writable: Boolean(entry.writable),
      lastOpenedMs: entry.lastOpenedMs || Date.now()
    });
    if (list.length > 25) list.length = 25;
    try {
      if (typeof localStorage !== "undefined") {
        localStorage.setItem(RECENT_URIS_KEY, JSON.stringify(list));
      }
    } catch (_) {}
    return list;
  }

  function removeRecentFile(uri) {
    var native = getNativeInterface();
    if (native && typeof native.removeRecentUri === "function") {
      try { native.removeRecentUri(String(uri || "")); } catch (_) {}
    }
    var list = getRecentFiles().filter(function (item) {
      return item && item.uri !== uri;
    });
    try {
      if (typeof localStorage !== "undefined") {
        localStorage.setItem(RECENT_URIS_KEY, JSON.stringify(list));
      }
    } catch (_) {}
    return list;
  }

  function openRecentFile(uri) {
    var native = getNativeInterface();
    if (native && typeof native.openPersistedRecentUri === "function") {
      native.openPersistedRecentUri(String(uri || ""));
      return true;
    }
    return false;
  }

  global.OfficeBreakAndroid = {
    getRecentFiles: getRecentFiles,
    recordRecentFile: recordRecentFile,
    removeRecentFile: removeRecentFile,
    openRecentFile: openRecentFile,
    importMigratedDataIfNeeded: importMigratedDataIfNeeded,
    version: OFFICE_BREAK_VERSION,
    get isAndroid() {
      return isAndroidEnvironment();
    },
    readFile: readFile,
    saveFile: saveFile,
    shareFile: shareFile,
    clipboardSet: clipboardSet,
    clipboardGet: clipboardGet,
    setBackIntercept: setBackIntercept,
    dictate: dictate,
    ttsSpeak: ttsSpeak,
    ttsStop: ttsStop,
    getMountedTabLimit: getMountedTabLimit,
    toast: showToast
  };
})(typeof window !== "undefined" ? window : globalThis);
