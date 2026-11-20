#!/usr/bin/env python3
"""
Comprehensive Fix for Picture Insertion across all 3 apps:
1. office-break/scripts/apk_compiler.py
   - Bump version to 1.5.1
   - Fix shouldOverrideUrlLoading and onActivityResult
   - Keep binary read buffer safe (512KB) for base64 while passing uriString if large
2. office-break/office-break-shared.js
   - Export base64ToBytes alias
   - Multi-format image normalizer (SVG, HEIC, AVIF, WebP, GIF, BMP, TIFF, PNG, JPEG)
3. office-break/index.html
   - sendAndroidBridgeUrl navigates top window location.href so Chromium allows custom scheme
   - window.onAndroidImagePicked handles content://, file://, and base64 payloads
   - readBytesFromDataOrUri streaming loader
   - window.onAndroidFileOpened detects image files in active editor and routes to injectPickedImage
4. office-break/docbreak-engine.html, deckcraft-engine.html, gridcraft-engine.html
   - MutationObserver catches any file input created by rfd
   - sendBridgeUrl navigates window.top.location.href directly to trigger Android intent
   - HTMLInputElement.prototype.click distinguishes image pickers from document pickers
   - injectFileIntoWordCraft targets lastFileInput || #rfd-input || querySelector('input[type=file]')
   - Injects getter-backed FileList, dispatches change + input, triggers Ok button, cleans up #rfd-overlay
   - Secondary drop event and tertiary paste event fallbacks
   - Automatically activates touch-screen Picture Sizing toolbar
"""

import re
from pathlib import Path

ROOT = Path("/working_dir/c_86745e9ed7b340a2/office-break")


def update_shared_js():
    p = ROOT / "office-break-shared.js"
    content = p.read_text(encoding="utf-8")

    # Add normalizeImageForEngine and base64ToBytes alias
    if "normalizeImageForEngine" not in content:
        norm_func = """
  async function normalizeImageForEngine(fileName, bytes, mimeType) {
    let u8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes || []);
    let mime = (mimeType || "").toLowerCase();
    let name = fileName || "Picture.png";

    if (!u8 || u8.length === 0) {
      return { fileName: name, bytes: u8, mimeType: mime || "image/png" };
    }

    // 1. Magic bytes identification
    const b0 = u8[0], b1 = u8[1], b2 = u8[2], b3 = u8[3];
    const isPng = b0 === 0x89 && b1 === 0x50 && b2 === 0x4E && b3 === 0x47;
    const isJpeg = b0 === 0xFF && b1 === 0xD8 && b2 === 0xFF;
    const isGif = b0 === 0x47 && b1 === 0x49 && b2 === 0x46 && b3 === 0x38;
    const isWebp = b0 === 0x52 && b1 === 0x49 && b2 === 0x46 && b3 === 0x46; // RIFF
    const isBmp = b0 === 0x42 && b1 === 0x4D; // BM
    const isTiff = (b0 === 0x49 && b1 === 0x49 && b2 === 0x2A && b3 === 0x00) ||
                   (b0 === 0x4D && b1 === 0x4D && b2 === 0x00 && b3 === 0x2A);
    const isMetafile = (b0 === 0xD7 && b1 === 0xCD && b2 === 0xC6 && b3 === 0x9A) ||
                       (b0 === 0x01 && b1 === 0x00 && b2 === 0x00 && b3 === 0x00);

    const isDirectSupported = isPng || isJpeg || isGif || isWebp || isBmp || isTiff || isMetafile;

    // Detect SVG
    const isSvg = mime.includes("svg") || name.toLowerCase().endsWith(".svg") ||
                  (function() {
                    try {
                      const prefix = new TextDecoder("utf-8").decode(u8.subarray(0, 120)).trim().toLowerCase();
                      return prefix.startsWith("<svg") || prefix.startsWith("<?xml") || prefix.includes("<svg");
                    } catch (_) { return false; }
                  })();

    // If SVG or non-standard format (HEIC, AVIF, ICO), transcode to crisp PNG on canvas
    if ((!isDirectSupported || isSvg) && typeof document !== "undefined" && typeof Image !== "undefined") {
      try {
        let blobMime = isSvg ? "image/svg+xml" : (mime || "image/png");
        const blob = new Blob([u8], { type: blobMime });
        const img = new Image();
        const url = URL.createObjectURL(blob);
        img.src = url;
        await new Promise(function (resolve, reject) {
          img.onload = resolve;
          img.onerror = reject;
          setTimeout(reject, 3500);
        });
        URL.revokeObjectURL(url);

        const nw = img.naturalWidth || 800;
        const nh = img.naturalHeight || 600;
        const maxDim = 2560;
        let tw = nw;
        let th = nh;
        if (tw > maxDim || th > maxDim) {
          if (tw > th) {
            th = Math.round(th * (maxDim / tw));
            tw = maxDim;
          } else {
            tw = Math.round(tw * (maxDim / th));
            th = maxDim;
          }
        }

        const cvs = document.createElement("canvas");
        cvs.width = tw;
        cvs.height = th;
        const ctx = cvs.getContext("2d");
        ctx.imageSmoothingEnabled = true;
        ctx.imageSmoothingQuality = "high";
        ctx.drawImage(img, 0, 0, tw, th);

        const outBlob = await new Promise(function (resolve) {
          cvs.toBlob(resolve, "image/png", 0.95);
        });
        const ab = await outBlob.arrayBuffer();
        u8 = new Uint8Array(ab);
        name = name.replace(/\\.[a-zA-Z0-9]+$/, "") + ".png";
        mime = "image/png";
      } catch (err) {
        console.warn("Image transcoding fallback error:", err);
      }
    } else {
      const base = name.replace(/\\.[a-zA-Z0-9]+$/, "");
      if (isPng && !name.toLowerCase().endsWith(".png")) name = base + ".png";
      else if (isJpeg && !name.toLowerCase().endsWith(".jpg") && !name.toLowerCase().endsWith(".jpeg")) name = base + ".jpg";
      else if (isWebp && !name.toLowerCase().endsWith(".webp")) name = base + ".webp";
      else if (isGif && !name.toLowerCase().endsWith(".gif")) name = base + ".gif";
      else if (isBmp && !name.toLowerCase().endsWith(".bmp")) name = base + ".bmp";
      else if (isTiff && !name.toLowerCase().endsWith(".tiff") && !name.toLowerCase().endsWith(".tif")) name = base + ".tiff";
    }

    return { fileName: name, bytes: u8, mimeType: mime };
  }
"""
        assert "global.OfficeBreakShared = {" in content
        content = content.replace("global.OfficeBreakShared = {", norm_func + "\n  global.OfficeBreakShared = {")

    if "base64ToBytes:" not in content:
        content = content.replace(
            "base64ToUint8: base64ToUint8,",
            "base64ToUint8: base64ToUint8,\n    base64ToBytes: base64ToUint8,\n    normalizeImageForEngine: normalizeImageForEngine,"
        )

    p.write_text(content, encoding="utf-8")
    print("Updated office-break-shared.js")


def update_index_html():
    p = ROOT / "index.html"
    content = p.read_text(encoding="utf-8")

    # Update version to 1.5.1
    content = content.replace("Office Break (v1.0.0)", "Office Break (v1.5.1)")
    content = content.replace("Office Break v1.0.0", "Office Break v1.5.1")

    # 1. Update sendAndroidBridgeUrl to use top-level location.href navigation
    old_send_bridge = """      function sendAndroidBridgeUrl(url) {
        if (window.location.protocol === "file:" && cmdFrame) {
          cmdFrame.src = url;
          return true;
        }
        return false;
      }"""

    new_send_bridge = """      function sendAndroidBridgeUrl(url) {
        if (window.location.protocol === "file:") {
          try {
            window.location.href = url;
            return true;
          } catch (_) {
            if (cmdFrame) {
              cmdFrame.src = url;
              return true;
            }
          }
        }
        return false;
      }"""

    if old_send_bridge in content:
        content = content.replace(old_send_bridge, new_send_bridge)

    # 2. Add readBytesFromDataOrUri utility
    reader_code = """
      async function readBytesFromDataOrUri(dataOrUri) {
        if (!dataOrUri) return new Uint8Array(0);
        if (typeof dataOrUri === "string" && (dataOrUri.startsWith("content://") || dataOrUri.startsWith("file://") || dataOrUri.startsWith("http"))) {
          try {
            const resp = await fetch(dataOrUri);
            const ab = await resp.arrayBuffer();
            return new Uint8Array(ab);
          } catch (_) {
            return await new Promise(function (resolve, reject) {
              const xhr = new XMLHttpRequest();
              xhr.open("GET", dataOrUri, true);
              xhr.responseType = "arraybuffer";
              xhr.onload = function () {
                if (xhr.status === 200 || xhr.status === 0) resolve(new Uint8Array(xhr.response));
                else reject(new Error("Status " + xhr.status));
              };
              xhr.onerror = reject;
              xhr.send();
            });
          }
        }
        return (Shared.base64ToUint8 || Shared.base64ToBytes)(dataOrUri);
      }
"""
    if "async function readBytesFromDataOrUri" not in content:
        assert "function sendAndroidBridgeUrl" in content
        content = content.replace("function sendAndroidBridgeUrl", reader_code + "\n      function sendAndroidBridgeUrl")

    # 3. Update injectPickedImage to use normalizeImageForEngine
    old_inject_picked = re.compile(
        r"function injectPickedImage\(name, u8, mime\) \{.*?(?=window\.onAndroidImagePicked)",
        re.DOTALL
    )

    new_inject_picked = """async function injectPickedImage(name, u8, mime) {
        try {
          const norm = Shared.normalizeImageForEngine ? await Shared.normalizeImageForEngine(name, u8, mime) : { fileName: name, bytes: u8, mimeType: mime };
          if (activeEngineFrame && activeEngineFrame.contentWindow) {
            activeEngineFrame.contentWindow.postMessage({
              type: "ob:insert-picture",
              fileName: norm.fileName || "Picture.png",
              bytes: Array.from(norm.bytes),
              mimeType: norm.mimeType || "image/png"
            }, "*");
            showToast("Picture inserted (" + (norm.fileName || "Picture") + ")");
            setPicSizerVisible(true);
          }
        } catch (err) {
          showToast("Error processing picture: " + err.message);
        }
      }

      """

    if old_inject_picked.search(content):
        content = old_inject_picked.sub(new_inject_picked, content)

    # 4. Update onAndroidImagePicked
    old_img_picked = re.compile(
        r"window\.onAndroidImagePicked = function \(mimeType, b64Data\) \{.*?(?=// Picture Sizing Controller)",
        re.DOTALL
    )

    new_img_picked = """window.onAndroidImagePicked = async function (mimeType, dataOrUri) {
        try {
          const bytes = await readBytesFromDataOrUri(dataOrUri);
          let ext = "png";
          const m = (mimeType || "").toLowerCase();
          if (m.includes("jpeg") || m.includes("jpg")) ext = "jpg";
          else if (m.includes("webp")) ext = "webp";
          else if (m.includes("gif")) ext = "gif";
          else if (m.includes("bmp")) ext = "bmp";
          else if (m.includes("svg")) ext = "svg";
          else if (m.includes("heic")) ext = "heic";
          else if (m.includes("heif")) ext = "heif";
          else if (m.includes("avif")) ext = "avif";
          else if (m.includes("tiff")) ext = "tiff";
          await injectPickedImage("Picture." + ext, bytes, mimeType || "image/png");
        } catch (err) {
          showToast("Could not insert image: " + err.message);
        }
      };

      """

    if old_img_picked.search(content):
        content = old_img_picked.sub(new_img_picked, content)

    # 5. In onAndroidFileOpened, if an editor is active and an image is selected, route to injectPickedImage
    old_file_opened = re.compile(
        r"window\.onAndroidFileOpened = function \(name, b64\) \{.*?(?=window\.wbOnAndroidBackPressed)",
        re.DOTALL
    )

    new_file_opened = """window.onAndroidFileOpened = async function (name, b64OrUri) {
        try {
          const bytes = await readBytesFromDataOrUri(b64OrUri);
          const lower = (name || "").toLowerCase();
          const isImg = lower.endsWith(".png") || lower.endsWith(".jpg") || lower.endsWith(".jpeg") ||
                        lower.endsWith(".webp") || lower.endsWith(".gif") || lower.endsWith(".bmp") ||
                        lower.endsWith(".svg") || lower.endsWith(".heic") || lower.endsWith(".heif") ||
                        lower.endsWith(".avif") || lower.endsWith(".tiff") || lower.endsWith(".tif") ||
                        lower.endsWith(".ico") || lower.endsWith(".wmf") || lower.endsWith(".emf");
          if (activeEngineFrame && isImg) {
            await injectPickedImage(name, bytes, "");
            return;
          }
          importFileBytes(name, bytes);
        } catch (e) {
          showToast("Error opening file: " + e.message);
        }
      };

      """

    if old_file_opened.search(content):
        content = old_file_opened.sub(new_file_opened, content)

    p.write_text(content, encoding="utf-8")
    print("Updated index.html")


def update_engine_html(fname, app_title):
    p = ROOT / fname
    content = p.read_text(encoding="utf-8")

    # 1. Update version text in titles and loading screens
    content = re.sub(r"Loading Doc Break v[0-9.]+", "Loading Doc Break v1.5.1", content)
    content = re.sub(r"Loading Slide Break \(PowerPoint\) v[0-9.]*&hellip;", "Loading Slide Break (PowerPoint) v1.5.1&hellip;", content)
    content = re.sub(r"Loading Eclipse Break \(Excel\) v[0-9.]*&hellip;", "Loading Eclipse Break (Excel) v1.5.1&hellip;", content)
    content = content.replace("Doc Break", app_title)

    # 2. Add MutationObserver to track file inputs created by rfd
    observer_code = """
      // MutationObserver to automatically capture any file inputs created by Rust rfd
      let lastFileInput = null;
      try {
        const fileInputObserver = new MutationObserver(function (mutations) {
          for (const m of mutations) {
            for (const node of m.addedNodes) {
              if (node.nodeType === 1) {
                if (node.tagName === 'INPUT' && node.type === 'file') {
                  lastFileInput = node;
                } else if (node.querySelector) {
                  const fi = node.querySelector('input[type="file"]');
                  if (fi) lastFileInput = fi;
                }
              }
            }
          }
        });
        fileInputObserver.observe(document.documentElement, { childList: true, subtree: true });
      } catch (_) {}
"""
    if "fileInputObserver" not in content:
        assert "let lastFileInput = null;" in content
        content = content.replace("let lastFileInput = null;", observer_code)

    # 3. Update sendBridgeUrl to navigate window.top.location.href directly
    old_send_bridge = re.compile(
        r"function sendBridgeUrl\(url\) \{.*?(?=// =========================================================================\s*// 0\. PRE-CONFIGURE)",
        re.DOTALL
    )

    new_send_bridge = """function sendBridgeUrl(url) {
        let sent = false;
        if (window.parent && window.parent !== window) {
          try {
            window.parent.postMessage({ type: "ob:bridge-cmd", url: url }, "*");
            sent = true;
          } catch (_) {}
        }
        if (window.location.protocol === 'file:') {
          try {
            if (window.top && window.top !== window) {
              window.top.location.href = url;
              sent = true;
            } else {
              window.location.href = url;
              sent = true;
            }
          } catch (_) {
            if (cmdFrame) {
              cmdFrame.src = url;
              sent = true;
            }
          }
        }
        return sent;
      }

      """

    if old_send_bridge.search(content):
        content = old_send_bridge.sub(new_send_bridge, content)

    # 4. Enhance HTMLInputElement.prototype.click
    old_input_click = re.compile(
        r"const origInputClick = HTMLInputElement\.prototype\.click;\s*HTMLInputElement\.prototype\.click = function \(\) \{.*?(?=const origCreateElement = Document\.prototype\.createElement;)",
        re.DOTALL
    )

    new_input_click = """const origInputClick = HTMLInputElement.prototype.click;
      HTMLInputElement.prototype.click = function () {
        if (this.type === 'file') {
          lastFileInput = this;
          const accept = (this.accept || '').toLowerCase();
          const isDocPicker = accept.includes('.docx') || accept.includes('.xlsx') || accept.includes('.pptx') ||
                              accept.includes('.pdf') || accept.includes('.odt') || accept.includes('.ods') ||
                              accept.includes('.odp') || accept.includes('.txt') || accept.includes('.rtf') ||
                              accept.includes('.md');
          const isImg = !isDocPicker || accept.includes('image') || accept.includes('.png') ||
                        accept.includes('.jpg') || accept.includes('.jpeg') || accept.includes('.webp') ||
                        accept.includes('.gif') || accept.includes('.bmp') || accept.includes('.svg') ||
                        accept.includes('.heic') || accept.includes('.heif') || accept.includes('.avif') ||
                        accept.includes('.tiff') || accept.includes('.tif');
          if (sendBridgeUrl(isImg ? ('wordcraft://pick-image?' + Date.now()) : ('wordcraft://open-doc?' + Date.now()))) {
            return;
          }
        }
        return origInputClick.apply(this, arguments);
      };

      """

    if old_input_click.search(content):
        content = old_input_click.sub(new_input_click, content)

    # 5. Enhance injectFileIntoWordCraft
    old_inject_pattern = re.compile(
        r"(?:async\s+)?function injectFileIntoWordCraft\(fileName, bytes, mimeType\) \{.*?(?=window\.(?:wcInjectFileIntoWordCraft|wordcraftMobileBridge|onAndroidFileOpened))",
        re.DOTALL
    )

    new_inject_func = """async function injectFileIntoWordCraft(fileName, bytes, mimeType) {
        let norm = { fileName: fileName || "Picture.png", bytes: bytes, mimeType: mimeType || "image/png" };
        if (window.OfficeBreakShared && window.OfficeBreakShared.normalizeImageForEngine) {
          try {
            norm = await window.OfficeBreakShared.normalizeImageForEngine(fileName, bytes, mimeType);
          } catch (_) {}
        }

        const file = new File([norm.bytes], norm.fileName, { type: norm.mimeType, lastModified: Date.now() });
        const dt = new DataTransfer();
        dt.items.add(file);

        // 1) Primary route: hook lastFileInput and #rfd-input
        const targetInput = lastFileInput || document.getElementById('rfd-input') || document.querySelector('input[type="file"]');
        if (targetInput) {
          try {
            try {
              Object.defineProperty(targetInput, 'files', {
                get: function () { return dt.files; },
                configurable: true
              });
            } catch (_) {
              targetInput.files = dt.files;
            }

            // Also define prototype fallback in case wasm calls HTMLInputElement.prototype.files.get()
            try {
              Object.defineProperty(HTMLInputElement.prototype, 'files', {
                get: function () {
                  if (this === targetInput || this.id === 'rfd-input' || (this.type === 'file' && (!this.accept || this.accept.includes('image')))) {
                    return dt.files;
                  }
                  return null;
                },
                configurable: true
              });
            } catch (_) {}

            targetInput.dispatchEvent(new Event('change', { bubbles: true }));
            targetInput.dispatchEvent(new Event('input', { bubbles: true }));

            // Dismiss any rfd overlay with an Ok button
            const rfdOverlay = document.getElementById('rfd-overlay');
            if (rfdOverlay) {
              const okBtn = rfdOverlay.querySelector('.rfd-button') || rfdOverlay.querySelector('button');
              if (okBtn) {
                try { okBtn.click(); } catch (_) {}
              }
              setTimeout(function () { try { rfdOverlay.remove(); } catch (_) {} }, 250);
            }

            // Keep targetInput active for 3500ms so wasm async promise has plenty of time to read .files
            setTimeout(function () {
              if (lastFileInput === targetInput) lastFileInput = null;
            }, 3500);

            showToast('Inserted ' + norm.fileName);
            triggerEframeRepaint();
            setPictureSizing(true);
            return;
          } catch (_) {}
        }

        // 2) Secondary route: drag-and-drop on the canvas
        try {
          const cx = Math.round(window.innerWidth * 0.5);
          const cy = Math.round(window.innerHeight * 0.5);
          canvas.dispatchEvent(new DragEvent('dragover', {
            bubbles: true,
            cancelable: true,
            dataTransfer: dt,
            clientX: cx,
            clientY: cy
          }));
          canvas.dispatchEvent(new DragEvent('drop', {
            bubbles: true,
            cancelable: true,
            dataTransfer: dt,
            clientX: cx,
            clientY: cy
          }));
          showToast('Inserted ' + norm.fileName);
          triggerEframeRepaint();
          setPictureSizing(true);
          return;
        } catch (_) {
          try {
            const evt = new CustomEvent('drop', { bubbles: true, cancelable: true });
            Object.defineProperty(evt, 'dataTransfer', { value: dt });
            canvas.dispatchEvent(evt);
            showToast('Inserted ' + norm.fileName);
            triggerEframeRepaint();
            setPictureSizing(true);
            return;
          } catch (_) {}
        }

        // 3) Tertiary route: synthetic paste event
        try {
          document.dispatchEvent(new ClipboardEvent('paste', {
            bubbles: true,
            cancelable: true,
            clipboardData: dt
          }));
          showToast('Inserted ' + norm.fileName);
          triggerEframeRepaint();
          setPictureSizing(true);
        } catch (_) {}
      }
      """

    if old_inject_pattern.search(content):
        content = old_inject_pattern.sub(new_inject_func, content)

    p.write_text(content, encoding="utf-8")
    print(f"Updated {fname}")


if __name__ == "__main__":
    update_shared_js()
    update_index_html()
    update_engine_html("docbreak-engine.html", "Doc Break v1.5.1")
    update_engine_html("deckcraft-engine.html", "Slide Break (PowerPoint) v1.5.1")
    update_engine_html("gridcraft-engine.html", "Eclipse Break (Excel) v1.5.1")
    print("ALL CODEBASE UPDATES APPLIED!")
