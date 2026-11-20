#!/usr/bin/env python3
import re
from pathlib import Path

ROOT = Path("/working_dir/c_86745e9ed7b340a2/office-break")

FONT_FACE_CSS = """
    /* Bundled Local @font-face Definitions for All 40 Suite Fonts */
    @font-face { font-family: 'Arial'; src: url('./fonts/Arial-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Arial'; src: url('./fonts/Arial-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Arial'; src: url('./fonts/Arial-Italic.ttf'); font-weight: 400; font-style: italic; }
    @font-face { font-family: 'Arial'; src: url('./fonts/Arial-BoldItalic.ttf'); font-weight: 700; font-style: italic; }
    @font-face { font-family: 'Aptos'; src: url('./fonts/Carlito-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Aptos'; src: url('./fonts/Carlito-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Baskerville'; src: url('./fonts/Garamond-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Book Antiqua'; src: url('./fonts/P052-Roman.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Bookman Old Style'; src: url('./fonts/BookmanOldStyle-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Bookman Old Style'; src: url('./fonts/BookmanOldStyle-Bold.otf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Caladea'; src: url('./fonts/Caladea-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Caladea'; src: url('./fonts/Caladea-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Calibri'; src: url('./fonts/Carlito-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Calibri'; src: url('./fonts/Carlito-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Cambria'; src: url('./fonts/Caladea-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Cambria'; src: url('./fonts/Caladea-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Candara'; src: url('./fonts/Tahoma-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Carlito'; src: url('./fonts/Carlito-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Carlito'; src: url('./fonts/Carlito-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Century Gothic'; src: url('./fonts/URWGothic-Book.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Comic Sans MS'; src: url('./fonts/TrebuchetMS-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Consolas'; src: url('./fonts/Consolas-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Consolas'; src: url('./fonts/Consolas-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Courier New'; src: url('./fonts/CourierNew-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Courier New'; src: url('./fonts/CourierNew-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Futura'; src: url('./fonts/URWGothic-Demi.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Garamond'; src: url('./fonts/Garamond-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Garamond'; src: url('./fonts/Garamond-Bold.otf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Georgia'; src: url('./fonts/Georgia-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Georgia'; src: url('./fonts/Georgia-Bold.otf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Helvetica'; src: url('./fonts/Helvetica-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Helvetica'; src: url('./fonts/Helvetica-Bold.otf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Helvetica Neue'; src: url('./fonts/Helvetica-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Impact'; src: url('./fonts/Impact-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Inter'; src: url('./fonts/Inter-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Inter'; src: url('./fonts/Inter-Bold.otf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Lato'; src: url('./fonts/Roboto-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Liberation Mono'; src: url('./fonts/LiberationMono-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Liberation Sans'; src: url('./fonts/LiberationSans-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Liberation Serif'; src: url('./fonts/LiberationSerif-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Merriweather'; src: url('./fonts/URWBookman-Light.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Montserrat'; src: url('./fonts/URWGothic-Demi.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Open Sans'; src: url('./fonts/SegoeUI-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Oswald'; src: url('./fonts/Impact-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Palatino Linotype'; src: url('./fonts/PalatinoLinotype-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Playfair Display'; src: url('./fonts/C059-Roman.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Poppins'; src: url('./fonts/URWGothic-Book.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Raleway'; src: url('./fonts/Inter-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Roboto'; src: url('./fonts/Roboto-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Roboto'; src: url('./fonts/Roboto-Bold.ttf'); font-weight: 700; font-style: normal; }
    @font-face { font-family: 'Segoe UI'; src: url('./fonts/SegoeUI-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Tahoma'; src: url('./fonts/Tahoma-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Times New Roman'; src: url('./fonts/TimesNewRoman-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Trebuchet MS'; src: url('./fonts/TrebuchetMS-Regular.otf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Ubuntu'; src: url('./fonts/Roboto-Regular.ttf'); font-weight: 400; font-style: normal; }
    @font-face { font-family: 'Verdana'; src: url('./fonts/Verdana-Regular.ttf'); font-weight: 400; font-style: normal; }
"""

DOCBREAK_MODULE_SCRIPT = """  <script type="module">
    import init, * as bindings from './wordcraft-web-8edbd1aaf3363941.js';

    const BUNDLED_FONTS = [
      { file: 'Arial-Regular.ttf', family: 'Arial', fullName: 'Arial', postscriptName: 'Arial-Regular', style: 'Regular' },
      { file: 'Carlito-Regular.ttf', family: 'Aptos', fullName: 'Aptos', postscriptName: 'Aptos-Regular', style: 'Regular', rewriteName: true },
      { file: 'Garamond-Regular.otf', family: 'Baskerville', fullName: 'Baskerville', postscriptName: 'Baskerville-Regular', style: 'Regular', rewriteName: true },
      { file: 'P052-Roman.otf', family: 'Book Antiqua', fullName: 'Book Antiqua', postscriptName: 'BookAntiqua-Regular', style: 'Regular', rewriteName: true },
      { file: 'BookmanOldStyle-Regular.otf', family: 'Bookman Old Style', fullName: 'Bookman Old Style', postscriptName: 'BookmanOldStyle-Regular', style: 'Regular' },
      { file: 'Caladea-Regular.ttf', family: 'Caladea', fullName: 'Caladea Regular', postscriptName: 'Caladea-Regular', style: 'Regular' },
      { file: 'Carlito-Regular.ttf', family: 'Calibri', fullName: 'Calibri', postscriptName: 'Calibri-Regular', style: 'Regular', rewriteName: true },
      { file: 'Caladea-Regular.ttf', family: 'Cambria', fullName: 'Cambria', postscriptName: 'Cambria-Regular', style: 'Regular', rewriteName: true },
      { file: 'Tahoma-Regular.ttf', family: 'Candara', fullName: 'Candara', postscriptName: 'Candara-Regular', style: 'Regular', rewriteName: true },
      { file: 'Carlito-Regular.ttf', family: 'Carlito', fullName: 'Carlito Regular', postscriptName: 'Carlito-Regular', style: 'Regular' },
      { file: 'URWGothic-Book.otf', family: 'Century Gothic', fullName: 'Century Gothic', postscriptName: 'CenturyGothic-Regular', style: 'Regular', rewriteName: true },
      { file: 'TrebuchetMS-Regular.otf', family: 'Comic Sans MS', fullName: 'Comic Sans MS', postscriptName: 'ComicSansMS-Regular', style: 'Regular', rewriteName: true },
      { file: 'Consolas-Regular.ttf', family: 'Consolas', fullName: 'Consolas', postscriptName: 'Consolas-Regular', style: 'Regular' },
      { file: 'CourierNew-Regular.ttf', family: 'Courier New', fullName: 'Courier New', postscriptName: 'CourierNew-Regular', style: 'Regular' },
      { file: 'URWGothic-Demi.otf', family: 'Futura', fullName: 'Futura', postscriptName: 'Futura-Regular', style: 'Regular', rewriteName: true },
      { file: 'Garamond-Regular.otf', family: 'Garamond', fullName: 'Garamond', postscriptName: 'Garamond-Regular', style: 'Regular' },
      { file: 'Georgia-Regular.otf', family: 'Georgia', fullName: 'Georgia', postscriptName: 'Georgia-Regular', style: 'Regular' },
      { file: 'Helvetica-Regular.otf', family: 'Helvetica', fullName: 'Helvetica', postscriptName: 'Helvetica-Regular', style: 'Regular' },
      { file: 'Helvetica-Regular.otf', family: 'Helvetica Neue', fullName: 'Helvetica Neue', postscriptName: 'HelveticaNeue-Regular', style: 'Regular', rewriteName: true },
      { file: 'Impact-Regular.otf', family: 'Impact', fullName: 'Impact', postscriptName: 'Impact-Regular', style: 'Regular' },
      { file: 'Inter-Regular.otf', family: 'Inter', fullName: 'Inter', postscriptName: 'Inter-Regular', style: 'Regular' },
      { file: 'Roboto-Regular.ttf', family: 'Lato', fullName: 'Lato', postscriptName: 'Lato-Regular', style: 'Regular', rewriteName: true },
      { file: 'LiberationMono-Regular.ttf', family: 'Liberation Mono', fullName: 'Liberation Mono Regular', postscriptName: 'LiberationMono-Regular', style: 'Regular' },
      { file: 'LiberationSans-Regular.ttf', family: 'Liberation Sans', fullName: 'Liberation Sans Regular', postscriptName: 'LiberationSans-Regular', style: 'Regular' },
      { file: 'LiberationSerif-Regular.ttf', family: 'Liberation Serif', fullName: 'Liberation Serif Regular', postscriptName: 'LiberationSerif-Regular', style: 'Regular' },
      { file: 'URWBookman-Light.otf', family: 'Merriweather', fullName: 'Merriweather', postscriptName: 'Merriweather-Regular', style: 'Regular', rewriteName: true },
      { file: 'URWGothic-Demi.otf', family: 'Montserrat', fullName: 'Montserrat', postscriptName: 'Montserrat-Regular', style: 'Regular', rewriteName: true },
      { file: 'SegoeUI-Regular.otf', family: 'Open Sans', fullName: 'Open Sans', postscriptName: 'OpenSans-Regular', style: 'Regular', rewriteName: true },
      { file: 'Impact-Regular.otf', family: 'Oswald', fullName: 'Oswald', postscriptName: 'Oswald-Regular', style: 'Regular', rewriteName: true },
      { file: 'PalatinoLinotype-Regular.otf', family: 'Palatino Linotype', fullName: 'Palatino Linotype', postscriptName: 'PalatinoLinotype-Regular', style: 'Regular' },
      { file: 'C059-Roman.otf', family: 'Playfair Display', fullName: 'Playfair Display', postscriptName: 'PlayfairDisplay-Regular', style: 'Regular', rewriteName: true },
      { file: 'URWGothic-Book.otf', family: 'Poppins', fullName: 'Poppins', postscriptName: 'Poppins-Regular', style: 'Regular', rewriteName: true },
      { file: 'Inter-Regular.otf', family: 'Raleway', fullName: 'Raleway', postscriptName: 'Raleway-Regular', style: 'Regular', rewriteName: true },
      { file: 'Roboto-Regular.ttf', family: 'Roboto', fullName: 'Roboto', postscriptName: 'Roboto-Regular', style: 'Regular' },
      { file: 'SegoeUI-Regular.otf', family: 'Segoe UI', fullName: 'Segoe UI', postscriptName: 'SegoeUI-Regular', style: 'Regular' },
      { file: 'Tahoma-Regular.ttf', family: 'Tahoma', fullName: 'Tahoma', postscriptName: 'Tahoma-Regular', style: 'Regular' },
      { file: 'TimesNewRoman-Regular.ttf', family: 'Times New Roman', fullName: 'Times New Roman', postscriptName: 'TimesNewRoman-Regular', style: 'Regular' },
      { file: 'TrebuchetMS-Regular.otf', family: 'Trebuchet MS', fullName: 'Trebuchet MS', postscriptName: 'TrebuchetMS-Regular', style: 'Regular' },
      { file: 'Roboto-Regular.ttf', family: 'Ubuntu', fullName: 'Ubuntu', postscriptName: 'Ubuntu-Regular', style: 'Regular', rewriteName: true },
      { file: 'Verdana-Regular.ttf', family: 'Verdana', fullName: 'Verdana', postscriptName: 'Verdana-Regular', style: 'Regular' }
    ];

    function fetchBinaryAsset(url) {
      if (window.location.protocol !== 'file:') {
        return fetch(url).then(function (r) {
          if (!r.ok) throw new Error('HTTP ' + r.status);
          return r.arrayBuffer();
        });
      }
      return new Promise(function (resolve, reject) {
        const xhr = new XMLHttpRequest();
        xhr.open('GET', url, true);
        xhr.responseType = 'arraybuffer';
        xhr.onload = function () {
          if ((xhr.status === 200 || xhr.status === 0) && xhr.response && xhr.response.byteLength > 0) {
            resolve(xhr.response);
          } else {
            reject(new Error('Failed to load asset ' + url));
          }
        };
        xhr.onerror = function () { reject(new Error('XHR error ' + url)); };
        xhr.send();
      });
    }

    function encodeAsciiBytes(str) {
      const b = new Uint8Array(str.length);
      for (let i = 0; i < str.length; i++) b[i] = str.charCodeAt(i) & 0x7f;
      return b;
    }

    function encodeUtf16BeBytes(str) {
      const b = new Uint8Array(str.length * 2);
      for (let i = 0; i < str.length; i++) {
        const c = str.charCodeAt(i);
        b[i * 2] = (c >>> 8) & 0xff;
        b[i * 2 + 1] = c & 0xff;
      }
      return b;
    }

    function rewriteFontNameTable(srcU8, familyName, styleName) {
      styleName = styleName || 'Regular';
      const fullName = styleName === 'Regular' ? familyName : (familyName + ' ' + styleName);
      const psName = (familyName + '-' + styleName).replace(/[^A-Za-z0-9-]/g, '');
      const numTables = (srcU8[4] << 8) | srcU8[5];
      const specs = [
        [1, 0, 0, 1, encodeAsciiBytes(familyName)],
        [1, 0, 0, 2, encodeAsciiBytes(styleName)],
        [1, 0, 0, 3, encodeAsciiBytes(psName)],
        [1, 0, 0, 4, encodeAsciiBytes(fullName)],
        [1, 0, 0, 6, encodeAsciiBytes(psName)],
        [3, 1, 0x0409, 1, encodeUtf16BeBytes(familyName)],
        [3, 1, 0x0409, 2, encodeUtf16BeBytes(styleName)],
        [3, 1, 0x0409, 3, encodeUtf16BeBytes(psName)],
        [3, 1, 0x0409, 4, encodeUtf16BeBytes(fullName)],
        [3, 1, 0x0409, 6, encodeUtf16BeBytes(psName)],
        [3, 1, 0x0409, 16, encodeUtf16BeBytes(familyName)],
        [3, 1, 0x0409, 17, encodeUtf16BeBytes(styleName)]
      ];
      let poolLen = 0;
      for (let i = 0; i < specs.length; i++) poolLen += specs[i][4].length;
      const hdrLen = 6 + specs.length * 12;
      const nameTbl = new Uint8Array(hdrLen + poolLen);
      const dv = new DataView(nameTbl.buffer);
      dv.setUint16(0, 0, false);
      dv.setUint16(2, specs.length, false);
      dv.setUint16(4, hdrLen, false);
      let sOff = 0;
      for (let i = 0; i < specs.length; i++) {
        const s = specs[i];
        const rPos = 6 + i * 12;
        dv.setUint16(rPos, s[0], false);
        dv.setUint16(rPos + 2, s[1], false);
        dv.setUint16(rPos + 4, s[2], false);
        dv.setUint16(rPos + 6, s[3], false);
        dv.setUint16(rPos + 8, s[4].length, false);
        dv.setUint16(rPos + 10, sOff, false);
        nameTbl.set(s[4], hdrLen + sOff);
        sOff += s[4].length;
      }
      const alignedOrigLen = (srcU8.length + 3) & ~3;
      const alignedNewLen = (alignedOrigLen + nameTbl.length + 3) & ~3;
      const out = new Uint8Array(alignedNewLen);
      out.set(srcU8, 0);
      out.set(nameTbl, alignedOrigLen);
      const outDv = new DataView(out.buffer);
      let csum = 0;
      for (let p = alignedOrigLen; p < alignedNewLen; p += 4) {
        csum = (csum + outDv.getUint32(p, false)) >>> 0;
      }
      for (let i = 0; i < numTables; i++) {
        const recPos = 12 + i * 16;
        if (out[recPos] === 0x6e && out[recPos + 1] === 0x61 && out[recPos + 2] === 0x6d && out[recPos + 3] === 0x65) {
          outDv.setUint32(recPos + 4, csum, false);
          outDv.setUint32(recPos + 8, alignedOrigLen, false);
          outDv.setUint32(recPos + 12, nameTbl.length, false);
          break;
        }
      }
      return out;
    }

    const rawFileBuffers = new Map();
    const resolvedFontBuffers = new Map();

    async function getFontBytesForEntry(f) {
      let resolved = resolvedFontBuffers.get(f.family);
      if (resolved) return resolved;
      let raw = rawFileBuffers.get(f.file);
      if (!raw) {
        const ab = await fetchBinaryAsset('./fonts/' + f.file);
        raw = new Uint8Array(ab);
        rawFileBuffers.set(f.file, raw);
      }
      resolved = f.rewriteName ? rewriteFontNameTable(raw, f.family, f.style) : raw;
      resolvedFontBuffers.set(f.family, resolved);
      return resolved;
    }

    window.queryLocalFonts = async function () {
      const items = [];
      for (const f of BUNDLED_FONTS) {
        items.push({
          family: f.family,
          fullName: f.fullName,
          postscriptName: f.postscriptName,
          style: f.style,
          blob: async function () {
            const u8 = await getFontBytesForEntry(f);
            const b = new Blob([u8], { type: 'font/ttf' });
            b.arrayBuffer = function () { return Promise.resolve(u8.buffer.slice(u8.byteOffset, u8.byteOffset + u8.byteLength)); };
            return b;
          }
        });
      }
      return items;
    };

    async function ensureWordcraftFontsSeeded() {
      try {
        if (!window.indexedDB) return;
        const db = await new Promise(function (resolve, reject) {
          const req = window.indexedDB.open('wordcraft', 1);
          req.onupgradeneeded = function () {
            const d = req.result;
            if (!d.objectStoreNames.contains('fonts')) {
              d.createObjectStore('fonts');
            }
          };
          req.onsuccess = function () { resolve(req.result); };
          req.onerror = function () { reject(req.error); };
        });
        const existingKeys = await new Promise(function (resolve) {
          try {
            const tx = db.transaction('fonts', 'readonly');
            const req = tx.objectStore('fonts').getAllKeys();
            req.onsuccess = function () { resolve(req.result || []); };
            req.onerror = function () { resolve([]); };
          } catch (_) { resolve([]); }
        });
        if (existingKeys.length >= 40 && localStorage.getItem('ob_wordcraft_fonts_seeded_v3') === '1') {
          db.close();
          return;
        }
        const uniqueFiles = Array.from(new Set(BUNDLED_FONTS.map(function (f) { return f.file; })));
        await Promise.all(uniqueFiles.map(function (file) {
          return fetchBinaryAsset('./fonts/' + file).then(function (ab) {
            rawFileBuffers.set(file, new Uint8Array(ab));
          }).catch(function () {});
        }));
        const entriesToPut = [];
        for (const f of BUNDLED_FONTS) {
          try {
            const u8 = await getFontBytesForEntry(f);
            if (u8 && u8.byteLength > 0) {
              entriesToPut.push([f.postscriptName + '.ttf', u8]);
            }
          } catch (_) {}
        }
        if (entriesToPut.length > 0) {
          await new Promise(function (resolve) {
            try {
              const tx = db.transaction('fonts', 'readwrite');
              const store = tx.objectStore('fonts');
              for (const [k, v] of entriesToPut) {
                store.put(v, k);
              }
              tx.oncomplete = function () {
                localStorage.setItem('ob_wordcraft_fonts_seeded_v3', '1');
                resolve();
              };
              tx.onerror = function () { resolve(); };
            } catch (_) { resolve(); }
          });
        }
        db.close();
      } catch (e) {
        console.warn('ensureWordcraftFontsSeeded warning:', e);
      }
    }

    const bootParams = new URLSearchParams(window.location.search);
    const bootPid = bootParams.get("projectId");
    const initialProjectPromise = (bootPid && window.OfficeBreakShared)
      ? Promise.all([
          window.OfficeBreakShared.getProjectMeta(bootPid),
          window.OfficeBreakShared.getProjectPayload(bootPid)
        ]).catch(function () { return [null, null]; })
      : Promise.resolve([null, null]);

    const [wasmSource] = await Promise.all([
      fetchBinaryAsset('./wordcraft-web-8edbd1aaf3363941_bg.wasm?v=1.9.0'),
      ensureWordcraftFontsSeeded()
    ]);
    const wasm = await init({ module_or_path: wasmSource });
    window.__wcWasm = wasm;

    window.__wcInjectPopularFonts = function() {
      try {
        const u8 = new Uint8Array(wasm.memory.buffer);
        const u32 = new Uint32Array(wasm.memory.buffer);
        const oldLen = u32[0xed8c24 >> 2];
        const oldPtr = u32[0xed8c20 >> 2];
        if (oldLen < 5 || !oldPtr) return false;
        const dec = new TextDecoder();
        const enc = new TextEncoder();
        const byFam = new Map();
        for (let i = 0; i < oldLen; i++) {
          const arc = u32[(oldPtr >> 2) + i];
          const sPtr = u32[(arc + 2112) >> 2];
          const sLen = u32[(arc + 2116) >> 2];
          if (sLen > 0 && sLen < 64 && sPtr > 0x10000) {
            const fam = dec.decode(u8.subarray(sPtr, sPtr + sLen));
            if (!byFam.has(fam)) byFam.set(fam, []);
            byFam.get(fam).push(arc);
          }
        }
        const ALIAS_DONORS = [
          ["Arial", "Arial", "Source Sans 3"],
          ["Aptos", "Carlito", "Source Sans 3"],
          ["Baskerville", "Garamond", "Source Serif 4"],
          ["Book Antiqua", "Palatino Linotype", "Source Serif 4"],
          ["Bookman Old Style", "Bookman Old Style", "Source Serif 4"],
          ["Caladea", "Caladea", "Source Serif 4"],
          ["Calibri", "Carlito", "Source Sans 3"],
          ["Cambria", "Caladea", "Source Serif 4"],
          ["Candara", "Tahoma", "Source Sans 3"],
          ["Carlito", "Carlito", "Source Sans 3"],
          ["Century Gothic", "Trebuchet MS", "Source Sans 3"],
          ["Comic Sans MS", "Trebuchet MS", "Source Sans 3"],
          ["Consolas", "Consolas", "JetBrains Mono"],
          ["Courier New", "Courier New", "JetBrains Mono"],
          ["Futura", "Trebuchet MS", "Source Sans 3"],
          ["Garamond", "Garamond", "Source Serif 4"],
          ["Georgia", "Georgia", "Source Serif 4"],
          ["Helvetica", "Helvetica", "Source Sans 3"],
          ["Helvetica Neue", "Helvetica", "Source Sans 3"],
          ["Impact", "Impact", "Source Sans 3"],
          ["Inter", "Inter", "Source Sans 3"],
          ["Lato", "Roboto", "Source Sans 3"],
          ["Liberation Mono", "Liberation Mono", "JetBrains Mono"],
          ["Liberation Sans", "Liberation Sans", "Source Sans 3"],
          ["Liberation Serif", "Liberation Serif", "Source Serif 4"],
          ["Merriweather", "Georgia", "Source Serif 4"],
          ["Montserrat", "Verdana", "Source Sans 3"],
          ["Open Sans", "Segoe UI", "Source Sans 3"],
          ["Oswald", "Impact", "Source Sans 3"],
          ["Palatino Linotype", "Palatino Linotype", "Source Serif 4"],
          ["Playfair Display", "Bookman Old Style", "Source Serif 4"],
          ["Poppins", "Tahoma", "Source Sans 3"],
          ["Raleway", "Inter", "Source Sans 3"],
          ["Roboto", "Roboto", "Source Sans 3"],
          ["Segoe UI", "Segoe UI", "Source Sans 3"],
          ["Tahoma", "Tahoma", "Source Sans 3"],
          ["Times New Roman", "Times New Roman", "Source Serif 4"],
          ["Trebuchet MS", "Trebuchet MS", "Source Sans 3"],
          ["Ubuntu", "Roboto", "Source Sans 3"],
          ["Verdana", "Verdana", "Source Sans 3"]
        ];
        function cloneArc(srcArc, famStr) {
          const famBytes = enc.encode(famStr);
          const strPtr = wasm.__wbindgen_malloc(famBytes.length, 1);
          const arcPtr = wasm.__wbindgen_malloc(2224, 8);
          const curU8 = new Uint8Array(wasm.memory.buffer);
          const curU32 = new Uint32Array(wasm.memory.buffer);
          curU8.set(famBytes, strPtr);
          curU8.set(curU8.subarray(srcArc, srcArc + 2224), arcPtr);
          curU32[arcPtr >> 2] = 100;
          curU32[(arcPtr + 4) >> 2] = 100;
          curU32[(arcPtr + 2108) >> 2] = famBytes.length;
          curU32[(arcPtr + 2112) >> 2] = strPtr;
          curU32[(arcPtr + 2116) >> 2] = famBytes.length;
          if (curU32[(arcPtr + 2140) >> 2] > 0) {
            curU32[(arcPtr + 2132) >> 2] = famBytes.length;
            curU32[(arcPtr + 2136) >> 2] = strPtr;
            curU32[(arcPtr + 2140) >> 2] = famBytes.length;
          }
          return arcPtr;
        }
        const newArcs = [];
        for (let i = 0; i < oldLen; i++) {
          newArcs.push(new Uint32Array(wasm.memory.buffer)[(oldPtr >> 2) + i]);
        }
        let addedCount = 0;
        for (const [fam, donorFam, fallbackFam] of ALIAS_DONORS) {
          if (byFam.has(fam)) continue;
          const donors = byFam.get(donorFam) || byFam.get(fallbackFam) || [newArcs[0]];
          for (const dArc of donors) {
            newArcs.push(cloneArc(dArc, fam));
            addedCount++;
          }
        }
        if (addedCount > 0) {
          const vecPtr = wasm.__wbindgen_malloc(newArcs.length * 4, 4);
          const finalU8 = new Uint8Array(wasm.memory.buffer);
          const finalU32 = new Uint32Array(wasm.memory.buffer);
          for (let i = 0; i < newArcs.length; i++) {
            finalU32[(vecPtr >> 2) + i] = newArcs[i];
          }
          finalU32[0xed8c1c >> 2] = newArcs.length;
          finalU32[0xed8c20 >> 2] = vecPtr;
          finalU32[0xed8c24 >> 2] = newArcs.length;
          const ctrlPtr = finalU32[0xed8c30 >> 2];
          const bucketMask = finalU32[0xed8c34 >> 2];
          if (bucketMask > 0 && ctrlPtr > 0) {
            finalU8.fill(0xff, ctrlPtr, ctrlPtr + bucketMask + 9);
            finalU32[0xed8c38 >> 2] = (bucketMask < 8) ? bucketMask : (((bucketMask + 1) >>> 3) * 7);
          }
          finalU32[0xed8c3c >> 2] = 0;
          finalU32[0xed8cb0 >> 2] = (finalU32[0xed8cb0 >> 2] + 1) >>> 0;
        }
        if (window.wcTriggerRepaint) window.wcTriggerRepaint();
        return true;
      } catch (e) {
        console.warn("wcInjectPopularFonts error:", e);
        return false;
      }
    };

    window.wasmBindings = bindings;
    dispatchEvent(new CustomEvent("TrunkApplicationStarted", { detail: { wasm } }));

    (function waitForEframeReady() {
      const loadingEl = document.getElementById('wordcraft_loading');
      if (loadingEl) loadingEl.remove();
      [0, 30, 65, 110, 180, 280, 420, 650, 950].forEach(function (ms) {
        setTimeout(function () {
          if (window.wcTriggerRepaint) window.wcTriggerRepaint();
        }, ms);
      });
      setTimeout(function () {
        const u32 = new Uint32Array(wasm.memory.buffer);
        if (u32[0xed8c24 >> 2] < 40 && window.__wcInjectPopularFonts) {
          window.__wcInjectPopularFonts();
        }
      }, 450);
      setTimeout(async function () {
        if (window.wcFitPageToViewport) {
          window.wcFitPageToViewport(false);
        }
        if (bootPid && window.OfficeBreakShared) {
          const res = await initialProjectPromise;
          const meta = res[0];
          const payload = res[1];
          const shouldLoadSavedPayload = !!(meta && payload && payload.bytes && payload.bytes.byteLength > 0);
          if (shouldLoadSavedPayload && window.wcInjectFileIntoWordCraft) {
            await window.wcInjectFileIntoWordCraft(meta.title || "Document.docx", new Uint8Array(payload.bytes), meta.mimeType, true);
          }
          if (window.parent && window.parent !== window) {
            if (bootParams.get("print") === "1" && window.obEnterIsolatedPrintMode) { setTimeout(window.obEnterIsolatedPrintMode, 180); }
            window.parent.postMessage({ type: "ob:engine-ready", projectId: bootPid, engineType: "wordcraft" }, "*");
          }
        }
      }, 120);
    })(0);
  </script>
</body>
</html>
"""

def patch_docbreak(fname):
    p = ROOT / fname
    txt = p.read_text(encoding="utf-8")

    # 1. Inject @font-face CSS before </style>
    if "/* Bundled Local @font-face Definitions for All 40 Suite Fonts */" not in txt:
        txt = txt.replace("  </style>", FONT_FACE_CSS + "\n  </style>", 1)

    # 2. Clean up ob-font-search-input / #ob-font-search-popup references in input/pointer guards
    txt = txt.replace(" && inputs[i].id !== 'ob-font-search-input'", "")
    txt = txt.replace(" && this.id !== 'ob-font-search-input'", "")
    txt = txt.replace("if (actual && actual.id === 'ob-font-search-input') return actual;\n              ", "")
    txt = txt.replace(" || e.target.closest('#ob-font-search-popup')", "")
    txt = txt.replace("          if (isFontSearchPopupOpen()) closeFontSearchPopup();\n", "")

    # 3. Replace wcDrainFontChannel phantom tap with triggerEframeRepaint()
    txt = re.sub(
        r"window\.wcDrainFontChannel\s*=\s*function\s*\(\)\s*\{[\s\S]*?\};",
        "window.wcDrainFontChannel = function () { triggerEframeRepaint(); };",
        txt,
        count=1
    )

    # 4. Fix touchstart inFlyoutArea, touchmove scrolling threshold/zone, and touchend native dropdown handling
    txt = txt.replace(
        "if (ly > 138 && ly < (lh - 28) && !(ribbonFlyoutOpen && ly <= 260)) {",
        "if (ly > 138 && ly < (lh - 28) && !(ribbonFlyoutOpen && ly <= 440)) {"
    )
    txt = txt.replace(
        "const inFlyoutArea = ribbonFlyoutOpen && ly <= 260;",
        "const inFlyoutArea = ribbonFlyoutOpen && ly <= 440;"
    )
    old_touchmove = """          // Use a responsive 4px drag threshold when touching a picture resize/rotate handle or body!
          const dragThreshold = (startLy <= 165 || (ribbonFlyoutOpen && startLy <= 320)) ? 22 : (isOverObjectOrHandle ? 4 : 12);

          if (totalDist > dragThreshold) {
            clearLongPressTimer();
          }

          if (touchState.mode === 'tap_pending' && totalDist > dragThreshold) {
            if (touchState.isSliderDragArea) {
              touchState.mode = 'dragging_ui';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 138 && isOverObjectOrHandle) {
              touchState.mode = 'dragging_object';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 165 && totalDist > 18) {
              touchState.mode = 'scrolling';
            }
          }

          if (touchState.mode === 'scrolling') {
            const wheelX = Math.max(24, Math.min(window.innerWidth - 24, t.clientX));
            const wheelY = Math.max(110, Math.min(window.innerHeight - 36, t.clientY));
            dispatchCanvasWheel(-dx * 1.15, -dy * 1.15, false, wheelX, wheelY);"""
    new_touchmove = """          // Use a responsive 4px drag threshold when touching a picture resize/rotate handle or body, and 10px for general/dropdown scrolling!
          const dragThreshold = isOverObjectOrHandle ? 4 : 10;

          if (totalDist > dragThreshold) {
            clearLongPressTimer();
          }

          if (touchState.mode === 'tap_pending' && totalDist > dragThreshold) {
            if (touchState.isSliderDragArea) {
              touchState.mode = 'dragging_ui';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 138 && isOverObjectOrHandle && !ribbonFlyoutOpen) {
              touchState.mode = 'dragging_object';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 54) {
              touchState.mode = 'scrolling';
            }
          }

          if (touchState.mode === 'scrolling') {
            if (ribbonFlyoutOpen) lastRibbonTapTime = performance.now();
            const wheelX = Math.max(16, Math.min(window.innerWidth - 16, t.clientX));
            const wheelY = Math.max(60, Math.min(window.innerHeight - 24, t.clientY));
            dispatchCanvasWheel(-dx * 1.15, -dy * 1.15, false, wheelX, wheelY);"""
    assert old_touchmove in txt, f"old_touchmove not found in {fname}"
    txt = txt.replace(old_touchmove, new_touchmove, 1)

    old_touchend_block = """          const isTopRibbonTap = (ly <= 162);
          const isFlyoutMenuTap = (ribbonFlyoutOpen && ly > 162 && ly <= 320 && (now - lastRibbonTapTime) < 15000);

          if (isTopRibbonTap) {
            const lw = (window.innerWidth || 390) / scale;
            if (lw >= 430 && activeRibbonTab === 'home' && ly >= 72 && ly <= 106 && lx >= 140 && lx <= 285) {
              lastDocFontBoxLx = 195;
              lastDocFontBoxLy = 90;
              openFontSearchPopupAt(142 * scale, 106 * scale);
              touchState.mode = 'none';
              return;
            }
            if (ly >= 68 && ly <= 162) {"""
    new_touchend_block = """          const isTopRibbonTap = (ly <= 162);
          const isFlyoutMenuTap = (ribbonFlyoutOpen && ly > 162 && ly <= 440 && (now - lastRibbonTapTime) < 60000);

          if (isTopRibbonTap) {
            if (ly >= 68 && ly <= 162) {"""
    assert old_touchend_block in txt, f"old_touchend_block not found in {fname}"
    txt = txt.replace(old_touchend_block, new_touchend_block, 1)

    old_flyout_font = """          } else if (isFlyoutMenuTap) {
            lastRibbonTapTime = now;
            if (activeRibbonTab === 'home' && lastRibbonGroupTapped === 'font' && ly >= 164 && ly <= 204 && lx >= 8 && lx <= 205) {
              lastDocFontBoxLx = 65;
              lastDocFontBoxLy = 182;
              openFontSearchPopupAt(12 * scale, 200 * scale);
              touchState.mode = 'none';
              return;
            }"""
    new_flyout_font = """          } else if (isFlyoutMenuTap) {
            lastRibbonTapTime = now;"""
    assert old_flyout_font in txt, f"old_flyout_font not found in {fname}"
    txt = txt.replace(old_flyout_font, new_flyout_font, 1)

    txt = txt.replace(
        "if (isTopRibbonTap && ly >= 68 && ly <= 162) {\n              scheduleAutoSave();\n            }",
        "if ((isTopRibbonTap && ly >= 68 && ly <= 162) || isFlyoutMenuTap) {\n              scheduleAutoSave();\n            }"
    )

    # 5. Remove entire section 5B (from "// 5B. UNIVERSAL FONT SEARCH" up to "// 6. NATIVE ANDROID FILE SYSTEM")
    s5b_start = txt.find("      // =========================================================================\n      // 5B. UNIVERSAL FONT SEARCH")
    s6_start = txt.find("      // =========================================================================\n      // 6. NATIVE ANDROID FILE SYSTEM")
    assert s5b_start != -1 and s6_start != -1, f"Section 5B/6 markers not found in {fname}"
    replacement_5b = """      canvas.addEventListener("mouseup", function (e) {
        const scale = getUiScaleFactor();
        const lx = e.clientX / scale;
        const ly = e.clientY / scale;
        if (ly <= 162) {
          if (ly >= 68 && ly <= 162) {
            ribbonFlyoutOpen = true;
            lastRibbonTapTime = performance.now();
            if (lx >= 93 && lx < 154) lastRibbonGroupTapped = "font";
          } else if (ly >= 32 && ly <= 66) {
            if (lx >= 48 && lx < 95) activeRibbonTab = "home";
          }
        }
      });

"""
    txt = txt[:s5b_start] + replacement_5b + txt[s6_start:]

    # 6. Replace the module script at the bottom
    mod_start = txt.find('  <script type="module">')
    assert mod_start != -1, f"Module script not found in {fname}"
    txt = txt[:mod_start] + DOCBREAK_MODULE_SCRIPT

    assert "ob-font-search" not in txt, f"ob-font-search still present in {fname}"
    assert "openFontSearchPopupAt" not in txt, f"openFontSearchPopupAt still present in {fname}"
    p.write_text(txt, encoding="utf-8")
    print(f"Patched {fname} successfully!")

def patch_gridcraft():
    p = ROOT / "gridcraft-engine.html"
    txt = p.read_text(encoding="utf-8")

    if "/* Bundled Local @font-face Definitions for All 40 Suite Fonts */" not in txt:
        txt = txt.replace("  </style>", FONT_FACE_CSS + "\n  </style>", 1)

    txt = txt.replace(" && inputs[i].id !== 'ob-font-search-input'", "")
    txt = txt.replace(" && this.id !== 'ob-font-search-input'", "")
    txt = txt.replace("if (actual && actual.id === 'ob-font-search-input') return actual;\n              ", "")
    txt = txt.replace(" || e.target.closest('#ob-font-search-popup')", "")
    txt = txt.replace("const inFlyoutArea = ribbonFlyoutOpen && ly <= 260;", "const inFlyoutArea = ribbonFlyoutOpen && ly <= 440;")

    old_touchmove = """          // Allow generous 22px tap tolerance in the Ribbon / Flyout zone so taps never turn into scroll/drag!
          const dragThreshold = (startLy <= 165 || (ribbonFlyoutOpen && startLy <= 320)) ? 22 : 12;

          if (totalDist > dragThreshold) {
            clearLongPressTimer();
          }

          if (touchState.mode === 'tap_pending' && totalDist > dragThreshold) {
            if (touchState.isSliderDragArea) {
              touchState.mode = 'dragging_ui';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 165) {
              touchState.mode = 'scrolling';
            }
          }

          if (touchState.mode === 'scrolling') {
            const wheelX = Math.max(24, Math.min(window.innerWidth - 24, t.clientX));
            const wheelY = Math.max(110, Math.min(window.innerHeight - 36, t.clientY));
            dispatchCanvasWheel(-dx * 1.15, -dy * 1.15, false, wheelX, wheelY);"""
    new_touchmove = """          const dragThreshold = 10;

          if (totalDist > dragThreshold) {
            clearLongPressTimer();
          }

          if (touchState.mode === 'tap_pending' && totalDist > dragThreshold) {
            if (touchState.isSliderDragArea) {
              touchState.mode = 'dragging_ui';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 54) {
              touchState.mode = 'scrolling';
            }
          }

          if (touchState.mode === 'scrolling') {
            if (ribbonFlyoutOpen) lastRibbonTapTime = performance.now();
            const wheelX = Math.max(16, Math.min(window.innerWidth - 16, t.clientX));
            const wheelY = Math.max(60, Math.min(window.innerHeight - 24, t.clientY));
            dispatchCanvasWheel(-dx * 1.15, -dy * 1.15, false, wheelX, wheelY);"""
    assert old_touchmove in txt, "old_touchmove not found in gridcraft-engine.html"
    txt = txt.replace(old_touchmove, new_touchmove, 1)

    old_touchend = """          if (isFontSearchPopupOpen()) closeFontSearchPopup();
          if (performance.now() > suppressFontPopupUntil && ly >= 70 && ly <= 108 && lx >= 92 && lx <= 220) {
            openFontSearchPopupAt(100 * scale, 104 * scale);
            touchState.mode = 'none';
            return;
          }
          const isTopRibbonTap = (ly <= 160);
          const isFlyoutMenuTap = false;
          ribbonFlyoutOpen = false;"""
    new_touchend = """          const isTopRibbonTap = (ly <= 108);
          const isFlyoutMenuTap = (ribbonFlyoutOpen && ly > 108 && ly <= 440 && (now - lastRibbonTapTime) < 60000);"""
    assert old_touchend in txt, "old_touchend not found in gridcraft-engine.html"
    txt = txt.replace(old_touchend, new_touchend, 1)

    txt = txt.replace(
        "          } else if (isFlyoutMenuTap) {\n            // Native egui button click handles alignment directly without double-toggling\n            // Keep flyout state active briefly in case user tapped a sub-dropdown inside the flyout\n            lastRibbonTapTime = now;",
        "          } else if (isFlyoutMenuTap) {\n            ribbonFlyoutOpen = false;\n            lastRibbonTapTime = now;"
    )
    txt = txt.replace(
        "const isPageTap = (!isTopRibbonTap && ly > 104 && ly < (lh - 28) && (now - lastKbLockToggleTime) > 350);",
        "const isPageTap = (!isTopRibbonTap && !isFlyoutMenuTap && ly > 108 && ly < (lh - 28) && (now - lastKbLockToggleTime) > 350);"
    )

    s5b_start = txt.find("      // =========================================================================\n      // 5B. UNIVERSAL FONT SEARCH")
    s6_start = txt.find("      // =========================================================================\n      // 6. NATIVE ANDROID FILE SYSTEM")
    assert s5b_start != -1 and s6_start != -1, "Section 5B/6 not found in gridcraft-engine.html"
    txt = txt[:s5b_start] + txt[s6_start:]

    txt = txt.replace("gridcraft-web-32ffbcd5056039fd_bg.wasm?v=1.8.0", "gridcraft-web-32ffbcd5056039fd_bg.wasm?v=1.9.0")
    assert "ob-font-search" not in txt
    assert "openFontSearchPopupAt" not in txt
    p.write_text(txt, encoding="utf-8")
    print("Patched gridcraft-engine.html successfully!")

def patch_deckcraft():
    p = ROOT / "deckcraft-engine.html"
    txt = p.read_text(encoding="utf-8")

    if "/* Bundled Local @font-face Definitions for All 40 Suite Fonts */" not in txt:
        txt = txt.replace("  </style>", FONT_FACE_CSS + "\n  </style>", 1)

    txt = txt.replace(" && inputs[i].id !== 'ob-font-search-input'", "")
    txt = txt.replace(" && this.id !== 'ob-font-search-input'", "")
    txt = txt.replace("if (actual && actual.id === 'ob-font-search-input') return actual;\n              ", "")
    txt = txt.replace(" || e.target.closest('#ob-font-search-popup')", "")
    txt = txt.replace("if (ly > 96 && ly < (lh - 28) && !(ribbonFlyoutOpen && ly <= 260)) {", "if (ly > 96 && ly < (lh - 28) && !(ribbonFlyoutOpen && ly <= 440)) {")
    txt = txt.replace("const inFlyoutArea = ribbonFlyoutOpen && ly <= 260;", "const inFlyoutArea = ribbonFlyoutOpen && ly <= 440;")

    old_touchmove = """          // Use a responsive 4px drag threshold when touching a picture resize/rotate handle or body!
          const dragThreshold = (startLy <= 165 || (ribbonFlyoutOpen && startLy <= 320)) ? 22 : (isOverObjectOrHandle ? 4 : 12);

          if (totalDist > dragThreshold) {
            clearLongPressTimer();
          }

          if (touchState.mode === 'tap_pending' && totalDist > dragThreshold) {
            if (touchState.isSliderDragArea) {
              touchState.mode = 'dragging_ui';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 96 && isOverObjectOrHandle) {
              touchState.mode = 'dragging_object';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 165 && totalDist > 18) {
              touchState.mode = 'scrolling';
            }
          }

          if (touchState.mode === 'scrolling') {
            const wheelX = Math.max(24, Math.min(window.innerWidth - 24, t.clientX));
            const wheelY = Math.max(110, Math.min(window.innerHeight - 36, t.clientY));
            dispatchCanvasWheel(-dx * 1.15, -dy * 1.15, false, wheelX, wheelY);"""
    new_touchmove = """          const dragThreshold = isOverObjectOrHandle ? 4 : 10;

          if (totalDist > dragThreshold) {
            clearLongPressTimer();
          }

          if (touchState.mode === 'tap_pending' && totalDist > dragThreshold) {
            if (touchState.isSliderDragArea) {
              touchState.mode = 'dragging_ui';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 96 && isOverObjectOrHandle && !ribbonFlyoutOpen) {
              touchState.mode = 'dragging_object';
              dispatchPointerDownAndMove(touchState.startX, touchState.startY);
            } else if (startLy > 54) {
              touchState.mode = 'scrolling';
            }
          }

          if (touchState.mode === 'scrolling') {
            if (ribbonFlyoutOpen) lastRibbonTapTime = performance.now();
            const wheelX = Math.max(16, Math.min(window.innerWidth - 16, t.clientX));
            const wheelY = Math.max(60, Math.min(window.innerHeight - 24, t.clientY));
            dispatchCanvasWheel(-dx * 1.15, -dy * 1.15, false, wheelX, wheelY);"""
    assert old_touchmove in txt, "old_touchmove not found in deckcraft-engine.html"
    txt = txt.replace(old_touchmove, new_touchmove, 1)

    old_touchend = """          if (isFontSearchPopupOpen()) closeFontSearchPopup();
            if (performance.now() > suppressFontPopupUntil && ly >= 54 && ly <= 96 && lx >= 290 && lx <= 458) {
            openFontSearchPopupAt(245 * scale * scale, 96 * scale);
            touchState.mode = 'none';
            return;
          }
          const isTopRibbonTap = (ly <= 96);
          const isFlyoutMenuTap = false;
          ribbonFlyoutOpen = false;

          if (isTopRibbonTap) {
            if (ly >= 68 && ly <= 162) {"""
    new_touchend = """          const isTopRibbonTap = (ly <= 96);
          const isFlyoutMenuTap = (ribbonFlyoutOpen && ly > 96 && ly <= 440 && (now - lastRibbonTapTime) < 60000);

          if (isTopRibbonTap) {
            if (ly >= 50 && ly <= 96) {"""
    assert old_touchend in txt, "old_touchend not found in deckcraft-engine.html"
    txt = txt.replace(old_touchend, new_touchend, 1)

    txt = txt.replace(
        "          } else if (isFlyoutMenuTap) {\n            // Native egui button click handles alignment directly without double-toggling\n            // Keep flyout state active briefly in case user tapped a sub-dropdown inside the flyout\n            lastRibbonTapTime = now;",
        "          } else if (isFlyoutMenuTap) {\n            ribbonFlyoutOpen = false;\n            lastRibbonTapTime = now;"
    )
    txt = txt.replace(
        "const isPageTap = (!isTopRibbonTap && ly > 96 && ly < (lh - 28) && (now - lastKbLockToggleTime) > 350);",
        "const isPageTap = (!isTopRibbonTap && !isFlyoutMenuTap && ly > 96 && ly < (lh - 28) && (now - lastKbLockToggleTime) > 350);"
    )

    s5b_start = txt.find("      // =========================================================================\n      // 5B. UNIVERSAL FONT SEARCH")
    keep_start = txt.find("      var obSelectedShapesLenIdx = 0;")
    s6_start = txt.find("      // =========================================================================\n      // 6. NATIVE ANDROID FILE SYSTEM")
    fn_sel_start = txt.find("      function hoverAndTapDeck(x, y, onDone) {")
    assert s5b_start != -1 and keep_start != -1 and fn_sel_start != -1 and s6_start != -1, "Section 5B markers not found in deckcraft-engine.html"
    txt = txt[:s5b_start] + txt[keep_start:fn_sel_start] + "\n" + txt[s6_start:]

    old_deck_font_init = """    try {
      const u8 = new Uint8Array(wasm.memory.buffer);
      const u32 = new Uint32Array(wasm.memory.buffer);
      const facesPtr = u32[0x586c00 >> 2];
      const facesLen = u32[0x586c04 >> 2];
      if (facesPtr && facesLen >= 37) {
        const monoArc = u32[(facesPtr >> 2) + 36];
        for (const idx of [14, 15]) {
          const dstArc = u32[(facesPtr >> 2) + idx];
          u8.set(u8.subarray(monoArc + 8, monoArc + 2108), dstArc + 8);
          u8.set(u8.subarray(monoArc + 2164, monoArc + 2192), dstArc + 2164);
        }
      }
    } catch (_) {}"""
    new_deck_font_init = """    try {
      const u8 = new Uint8Array(wasm.memory.buffer);
      const u32 = new Uint32Array(wasm.memory.buffer);
      const facesPtr = u32[0x586c00 >> 2];
      const facesLen = u32[0x586c04 >> 2];
      if (facesPtr && facesLen >= 37) {
        const monoArc = u32[(facesPtr >> 2) + 36];
        for (const idx of [14, 15]) {
          const dstArc = u32[(facesPtr >> 2) + idx];
          u8.set(u8.subarray(monoArc + 8, monoArc + 2108), dstArc + 8);
          u8.set(u8.subarray(monoArc + 2164, monoArc + 2192), dstArc + 2164);
        }
        const enc = new TextEncoder();
        const extraDeckFamilies = [
          ["Bookman Old Style", 5],
          ["Caladea", 12],
          ["Carlito", 3],
          ["Liberation Sans", 2],
          ["Liberation Serif", 4],
          ["Liberation Mono", 36]
        ];
        const newArcs = [];
        for (let i = 0; i < facesLen; i++) {
          newArcs.push(new Uint32Array(wasm.memory.buffer)[(facesPtr >> 2) + i]);
        }
        for (const [famStr, donorIdx] of extraDeckFamilies) {
          const srcArc = newArcs[donorIdx] || newArcs[0];
          const famBytes = enc.encode(famStr);
          const strPtr = wasm.__wbindgen_malloc(famBytes.length, 1);
          const arcPtr = wasm.__wbindgen_malloc(2224, 8);
          const curU8 = new Uint8Array(wasm.memory.buffer);
          const curU32 = new Uint32Array(wasm.memory.buffer);
          curU8.set(famBytes, strPtr);
          curU8.set(curU8.subarray(srcArc, srcArc + 2224), arcPtr);
          curU32[arcPtr >> 2] = 100;
          curU32[(arcPtr + 4) >> 2] = 100;
          curU32[(arcPtr + 2116) >> 2] = famBytes.length;
          curU32[(arcPtr + 2120) >> 2] = strPtr;
          curU32[(arcPtr + 2124) >> 2] = famBytes.length;
          if (curU32[(arcPtr + 2148) >> 2] > 0) {
            curU32[(arcPtr + 2140) >> 2] = famBytes.length;
            curU32[(arcPtr + 2144) >> 2] = strPtr;
            curU32[(arcPtr + 2148) >> 2] = famBytes.length;
          }
          newArcs.push(arcPtr);
        }
        const vecPtr = wasm.__wbindgen_malloc(newArcs.length * 4, 4);
        const finalU8 = new Uint8Array(wasm.memory.buffer);
        const finalU32 = new Uint32Array(wasm.memory.buffer);
        for (let i = 0; i < newArcs.length; i++) {
          finalU32[(vecPtr >> 2) + i] = newArcs[i];
        }
        finalU32[0x586bfc >> 2] = newArcs.length;
        finalU32[0x586c00 >> 2] = vecPtr;
        finalU32[0x586c04 >> 2] = newArcs.length;
        const ctrlPtr = finalU32[0x586c10 >> 2];
        const bucketMask = finalU32[0x586c14 >> 2];
        if (bucketMask > 0 && ctrlPtr > 0) {
          finalU8.fill(0xff, ctrlPtr, ctrlPtr + bucketMask + 9);
          finalU32[0x586c18 >> 2] = (bucketMask < 8) ? bucketMask : (((bucketMask + 1) >>> 3) * 7);
        }
        finalU32[0x586c1c >> 2] = 0;
      }
    } catch (_) {}"""
    assert old_deck_font_init in txt, "old_deck_font_init not found in deckcraft-engine.html"
    txt = txt.replace(old_deck_font_init, new_deck_font_init, 1)

    txt = txt.replace("deckcraft-web-4828c4f809850ac9_bg.wasm?v=1.8.0", "deckcraft-web-4828c4f809850ac9_bg.wasm?v=1.9.0")
    assert "ob-font-search" not in txt
    assert "openFontSearchPopupAt" not in txt
    p.write_text(txt, encoding="utf-8")
    print("Patched deckcraft-engine.html successfully!")

if __name__ == "__main__":
    patch_docbreak("docbreak-engine.html")
    patch_docbreak("docbreak-v1.6.2-standalone.html")
    patch_gridcraft()
    patch_deckcraft()
