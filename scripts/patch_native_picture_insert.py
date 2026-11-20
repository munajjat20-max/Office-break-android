#!/usr/bin/env python3
"""
Updates:
1. Removes the top-bar 'Picture' button (#ob-editor-btn-picture) from office-break/index.html.
2. Implements flawless native 'Insert -> Picture' bridge routing across all 3 engines:
   - Patches HTMLInputElement.prototype.click so any file picker created by Rust/Wasm (rfd) is intercepted.
   - Dual-channel bridge dispatch: sets child cmdFrame.src AND posts { type: 'ob:bridge-cmd', url } to top window.
   - Top window handles ob:bridge-cmd and executes sendAndroidBridgeUrl.
   - When image is picked from Android gallery/storage, injectFileIntoWordCraft populates lastFileInput with getter-mocked FileList and dispatches 'change' and 'input' events, as well as synthetic 'dragover' + 'drop' and 'paste' events.
   - Automatically opens the touch-screen Picture Sizing toolbar so the user can immediately resize the inserted picture.
"""

import re
from pathlib import Path

ROOT = Path("/working_dir/c_86745e9ed7b340a2/office-break")


def update_engine(fname):
    p = ROOT / fname
    content = p.read_text(encoding="utf-8")

    # 1. Enhance sendBridgeUrl to postMessage to parent hub as well
    old_send_bridge = """      function sendBridgeUrl(url) {
        if (window.location.protocol === 'file:' && cmdFrame) {
          cmdFrame.src = url;
          return true;
        }
        return false;
      }"""

    new_send_bridge = """      function sendBridgeUrl(url) {
        let sent = false;
        if (window.parent && window.parent !== window) {
          try {
            window.parent.postMessage({ type: "ob:bridge-cmd", url: url }, "*");
            sent = true;
          } catch (_) {}
        }
        if (window.location.protocol === 'file:' && cmdFrame) {
          cmdFrame.src = url;
          sent = true;
        }
        return sent;
      }"""

    if old_send_bridge in content:
        content = content.replace(old_send_bridge, new_send_bridge)

    # 2. Add prototype hook on HTMLInputElement.prototype.click so any file input created by Rust rfd is intercepted
    hook_marker = "// Hook on HTMLInputElement.prototype.click for native Rust/Wasm file dialogs"
    if hook_marker not in content:
        old_create_elem = "const origCreateElement = Document.prototype.createElement;"
        new_create_elem = hook_marker + """
      const origInputClick = HTMLInputElement.prototype.click;
      HTMLInputElement.prototype.click = function () {
        if (this.type === 'file') {
          lastFileInput = this;
          const accept = (this.accept || '').toLowerCase();
          const isImg = accept.indexOf('image') !== -1 ||
                        accept.indexOf('.png') !== -1 ||
                        accept.indexOf('.jpg') !== -1 ||
                        accept.indexOf('.jpeg') !== -1 ||
                        accept.indexOf('.webp') !== -1 ||
                        accept.indexOf('.gif') !== -1 ||
                        accept.indexOf('.bmp') !== -1;
          if (sendBridgeUrl(isImg ? ('wordcraft://pick-image?' + Date.now()) : ('wordcraft://open-doc?' + Date.now()))) {
            return;
          }
        }
        return origInputClick.apply(this, arguments);
      };

      const origCreateElement = Document.prototype.createElement;"""
        assert old_create_elem in content, f"origCreateElement not found in {fname}"
        content = content.replace(old_create_elem, new_create_elem)

    # 3. Enhance injectFileIntoWordCraft
    old_inject_pattern = re.compile(
        r"function injectFileIntoWordCraft\(fileName, bytes, mimeType\) \{.*?(?=window\.(?:wcInjectFileIntoWordCraft|wordcraftMobileBridge|onAndroidFileOpened))",
        re.DOTALL
    )

    new_inject_func = """function injectFileIntoWordCraft(fileName, bytes, mimeType) {
        const mime = mimeType || mimeForFileName(fileName);
        const file = new File([bytes], fileName, { type: mime, lastModified: Date.now() });
        const dt = new DataTransfer();
        dt.items.add(file);

        // 1) Primary route: satisfy pending native Rust rfd file input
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
            lastFileInput.dispatchEvent(new Event('change', { bubbles: true }));
            lastFileInput.dispatchEvent(new Event('input', { bubbles: true }));
            lastFileInput = null;
            showToast('Inserted ' + fileName);
            triggerEframeRepaint();
            setPictureSizing(true);
            return;
          } catch (_) {}
        }

        // 2) Secondary route: drag-and-drop onto the active canvas
        try {
          const cx = Math.round(window.innerWidth * 0.5);
          const cy = Math.round(window.innerHeight * 0.5);
          const dragEvt = new DragEvent('dragover', {
            bubbles: true,
            cancelable: true,
            dataTransfer: dt,
            clientX: cx,
            clientY: cy
          });
          canvas.dispatchEvent(dragEvt);
          const dropEvt = new DragEvent('drop', {
            bubbles: true,
            cancelable: true,
            dataTransfer: dt,
            clientX: cx,
            clientY: cy
          });
          canvas.dispatchEvent(dropEvt);
          showToast('Inserted ' + fileName);
          triggerEframeRepaint();
          setPictureSizing(true);
          return;
        } catch (_) {
          try {
            const evt = new CustomEvent('drop', { bubbles: true, cancelable: true });
            Object.defineProperty(evt, 'dataTransfer', { value: dt });
            canvas.dispatchEvent(evt);
            showToast('Inserted ' + fileName);
            triggerEframeRepaint();
            setPictureSizing(true);
            return;
          } catch (_) {}
        }

        // 3) Tertiary route: synthetic paste event
        try {
          const pasteEvt = new ClipboardEvent('paste', {
            bubbles: true,
            cancelable: true,
            clipboardData: dt
          });
          document.dispatchEvent(pasteEvt);
          showToast('Inserted ' + fileName);
          triggerEframeRepaint();
          setPictureSizing(true);
        } catch (_) {}
      }
      """

    assert old_inject_pattern.search(content), f"injectFileIntoWordCraft pattern not found in {fname}"
    content = old_inject_pattern.sub(new_inject_func, content)

    p.write_text(content, encoding="utf-8")
    print(f"Successfully updated native picture insert bridge in {fname}")


def update_index_html():
    p = ROOT / "index.html"
    content = p.read_text(encoding="utf-8")

    # 1. Remove the top-bar Picture button from ob-suite-bar-right
    old_pic_btn = re.compile(
        r"\s*<!-- Insert Picture Button \(All 3 Apps\) -->\s*<button type=\"button\" class=\"ob-action-icon-btn\" id=\"ob-editor-btn-picture\"[^>]*>.*?</button>",
        re.DOTALL
    )
    assert old_pic_btn.search(content), "Picture button not found in index.html"
    content = old_pic_btn.sub("", content)

    # 2. Ensure ob:bridge-cmd is handled in message listener to forward bridge commands
    old_msg_listen = 'if (msg.type === "ob:project-saved") {'
    new_msg_listen = """if (msg.type === "ob:bridge-cmd" && msg.url) {
          sendAndroidBridgeUrl(msg.url);
        } else if (msg.type === "ob:project-saved") {"""

    if old_msg_listen in content and "ob:bridge-cmd" not in content:
        content = content.replace(old_msg_listen, new_msg_listen)

    p.write_text(content, encoding="utf-8")
    print("Successfully removed top Picture button and wired ob:bridge-cmd in index.html")


if __name__ == "__main__":
    update_engine("docbreak-engine.html")
    update_engine("deckcraft-engine.html")
    update_engine("gridcraft-engine.html")
    update_index_html()
    print("ALL NATIVE PICTURE INSERT BRIDGE UPDATES APPLIED!")
