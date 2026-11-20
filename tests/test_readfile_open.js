#!/usr/bin/env node
/**
 * Office Break v2.6.7 — T1 Regression Test: onAndroidFileOpenedV2 & readFile
 * Verifies opening .docx, .xlsx, and .pptx through the hub code path:
 *  1) With OfficeBreakAndroid bridge present (chunked ObNative.readChunk).
 *  2) With OfficeBreakAndroid undefined (direct ObNative.readChunk fallback — previously threw
 *     "Cannot read properties of undefined (reading 'readFile')").
 *  3) With missing bridge & ObNative (clean actionable error, never raw TypeError).
 */
"use strict";

const assert = require("assert");
const fs = require("fs");
const path = require("path");
const vm = require("vm");

const ROOT = path.resolve(__dirname, "..");
const indexHtml = fs.readFileSync(path.join(ROOT, "index.html"), "utf8");
const bridgeJs = fs.readFileSync(path.join(ROOT, "android-bridge.js"), "utf8");

// Static check: ensure no unguarded window.OfficeBreakAndroid.readFile remains
assert.strictEqual(
  /await\s+window\.OfficeBreakAndroid\.readFile\s*\(/.test(indexHtml),
  false,
  "index.html must not contain unguarded window.OfficeBreakAndroid.readFile() calls"
);
assert.ok(
  indexHtml.includes("async function obReadAndroidFileBytes"),
  "index.html must define obReadAndroidFileBytes"
);

// Extract obReadAndroidFileBytes and onAndroidFileOpenedV2 from index.html
const startMarker = "// v2.6.7 (T1): Resilient Android file byte reader";
const endMarker = "// Legacy compatibility shim (N5)";
const startIdx = indexHtml.indexOf(startMarker);
const endIdx = indexHtml.indexOf(endMarker);
assert.ok(startIdx !== -1 && endIdx > startIdx, "Failed to locate T1 handler block in index.html");
const handlerCode = indexHtml.slice(startIdx, endIdx);

function makeMockEnv({ withBridge }) {
  const imported = [];
  const toasts = [];
  const filesByToken = new Map();
  let closedTokens = [];

  const mockNative = {
    readChunk(token, offset, length) {
      const buf = filesByToken.get(token);
      if (!buf || offset >= buf.length) return "";
      return buf.subarray(offset, Math.min(buf.length, offset + length)).toString("base64");
    },
    closeReadSession(token) {
      closedTokens.push(token);
    },
    recordRecentFile() {},
  };

  const sandbox = {
    console,
    Uint8Array,
    ArrayBuffer,
    Buffer,
    JSON,
    Date,
    Math,
    Boolean,
    String,
    Error,
    atob: (s) => Buffer.from(s, "base64").toString("binary"),
    btoa: (s) => Buffer.from(s, "binary").toString("base64"),
    location: { host: "appassets.androidplatform.net", protocol: "https:" },
    navigator: { userAgent: "Android" },
    ObNative: mockNative,
    Shared: {
      base64ToUint8: (b64) => new Uint8Array(Buffer.from(b64, "base64")),
    },
    activeEngineFrame: null,
    injectPickedImage: async () => {},
    importFileBytes: async (name, bytes, mime) => {
      imported.push({ name, bytes: Buffer.from(bytes), mime });
    },
    showToast: (msg) => {
      toasts.push(String(msg));
    },
  };
  sandbox.window = sandbox;
  sandbox.self = sandbox;
  sandbox.globalThis = sandbox;

  const ctx = vm.createContext(sandbox);
  if (withBridge) {
    vm.runInContext(bridgeJs, ctx, { filename: "android-bridge.js" });
  }
  vm.runInContext(handlerCode, ctx, { filename: "index.html#T1" });
  return { ctx, sandbox, imported, toasts, filesByToken, closedTokens };
}

(async () => {
  const testDocs = [
    {
      token: "tok_docx",
      name: "Report.docx",
      mime: "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
      payload: Buffer.from("PK\x03\x04DOCX-TEST-PAYLOAD-V267"),
    },
    {
      token: "tok_xlsx",
      name: "Budget.xlsx",
      mime: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
      payload: Buffer.from("PK\x03\x04XLSX-TEST-PAYLOAD-V267"),
    },
    {
      token: "tok_pptx",
      name: "Keynote.pptx",
      mime: "application/vnd.openxmlformats-officedocument.presentationml.presentation",
      payload: Buffer.from("PK\x03\x04PPTX-TEST-PAYLOAD-V267"),
    },
  ];

  // Scenario 1: Normal bridge loaded
  {
    const env = makeMockEnv({ withBridge: true });
    for (const d of testDocs) {
      env.filesByToken.set(d.token, d.payload);
      await env.sandbox.onAndroidFileOpenedV2({
        token: d.token,
        name: d.name,
        size: d.payload.length,
        mime: d.mime,
        uri: "content://com.android.externalstorage.documents/document/" + d.name,
        writable: true,
      });
    }
    assert.strictEqual(env.toasts.length, 0, "Unexpected errors with bridge: " + env.toasts.join("; "));
    assert.strictEqual(env.imported.length, 3, "Expected 3 imported docs with bridge");
    for (let i = 0; i < testDocs.length; i++) {
      assert.strictEqual(env.imported[i].name, testDocs[i].name);
      assert.ok(env.imported[i].bytes.equals(testDocs[i].payload), "Payload mismatch for " + testDocs[i].name);
    }
  }

  // Scenario 2: OfficeBreakAndroid undefined (exact bug condition from screenshot 313243.jpg)
  {
    const env = makeMockEnv({ withBridge: false });
    assert.strictEqual(env.sandbox.OfficeBreakAndroid, undefined);
    for (const d of testDocs) {
      env.filesByToken.set(d.token, d.payload);
      await env.sandbox.onAndroidFileOpenedV2({
        token: d.token,
        name: d.name,
        size: d.payload.length,
        mime: d.mime,
      });
    }
    assert.strictEqual(env.toasts.length, 0, "Unexpected errors without OfficeBreakAndroid: " + env.toasts.join("; "));
    assert.strictEqual(env.imported.length, 3, "Expected 3 imported docs via ObNative fallback");
    for (let i = 0; i < testDocs.length; i++) {
      assert.strictEqual(env.imported[i].name, testDocs[i].name);
      assert.ok(env.imported[i].bytes.equals(testDocs[i].payload), "Fallback payload mismatch for " + testDocs[i].name);
    }
  }

  // Scenario 3: Neither bridge nor ObNative present -> clean message, never raw TypeError
  {
    const env = makeMockEnv({ withBridge: false });
    env.sandbox.ObNative = undefined;
    await env.sandbox.onAndroidFileOpenedV2({ token: "tok_missing", name: "Broken.docx", size: 12 });
    assert.strictEqual(env.toasts.length, 1);
    assert.ok(
      !env.toasts[0].includes("Cannot read properties of undefined"),
      "Must never show raw TypeError: " + env.toasts[0]
    );
    assert.ok(env.toasts[0].includes("bridge is not ready"), "Expected actionable error message: " + env.toasts[0]);
  }

  console.log(JSON.stringify({
    suite: "OfficeBreak_v2_6_7_T1_ReadFile_Regression",
    allPassed: true,
    scenarios: [
      "1_bridge_loaded_docx_xlsx_pptx: PASS",
      "2_bridge_undefined_ObNative_fallback_docx_xlsx_pptx: PASS",
      "3_missing_bridge_and_native_clean_error: PASS",
    ],
  }, null, 2));
})().catch((err) => {
  console.error("T1 regression test FAILED:", err);
  process.exit(1);
});
