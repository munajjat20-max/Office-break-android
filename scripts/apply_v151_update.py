#!/usr/bin/env python3
"""
Applies version 1.5.1 updates and extensive image support enhancements across Office Break:
1. office-break/scripts/apk_compiler.py
   - Bump versionName to "1.5.1" and versionCode to 151
   - Increase image stream read buffer limit from 2MB (0x0020) to 32MB (0x0200) to prevent photo truncation
2. office-break/office-break-shared.js
   - Export base64ToBytes alias for base64ToUint8
   - Implement normalizeImageForEngine for multi-format support (SVG, HEIC, AVIF, WebP, PNG, JPEG, GIF, BMP, TIFF)
3. office-break/index.html
   - Bump all visible versions to v1.5.1
   - Fix window.onAndroidImagePicked using safe base64 decoding and normalizeImageForEngine
   - In window.onAndroidFileOpened, if an editor is active and an image file is returned, route to injectPickedImage
4. office-break/docbreak-engine.html, deckcraft-engine.html, gridcraft-engine.html
   - Update title and loading headers to v1.5.1
   - Enhance HTMLInputElement.prototype.click to detect all image formats and prevent open-doc misrouting
   - Enhance injectFileIntoWordCraft to normalize images, populate lastFileInput with getter-backed FileList, and dispatch change + input events
"""

import re
from pathlib import Path

ROOT = Path("/working_dir/c_86745e9ed7b340a2/office-break")


def update_apk_compiler():
    p = ROOT / "scripts/apk_compiler.py"
    content = p.read_text(encoding="utf-8")

    # 1. Update version string in string pool
    assert '"1.0.0",' in content, 'Version 1.0.0 not found in apk_compiler.py'
    content = content.replace('"1.0.0",', '"1.5.1",', 1)

    # 2. Update versionCode and versionName in manifest
    content = content.replace(
        'attr_int(NS_URI, "versionCode", 100, TYPE_INT_DEC),',
        'attr_int(NS_URI, "versionCode", 151, TYPE_INT_DEC),'
    )
    content = content.replace(
        'attr_str(NS_URI, "versionName", "1.0.0"),',
        'attr_str(NS_URI, "versionName", "1.5.1"),'
    )

    # 3. Increase max image read buffer from 2MB (0x0020 << 16) to 32MB (0x0200 << 16)
    assert 'ins_const_high16(6, 0x0020),' in content, 'Buffer limit 0x0020 not found in apk_compiler.py'
    content = content.replace(
        'ins_const_high16(6, 0x0020),',
        'ins_const_high16(6, 0x0200),  # 32 MB max read buffer (prevents photo truncation)'
    )

    p.write_text(content, encoding="utf-8")
    print("Successfully updated apk_compiler.py to v1.5.1 and 32MB buffer")


def update_shared_js():
    p = ROOT / "office-break-shared.js"
    content = p.read_text(encoding="utf-8")

    # 1. Add normalizeImageForEngine before global.OfficeBreakShared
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

    if "normalizeImageForEngine" not in content:
        assert "global.OfficeBreakShared = {" in content
        content = content.replace("global.OfficeBreakShared = {", norm_func + "\n  global.OfficeBreakShared = {")

    # 2. Add base64ToBytes alias and normalizeImageForEngine export
    if "base64ToBytes:" not in content:
        content = content.replace(
            "base64ToUint8: base64ToUint8,",
            "base64ToUint8: base64ToUint8,\n    base64ToBytes: base64ToUint8,\n    normalizeImageForEngine: normalizeImageForEngine,"
        )

    p.write_text(content, encoding="utf-8")
    print("Successfully updated office-break-shared.js with normalizeImageForEngine and base64ToBytes")


def update_index_html():
    p = ROOT / "index.html"
    content = p.read_text(encoding="utf-8")

    # 1. Update version strings to v1.5.1
    content = content.replace("Office Break (v1.0.0)", "Office Break (v1.5.1)")
    content = content.replace("Office Break v1.0.0", "Office Break v1.5.1")

    # 2. Update injectPickedImage to use normalizeImageForEngine
    old_inject_picked = """      function injectPickedImage(name, u8, mime) {
        if (activeEngineFrame && activeEngineFrame.contentWindow) {
          activeEngineFrame.contentWindow.postMessage({
            type: "ob:insert-picture",
            fileName: name || "Picture.png",
            bytes: Array.from(u8),
            mimeType: mime || "image/png"
          }, "*");
          showToast("Picture inserted! You can resize it now");
          setPicSizerVisible(true);
        }
      }"""

    new_inject_picked = """      async function injectPickedImage(name, u8, mime) {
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
      }"""

    if old_inject_picked in content:
        content = content.replace(old_inject_picked, new_inject_picked)

    # 3. Fix onAndroidImagePicked with robust base64 decoding and format extension
    old_img_picked = """      window.onAndroidImagePicked = function (mimeType, b64Data) {
        try {
          const ext = (mimeType && mimeType.indexOf("jpeg") !== -1) ? "jpg" : "png";
          const bytes = Shared.base64ToBytes(b64Data);
          injectPickedImage("Picture." + ext, bytes, mimeType || "image/png");
        } catch (err) {
          showToast("Could not insert image: " + err.message);
        }
      };"""

    new_img_picked = """      window.onAndroidImagePicked = async function (mimeType, b64Data) {
        try {
          const bytes = (Shared.base64ToUint8 || Shared.base64ToBytes)(b64Data);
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
      };"""

    if old_img_picked in content:
        content = content.replace(old_img_picked, new_img_picked)

    # 4. In onAndroidFileOpened, if an editor is active and an image is selected, route to injectPickedImage
    old_file_opened = """      window.onAndroidFileOpened = function (name, b64) {
        try {
          const bytes = Shared.base64ToUint8(b64);
          importFileBytes(name, bytes);
        } catch (e) {
          showToast("Error opening file: " + e.message);
        }
      };"""

    new_file_opened = """      window.onAndroidFileOpened = async function (name, b64) {
        try {
          const bytes = (Shared.base64ToUint8 || Shared.base64ToBytes)(b64);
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
      };"""

    if old_file_opened in content:
        content = content.replace(old_file_opened, new_file_opened)

    p.write_text(content, encoding="utf-8")
    print("Successfully updated index.html to v1.5.1 and enhanced picture routing")


def update_engine_html(fname, app_title):
    p = ROOT / fname
    content = p.read_text(encoding="utf-8")

    # 1. Update version text in titles and loading screens
    content = re.sub(r"Loading Doc Break v[0-9.]+", "Loading Doc Break v1.5.1", content)
    content = re.sub(r"Loading Slide Break \(PowerPoint\)&hellip;", "Loading Slide Break (PowerPoint) v1.5.1&hellip;", content)
    content = re.sub(r"Loading Eclipse Break \(Excel\)&hellip;", "Loading Eclipse Break (Excel) v1.5.1&hellip;", content)
    content = content.replace("Doc Break", app_title)

    # 2. Enhanced input click hook: accurately separate picture vs document pickers
    old_input_click = re.compile(
        r"const origInputClick = HTMLInputElement\.prototype\.click;\s*HTMLInputElement\.prototype\.click = function \(\) \{.*?(?=const origCreateElement)",
        re.DOTALL
    )

    new_input_click = """const origInputClick = HTMLInputElement.prototype.click;
      HTMLInputElement.prototype.click = function () {
        if (this.type === 'file') {
          lastFileInput = this;
          const accept = (this.accept || '').toLowerCase();
          // Accurately detect if this picker is for document files vs image/picture files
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

    # 3. Enhance injectFileIntoWordCraft with multi-layer FileList property injection and overlay dismissal
    old_inject_pattern = re.compile(
        r"function injectFileIntoWordCraft\(fileName, bytes, mimeType\) \{.*?(?=window\.(?:wcInjectFileIntoWordCraft|wordcraftMobileBridge|onAndroidFileOpened))",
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

        // 1) Primary route: hook both the element instance AND the prototype getter so rfd is guaranteed to receive the FileList
        if (lastFileInput) {
          try {
            try {
              Object.defineProperty(lastFileInput, 'files', {
                get: function () { return dt.files; },
                configurable: true
              });
            } catch (_) {
              lastFileInput.files = dt.files;
            }

            // Also define prototype fallback in case wasm calls HTMLInputElement.prototype.files.get()
            try {
              Object.defineProperty(HTMLInputElement.prototype, 'files', {
                get: function () {
                  if (this === lastFileInput) return dt.files;
                  return null;
                },
                configurable: true
              });
            } catch (_) {}

            lastFileInput.dispatchEvent(new Event('change', { bubbles: true }));
            lastFileInput.dispatchEvent(new Event('input', { bubbles: true }));

            // Dismiss any rfd-overlay that rfd may have placed on screen
            const rfdOverlay = document.getElementById('rfd-overlay');
            if (rfdOverlay) { rfdOverlay.remove(); }

            lastFileInput = null;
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
    print(f"Successfully updated {fname} to v1.5.1 and enhanced injectFileIntoWordCraft")


if __name__ == "__main__":
    update_apk_compiler()
    update_shared_js()
    update_index_html()
    update_engine_html("docbreak-engine.html", "Doc Break v1.5.1")
    update_engine_html("deckcraft-engine.html", "Slide Break (PowerPoint) v1.5.1")
    update_engine_html("gridcraft-engine.html", "Eclipse Break (Excel) v1.5.1")
    print("ALL v1.5.1 UPDATES AND MULTI-FORMAT PICTURE ENHANCEMENTS APPLIED!")
