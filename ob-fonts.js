/*!
 * Office Break v2.6.7 — Shared Font Library Loader (F2)
 * Single source of truth for loading fonts/manifest.json, caching font bytes per session,
 * injecting CSS @font-face declarations, and registering bundled open-source fonts with engines.
 */
(function (global) {
  "use strict";

  // Reuse parent hub's singleton cache when running inside an engine iframe
  try {
    if (global.parent && global.parent !== global && global.parent.OfficeBreakFonts) {
      var parentLib = global.parent.OfficeBreakFonts;
      global.OfficeBreakFonts = {
        version: parentLib.version,
        loadManifest: parentLib.loadManifest,
        getFontBytes: parentLib.getFontBytes,
        getFontBase64: parentLib.getFontBase64,
        resolveAlias: parentLib.resolveAlias,
        injectCssFontFaces: function (doc) {
          return parentLib.injectCssFontFaces(doc || global.document);
        },
        registerEngineFonts: function (api, options) {
          return parentLib.registerEngineFonts(api, options);
        }
      };
      if (global.document) {
        parentLib.injectCssFontFaces(global.document);
      }
      return;
    }
  } catch (_) {
    // Isolated context fallback
  }

  var MANIFEST_URL = "./fonts/manifest.json";
  var manifestPromise = null;
  var manifestCache = null;
  var bytesCache = new Map();
  var base64Cache = new Map();

  function uint8ToBase64(bytes) {
    var chunkSize = 0x8000;
    var parts = [];
    for (var i = 0; i < bytes.length; i += chunkSize) {
      var slice = bytes.subarray(i, Math.min(bytes.length, i + chunkSize));
      parts.push(String.fromCharCode.apply(null, slice));
    }
    return btoa(parts.join(""));
  }

  async function loadManifest() {
    if (manifestCache) return manifestCache;
    if (!manifestPromise) {
      manifestPromise = fetch(MANIFEST_URL)
        .then(function (resp) {
          if (!resp.ok) throw new Error("Failed to load fonts/manifest.json (HTTP " + resp.status + ")");
          return resp.json();
        })
        .then(function (data) {
          manifestCache = data;
          return data;
        })
        .catch(function (err) {
          manifestPromise = null;
          throw err;
        });
    }
    return manifestPromise;
  }

  async function getFontBytes(fileName) {
    if (bytesCache.has(fileName)) return bytesCache.get(fileName);
    var p = fetch("./fonts/" + fileName).then(function (resp) {
      if (!resp.ok) throw new Error("Failed to fetch font " + fileName + " (HTTP " + resp.status + ")");
      return resp.arrayBuffer();
    }).then(function (buf) {
      return new Uint8Array(buf);
    });
    bytesCache.set(fileName, p);
    return p;
  }

  async function getFontBase64(fileName) {
    if (base64Cache.has(fileName)) return base64Cache.get(fileName);
    var bytes = await getFontBytes(fileName);
    var b64 = uint8ToBase64(bytes);
    base64Cache.set(fileName, b64);
    return b64;
  }

  function resolveAlias(requestedFamily, manifest) {
    var m = manifest || manifestCache;
    if (!m || !requestedFamily) return { family: requestedFamily, approximate: false, aliased: false };
    var target = String(requestedFamily).trim().toLowerCase();
    var aliases = Array.isArray(m.aliases) ? m.aliases : [];
    for (var i = 0; i < aliases.length; i++) {
      if (String(aliases[i].from || "").toLowerCase() === target) {
        return {
          family: aliases[i].to,
          approximate: Boolean(aliases[i].approximate),
          aliased: true,
          note: aliases[i].note || ""
        };
      }
    }
    return { family: requestedFamily, approximate: false, aliased: false };
  }

  async function injectCssFontFaces(targetDoc) {
    var doc = targetDoc || global.document;
    if (!doc || !doc.head) return;
    if (doc.getElementById("ob-shared-font-faces")) return;
    var manifest = await loadManifest();
    var cssLines = ["/* Office Break v2.6.7 Shared Font Library (generated from fonts/manifest.json) */"];
    var fontsByFamily = new Map();

    for (var i = 0; i < manifest.fonts.length; i++) {
      var f = manifest.fonts[i];
      if (!fontsByFamily.has(f.family)) fontsByFamily.set(f.family, []);
      fontsByFamily.get(f.family).push(f);
      cssLines.push(
        "@font-face { font-family: '" + f.family.replace(/'/g, "\\'") + "'; " +
        "src: url('./fonts/" + f.file + "'); font-weight: " + (f.weight || 400) + "; " +
        "font-style: " + (f.style || "normal") + "; font-display: swap; }"
      );
    }

    var aliases = Array.isArray(manifest.aliases) ? manifest.aliases : [];
    for (var j = 0; j < aliases.length; j++) {
      var a = aliases[j];
      var faces = fontsByFamily.get(a.to) || [];
      for (var k = 0; k < faces.length; k++) {
        var face = faces[k];
        cssLines.push(
          "@font-face { font-family: '" + a.from.replace(/'/g, "\\'") + "'; " +
          "src: url('./fonts/" + face.file + "'); font-weight: " + (face.weight || 400) + "; " +
          "font-style: " + (face.style || "normal") + "; font-display: swap; }"
        );
      }
    }

    var styleEl = doc.createElement("style");
    styleEl.id = "ob-shared-font-faces";
    styleEl.textContent = cssLines.join("\n");
    doc.head.appendChild(styleEl);
  }

  /**
   * Registers bundled open-source fonts with a WASM engine API via api.execute("font.add", ...).
   * Bytes are fetched and base64-encoded at most once per session across all 3 engines.
   */
  async function registerEngineFonts(api, options) {
    if (!api || typeof api.execute !== "function") return { loaded: 0, skipped: true };
    var manifest = await loadManifest();
    var loaded = 0;
    var failed = [];
    for (var i = 0; i < manifest.fonts.length; i++) {
      var f = manifest.fonts[i];
      try {
        var b64 = await getFontBase64(f.file);
        try {
          await api.execute("font.add", { name: f.file, data: b64 });
        } catch (_) {
          await api.execute("font.add", { data: b64 });
        }
        loaded++;
      } catch (err) {
        failed.push(f.file);
      }
    }
    return { loaded: loaded, total: manifest.fonts.length, failed: failed };
  }

  global.OfficeBreakFonts = {
    version: "2.6.7",
    loadManifest: loadManifest,
    getFontBytes: getFontBytes,
    getFontBase64: getFontBase64,
    resolveAlias: resolveAlias,
    injectCssFontFaces: injectCssFontFaces,
    registerEngineFonts: registerEngineFonts
  };

  if (global.document && global.document.readyState !== "loading") {
    injectCssFontFaces(global.document).catch(function () {});
  } else if (global.document && typeof global.document.addEventListener === "function") {
    global.document.addEventListener("DOMContentLoaded", function () {
      injectCssFontFaces(global.document).catch(function () {});
    });
  }
})(typeof window !== "undefined" ? window : globalThis);
