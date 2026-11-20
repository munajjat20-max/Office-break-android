#!/usr/bin/env python3
"""
Applies targeted architectural updates to:
1. office-break/deckcraft-engine.html
   - Remove AutoSave hijack from checkNativeUiTap so Home [🏠] button works
   - Implement touch picture sizing (pinch-to-scale, drag handles, scale presets)
   - Handle ob:set-autosave, ob:insert-picture, ob:resize-picture, ob:toggle-picsize
2. office-break/gridcraft-engine.html
   - Remove AutoSave hijack from checkNativeUiTap
   - Implement touch picture sizing (pinch-to-scale, drag handles, scale presets)
   - Handle ob:set-autosave, ob:insert-picture, ob:resize-picture, ob:toggle-picsize
3. office-break/docbreak-engine.html
   - Fix Draw/Inking mode for touch screens: dispatch pointerdown/move with buttons:1
   - Auto-detect Draw tab and provide drawModeActive toggle
   - Implement touch picture sizing (pinch-to-scale, drag handles, scale presets)
   - Handle ob:set-autosave, ob:toggle-draw, ob:insert-picture, ob:resize-picture
4. office-break/index.html
   - Add AutoSave button, Draw button, Picture button, Size button to ob-suite-bar
   - Add Picture Sizing Floating Toolbar overlay (slider, -10%, +10%, presets, pinch tip)
   - Add AutoSave toggle switch to Settings modal
   - Wire all bridge messages and state synchronization
"""

import re
from pathlib import Path

ROOT = Path("/working_dir/c_86745e9ed7b340a2/office-break")


def patch_deckcraft():
    if "pictureSizingActive" in (ROOT / "deckcraft-engine.html").read_text(encoding="utf-8"): return
    p = ROOT / "deckcraft-engine.html"
    content = p.read_text(encoding="utf-8")

    # 1. Remove AutoSave hijack from checkNativeUiTap
    old_autosave_tap = re.compile(
        r"// 1\) Top-left native AutoSave toggle[^\n]*\n\s*if \(!focusModeActive && lx >= 4 && lx <= 84 && ly >= 2 && ly <= 32\) \{\s*autoSaveEnabled = !autoSaveEnabled;\s*localStorage\.setItem\('wordcraft\.autosave', autoSaveEnabled \? 'true' : 'false'\);\s*showToast\(autoSaveEnabled \? 'AutoSave: ON' : 'AutoSave: OFF'\);\s*return true;\s*\}",
        re.DOTALL
    )
    assert old_autosave_tap.search(content), "AutoSave tap regex not matched in deckcraft-engine.html"
    content = old_autosave_tap.sub(
        "// Native AutoSave interception removed so Slide Break (DeckCraft) Home button [🏠] passes through directly to egui!",
        content
    )

    # 2. Add Picture Sizing variables and methods before checkNativeUiTap
    pic_sizing_code = """
      // =========================================================================
      // 4b. TOUCH SCREEN PICTURE SIZING & GESTURE SYSTEM
      // =========================================================================
      let pictureSizingActive = false;
      let currentPictureScalePct = 100;

      function notifyParentHub(data) {
        if (window.parent && window.parent !== window) {
          window.parent.postMessage(data, "*");
        }
      }

      function setPictureSizing(active) {
        pictureSizingActive = !!active;
        showToast(pictureSizingActive ? "🖼️ Picture Sizing: ON (Pinch or drag to resize)" : "Picture Sizing: OFF");
        notifyParentHub({ type: "ob:picture-sizing-state", active: pictureSizingActive, scalePercent: currentPictureScalePct });
      }

      function applyPictureScaleDelta(ratio) {
        if (!ratio || Math.abs(ratio - 1.0) < 0.005) return;
        currentPictureScalePct = Math.max(15, Math.min(300, Math.round(currentPictureScalePct * ratio)));
        applyPictureScale(currentPictureScalePct);
      }

      function applyPictureScale(pct) {
        currentPictureScalePct = Math.max(15, Math.min(300, pct));
        notifyParentHub({ type: "ob:picture-scale-updated", scalePercent: currentPictureScalePct });
        // Synthesize handle drag on active slide graphic / picture
        const w = window.innerWidth || 390;
        const h = window.innerHeight || 844;
        const cx = Math.round(w * 0.5);
        const cy = Math.round(h * 0.5);
        const baseW = Math.round(w * 0.35);
        const baseH = Math.round(h * 0.25);
        const hx = Math.round(cx + (baseW * 0.5 * (currentPictureScalePct / 100.0)));
        const hy = Math.round(cy + (baseH * 0.5 * (currentPictureScalePct / 100.0)));
        dispatchPointerDownAndMove(hx, hy);
        moveEguiPointerTo(hx, hy, 1);
        dispatchPointerUpAndMove(hx, hy);
        triggerEframeRepaint();
        showToast("Picture Scale: " + currentPictureScalePct + "%", 800);
      }
"""
    assert "function checkNativeUiTap(x, y)" in content
    content = content.replace("function checkNativeUiTap(x, y)", pic_sizing_code + "\n      function checkNativeUiTap(x, y)")

    # 3. Patch touchstart for 2-finger picture pinch and 1-finger picture handle drag
    old_touchstart_2 = """        if (e.touches.length >= 2) {
          if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          }
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          touchState.mode = 'pinch';"""

    new_touchstart_2 = """        if (e.touches.length >= 2) {
          if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text' || touchState.mode === 'dragging_object') {
            dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          }
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          if (pictureSizingActive) {
            touchState.mode = 'pinch_picture';
            touchState.lastDist = getTouchDistance(t1, t2);
            return;
          }
          touchState.mode = 'pinch';"""
    assert old_touchstart_2 in content, "old_touchstart_2 not found in deckcraft"
    content = content.replace(old_touchstart_2, new_touchstart_2)

    # 3b. Patch touchstart 1-finger for picture sizing mode
    old_touchstart_1 = """          touchState.startX = t.clientX;
          touchState.startY = t.clientY;
          touchState.lastX = t.clientX;
          touchState.lastY = t.clientY;
          // ONLY the bottom-right status-bar zoom slider is a drag slider — NEVER the top Ribbon!
          touchState.isSliderDragArea = (ly > (lh - 34) && lx > (lw * 0.55));
          touchState.mode = 'tap_pending';"""

    new_touchstart_1 = """          touchState.startX = t.clientX;
          touchState.startY = t.clientY;
          touchState.lastX = t.clientX;
          touchState.lastY = t.clientY;
          if (pictureSizingActive && ly > 160) {
            clearLongPressTimer();
            touchState.mode = 'dragging_object';
            dispatchPointerDownAndMove(t.clientX, t.clientY);
            return;
          }
          // ONLY the bottom-right status-bar zoom slider is a drag slider — NEVER the top Ribbon!
          touchState.isSliderDragArea = (ly > (lh - 34) && lx > (lw * 0.55));
          touchState.mode = 'tap_pending';"""
    assert old_touchstart_1 in content, "old_touchstart_1 not found in deckcraft"
    content = content.replace(old_touchstart_1, new_touchstart_1)

    # 4. Patch touchmove for pinch_picture and dragging_object
    old_touchmove_1 = """        if (e.touches.length === 1) {"""
    new_touchmove_pinch = """        if (e.touches.length >= 2 && touchState.mode === 'pinch_picture') {
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          const dist = getTouchDistance(t1, t2);
          const ratio = dist / (touchState.lastDist || dist);
          touchState.lastDist = dist;
          applyPictureScaleDelta(ratio);
          return;
        }

        if (e.touches.length === 1) {"""
    assert old_touchmove_1 in content, "old_touchmove_1 not found in deckcraft"
    content = content.replace(old_touchmove_1, new_touchmove_pinch)

    old_touchmove_drag = """          } else if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            moveEguiPointerTo(t.clientX, t.clientY, 1);
            triggerEframeRepaint();
          }"""
    new_touchmove_drag = """          } else if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text' || touchState.mode === 'dragging_object') {
            moveEguiPointerTo(t.clientX, t.clientY, 1);
            triggerEframeRepaint();
          }"""
    assert old_touchmove_drag in content, "old_touchmove_drag not found in deckcraft"
    content = content.replace(old_touchmove_drag, new_touchmove_drag)

    # 5. Patch touchend for dragging_object and pinch_picture
    old_touchend_end = """        } else if (touchState.mode === 'dragging_ui') {"""
    new_touchend_end = """        } else if (touchState.mode === 'dragging_object') {
          dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          touchState.mode = 'none';
        } else if (touchState.mode === 'pinch_picture') {
          touchState.mode = 'none';
        } else if (touchState.mode === 'dragging_ui') {"""
    assert old_touchend_end in content, "old_touchend_end not found in deckcraft"
    content = content.replace(old_touchend_end, new_touchend_end)

    # 6. Patch message listener for ob:set-autosave, ob:insert-picture, ob:toggle-picsize, ob:resize-picture
    old_msg = """        } else if (msg.type === "ob:toggle-amoled") {"""
    new_msg = """        } else if (msg.type === "ob:set-autosave") {
          autoSaveEnabled = !!msg.enabled;
          localStorage.setItem("wordcraft.autosave", autoSaveEnabled ? "true" : "false");
          showToast(autoSaveEnabled ? "AutoSave: ON" : "AutoSave: OFF");
        } else if (msg.type === "ob:insert-picture" && msg.bytes) {
          const u8 = msg.bytes instanceof Uint8Array ? msg.bytes : new Uint8Array(msg.bytes);
          injectFileIntoWordCraft(msg.fileName || "Picture.png", u8, msg.mimeType || "image/png");
          setPictureSizing(true);
        } else if (msg.type === "ob:toggle-picsize") {
          setPictureSizing(!pictureSizingActive);
        } else if (msg.type === "ob:resize-picture") {
          applyPictureScale(msg.scalePercent || 100);
        } else if (msg.type === "ob:toggle-amoled") {"""
    assert old_msg in content, "old_msg not found in deckcraft"
    content = content.replace(old_msg, new_msg)

    p.write_text(content, encoding="utf-8")
    print("Successfully patched deckcraft-engine.html")


def patch_gridcraft():
    if "pictureSizingActive" in (ROOT / "gridcraft-engine.html").read_text(encoding="utf-8"): return
    p = ROOT / "gridcraft-engine.html"
    content = p.read_text(encoding="utf-8")

    # 1. Remove AutoSave hijack from checkNativeUiTap
    old_autosave_tap = re.compile(
        r"// 1\) Top-left native AutoSave toggle[^\n]*\n\s*if \(!focusModeActive && lx >= 4 && lx <= 84 && ly >= 2 && ly <= 32\) \{\s*autoSaveEnabled = !autoSaveEnabled;\s*localStorage\.setItem\('wordcraft\.autosave', autoSaveEnabled \? 'true' : 'false'\);\s*showToast\(autoSaveEnabled \? 'AutoSave: ON' : 'AutoSave: OFF'\);\s*return true;\s*\}",
        re.DOTALL
    )
    assert old_autosave_tap.search(content), "AutoSave tap regex not matched in gridcraft-engine.html"
    content = old_autosave_tap.sub(
        "// Native AutoSave interception removed so Eclipse Break (GridCraft) top icons pass through directly to egui!",
        content
    )

    # 2. Add Picture Sizing variables and methods before checkNativeUiTap
    pic_sizing_code = """
      // =========================================================================
      // 4b. TOUCH SCREEN PICTURE SIZING & GESTURE SYSTEM
      // =========================================================================
      let pictureSizingActive = false;
      let currentPictureScalePct = 100;

      function notifyParentHub(data) {
        if (window.parent && window.parent !== window) {
          window.parent.postMessage(data, "*");
        }
      }

      function setPictureSizing(active) {
        pictureSizingActive = !!active;
        showToast(pictureSizingActive ? "🖼️ Picture Sizing: ON (Pinch or drag to resize)" : "Picture Sizing: OFF");
        notifyParentHub({ type: "ob:picture-sizing-state", active: pictureSizingActive, scalePercent: currentPictureScalePct });
      }

      function applyPictureScaleDelta(ratio) {
        if (!ratio || Math.abs(ratio - 1.0) < 0.005) return;
        currentPictureScalePct = Math.max(15, Math.min(300, Math.round(currentPictureScalePct * ratio)));
        applyPictureScale(currentPictureScalePct);
      }

      function applyPictureScale(pct) {
        currentPictureScalePct = Math.max(15, Math.min(300, pct));
        notifyParentHub({ type: "ob:picture-scale-updated", scalePercent: currentPictureScalePct });
        // Synthesize handle drag on active spreadsheet floating image
        const w = window.innerWidth || 390;
        const h = window.innerHeight || 844;
        const cx = Math.round(w * 0.5);
        const cy = Math.round(h * 0.5);
        const baseW = Math.round(w * 0.35);
        const baseH = Math.round(h * 0.25);
        const hx = Math.round(cx + (baseW * 0.5 * (currentPictureScalePct / 100.0)));
        const hy = Math.round(cy + (baseH * 0.5 * (currentPictureScalePct / 100.0)));
        dispatchPointerDownAndMove(hx, hy);
        moveEguiPointerTo(hx, hy, 1);
        dispatchPointerUpAndMove(hx, hy);
        triggerEframeRepaint();
        showToast("Picture Scale: " + currentPictureScalePct + "%", 800);
      }
"""
    assert "function checkNativeUiTap(x, y)" in content
    content = content.replace("function checkNativeUiTap(x, y)", pic_sizing_code + "\n      function checkNativeUiTap(x, y)")

    # 3. Patch touchstart for 2-finger picture pinch and 1-finger picture handle drag
    old_touchstart_2 = """        if (e.touches.length >= 2) {
          if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          }
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          touchState.mode = 'pinch';"""

    new_touchstart_2 = """        if (e.touches.length >= 2) {
          if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text' || touchState.mode === 'dragging_object') {
            dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          }
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          if (pictureSizingActive) {
            touchState.mode = 'pinch_picture';
            touchState.lastDist = getTouchDistance(t1, t2);
            return;
          }
          touchState.mode = 'pinch';"""
    assert old_touchstart_2 in content, "old_touchstart_2 not found in gridcraft"
    content = content.replace(old_touchstart_2, new_touchstart_2)

    # 3b. Patch touchstart 1-finger for picture sizing mode
    old_touchstart_1 = """          touchState.startX = t.clientX;
          touchState.startY = t.clientY;
          touchState.lastX = t.clientX;
          touchState.lastY = t.clientY;
          // ONLY the bottom-right status-bar zoom slider is a drag slider — NEVER the top Ribbon!
          touchState.isSliderDragArea = (ly > (lh - 34) && lx > (lw * 0.55));
          touchState.mode = 'tap_pending';"""

    new_touchstart_1 = """          touchState.startX = t.clientX;
          touchState.startY = t.clientY;
          touchState.lastX = t.clientX;
          touchState.lastY = t.clientY;
          if (pictureSizingActive && ly > 160) {
            clearLongPressTimer();
            touchState.mode = 'dragging_object';
            dispatchPointerDownAndMove(t.clientX, t.clientY);
            return;
          }
          // ONLY the bottom-right status-bar zoom slider is a drag slider — NEVER the top Ribbon!
          touchState.isSliderDragArea = (ly > (lh - 34) && lx > (lw * 0.55));
          touchState.mode = 'tap_pending';"""
    assert old_touchstart_1 in content, "old_touchstart_1 not found in gridcraft"
    content = content.replace(old_touchstart_1, new_touchstart_1)

    # 4. Patch touchmove for pinch_picture and dragging_object
    old_touchmove_1 = """        if (e.touches.length === 1) {"""
    new_touchmove_pinch = """        if (e.touches.length >= 2 && touchState.mode === 'pinch_picture') {
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          const dist = getTouchDistance(t1, t2);
          const ratio = dist / (touchState.lastDist || dist);
          touchState.lastDist = dist;
          applyPictureScaleDelta(ratio);
          return;
        }

        if (e.touches.length === 1) {"""
    assert old_touchmove_1 in content, "old_touchmove_1 not found in gridcraft"
    content = content.replace(old_touchmove_1, new_touchmove_pinch)

    old_touchmove_drag = """          } else if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            moveEguiPointerTo(t.clientX, t.clientY, 1);
            triggerEframeRepaint();
          }"""
    new_touchmove_drag = """          } else if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text' || touchState.mode === 'dragging_object') {
            moveEguiPointerTo(t.clientX, t.clientY, 1);
            triggerEframeRepaint();
          }"""
    assert old_touchmove_drag in content, "old_touchmove_drag not found in gridcraft"
    content = content.replace(old_touchmove_drag, new_touchmove_drag)

    # 5. Patch touchend for dragging_object and pinch_picture
    old_touchend_end = """        } else if (touchState.mode === 'dragging_ui') {"""
    new_touchend_end = """        } else if (touchState.mode === 'dragging_object') {
          dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          touchState.mode = 'none';
        } else if (touchState.mode === 'pinch_picture') {
          touchState.mode = 'none';
        } else if (touchState.mode === 'dragging_ui') {"""
    assert old_touchend_end in content, "old_touchend_end not found in gridcraft"
    content = content.replace(old_touchend_end, new_touchend_end)

    # 6. Patch message listener
    old_msg = """        } else if (msg.type === "ob:toggle-amoled") {"""
    new_msg = """        } else if (msg.type === "ob:set-autosave") {
          autoSaveEnabled = !!msg.enabled;
          localStorage.setItem("wordcraft.autosave", autoSaveEnabled ? "true" : "false");
          showToast(autoSaveEnabled ? "AutoSave: ON" : "AutoSave: OFF");
        } else if (msg.type === "ob:insert-picture" && msg.bytes) {
          const u8 = msg.bytes instanceof Uint8Array ? msg.bytes : new Uint8Array(msg.bytes);
          injectFileIntoWordCraft(msg.fileName || "Picture.png", u8, msg.mimeType || "image/png");
          setPictureSizing(true);
        } else if (msg.type === "ob:toggle-picsize") {
          setPictureSizing(!pictureSizingActive);
        } else if (msg.type === "ob:resize-picture") {
          applyPictureScale(msg.scalePercent || 100);
        } else if (msg.type === "ob:toggle-amoled") {"""
    assert old_msg in content, "old_msg not found in gridcraft"
    content = content.replace(old_msg, new_msg)

    p.write_text(content, encoding="utf-8")
    print("Successfully patched gridcraft-engine.html")


def patch_docbreak():
    if "pictureSizingActive" in (ROOT / "docbreak-engine.html").read_text(encoding="utf-8"): return
    p = ROOT / "docbreak-engine.html"
    content = p.read_text(encoding="utf-8")

    # 1. Add Draw Mode & Picture Sizing variables and methods before checkNativeUiTap
    draw_and_pic_code = """
      // =========================================================================
      // 4b. TOUCH SCREEN DRAW / INKING MODE & PICTURE SIZING SYSTEM
      // =========================================================================
      let drawModeActive = false;
      let pictureSizingActive = false;
      let currentPictureScalePct = 100;

      function notifyParentHub(data) {
        if (window.parent && window.parent !== window) {
          window.parent.postMessage(data, "*");
        }
      }

      function setDrawMode(active) {
        drawModeActive = !!active;
        if (drawModeActive) {
          pictureSizingActive = false;
        }
        showToast(drawModeActive ? "✏️ Draw Mode: ON (Drag to draw ink strokes)" : "✋ Scroll Mode: ON (Drag to scroll)");
        notifyParentHub({ type: "ob:draw-mode-state", active: drawModeActive });
      }

      function setPictureSizing(active) {
        pictureSizingActive = !!active;
        if (pictureSizingActive) {
          drawModeActive = false;
        }
        showToast(pictureSizingActive ? "🖼️ Picture Sizing: ON (Pinch or drag to resize)" : "Picture Sizing: OFF");
        notifyParentHub({ type: "ob:picture-sizing-state", active: pictureSizingActive, scalePercent: currentPictureScalePct });
      }

      function applyPictureScaleDelta(ratio) {
        if (!ratio || Math.abs(ratio - 1.0) < 0.005) return;
        currentPictureScalePct = Math.max(15, Math.min(300, Math.round(currentPictureScalePct * ratio)));
        applyPictureScale(currentPictureScalePct);
      }

      function applyPictureScale(pct) {
        currentPictureScalePct = Math.max(15, Math.min(300, pct));
        notifyParentHub({ type: "ob:picture-scale-updated", scalePercent: currentPictureScalePct });
        // Synthesize handle drag on active document picture
        const w = window.innerWidth || 390;
        const h = window.innerHeight || 844;
        const cx = Math.round(w * 0.5);
        const cy = Math.round(h * 0.45);
        const baseW = Math.round(w * 0.35);
        const baseH = Math.round(h * 0.25);
        const hx = Math.round(cx + (baseW * 0.5 * (currentPictureScalePct / 100.0)));
        const hy = Math.round(cy + (baseH * 0.5 * (currentPictureScalePct / 100.0)));
        dispatchPointerDownAndMove(hx, hy);
        moveEguiPointerTo(hx, hy, 1);
        dispatchPointerUpAndMove(hx, hy);
        triggerEframeRepaint();
        showToast("Picture Scale: " + currentPictureScalePct + "%", 800);
      }
"""
    assert "function checkNativeUiTap(x, y)" in content
    content = content.replace("function checkNativeUiTap(x, y)", draw_and_pic_code + "\n      function checkNativeUiTap(x, y)")

    # 2. Patch touchstart for 2-finger picture pinch and 1-finger draw/picture drag
    old_touchstart_2 = """        if (e.touches.length >= 2) {
          if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          }
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          touchState.mode = 'pinch';"""

    new_touchstart_2 = """        if (e.touches.length >= 2) {
          if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text' || touchState.mode === 'drawing' || touchState.mode === 'dragging_object') {
            dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          }
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          if (pictureSizingActive) {
            touchState.mode = 'pinch_picture';
            touchState.lastDist = getTouchDistance(t1, t2);
            return;
          }
          touchState.mode = 'pinch';"""
    assert old_touchstart_2 in content, "old_touchstart_2 not found in docbreak"
    content = content.replace(old_touchstart_2, new_touchstart_2)

    # 2b. Patch touchstart 1-finger for drawModeActive & pictureSizingActive
    old_touchstart_1 = """          touchState.startX = t.clientX;
          touchState.startY = t.clientY;
          touchState.lastX = t.clientX;
          touchState.lastY = t.clientY;
          // ONLY the bottom-right status-bar zoom slider is a drag slider — NEVER the top Ribbon!
          touchState.isSliderDragArea = (ly > (lh - 34) && lx > (lw * 0.55));
          touchState.mode = 'tap_pending';"""

    new_touchstart_1 = """          touchState.startX = t.clientX;
          touchState.startY = t.clientY;
          touchState.lastX = t.clientX;
          touchState.lastY = t.clientY;
          if (drawModeActive && ly > 160) {
            clearLongPressTimer();
            touchState.mode = 'drawing';
            dispatchPointerDownAndMove(t.clientX, t.clientY);
            return;
          }
          if (pictureSizingActive && ly > 160) {
            clearLongPressTimer();
            touchState.mode = 'dragging_object';
            dispatchPointerDownAndMove(t.clientX, t.clientY);
            return;
          }
          // ONLY the bottom-right status-bar zoom slider is a drag slider — NEVER the top Ribbon!
          touchState.isSliderDragArea = (ly > (lh - 34) && lx > (lw * 0.55));
          touchState.mode = 'tap_pending';"""
    assert old_touchstart_1 in content, "old_touchstart_1 not found in docbreak"
    content = content.replace(old_touchstart_1, new_touchstart_1)

    # 3. Patch touchmove for pinch_picture, drawing, and dragging_object
    old_touchmove_1 = """        if (e.touches.length === 1) {"""
    new_touchmove_pinch = """        if (e.touches.length >= 2 && touchState.mode === 'pinch_picture') {
          const t1 = e.touches[0];
          const t2 = e.touches[1];
          const dist = getTouchDistance(t1, t2);
          const ratio = dist / (touchState.lastDist || dist);
          touchState.lastDist = dist;
          applyPictureScaleDelta(ratio);
          return;
        }

        if (e.touches.length === 1) {"""
    assert old_touchmove_1 in content, "old_touchmove_1 not found in docbreak"
    content = content.replace(old_touchmove_1, new_touchmove_pinch)

    old_touchmove_drag = """          } else if (touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            moveEguiPointerTo(t.clientX, t.clientY, 1);
            triggerEframeRepaint();
          }"""
    new_touchmove_drag = """          } else if (touchState.mode === 'drawing' || touchState.mode === 'dragging_object' || touchState.mode === 'dragging_ui' || touchState.mode === 'selecting_text') {
            moveEguiPointerTo(t.clientX, t.clientY, 1);
            triggerEframeRepaint();
          }"""
    assert old_touchmove_drag in content, "old_touchmove_drag not found in docbreak"
    content = content.replace(old_touchmove_drag, new_touchmove_drag)

    # 4. Patch touchend for drawing, dragging_object, pinch_picture, and Ribbon tab Draw auto-detection
    old_touchend_end = """        } else if (touchState.mode === 'dragging_ui') {"""
    new_touchend_end = """        } else if (touchState.mode === 'drawing') {
          dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          touchState.mode = 'none';
        } else if (touchState.mode === 'dragging_object') {
          dispatchPointerUpAndMove(touchState.lastX, touchState.lastY);
          touchState.mode = 'none';
        } else if (touchState.mode === 'pinch_picture') {
          touchState.mode = 'none';
        } else if (touchState.mode === 'dragging_ui') {"""
    assert old_touchend_end in content, "old_touchend_end not found in docbreak"
    content = content.replace(old_touchend_end, new_touchend_end)

    # 4b. Auto-detect Ribbon "Draw" tab tap
    old_ribbon_tap = """              // Tapped File / Home / Insert / Layout / View tab header or Title Bar
              ribbonFlyoutOpen = false;
              lastRibbonGroupTapped = '';
            }"""
    new_ribbon_tap = """              // Tapped File / Home / Insert / Draw / Layout / View tab header or Title Bar
              ribbonFlyoutOpen = false;
              lastRibbonGroupTapped = '';
              if (ly >= 32 && ly <= 66) {
                if (lx >= 145 && lx <= 215) {
                  setDrawMode(true);
                } else if (lx < 145 || lx > 215) {
                  setDrawMode(false);
                }
              }
            }"""
    assert old_ribbon_tap in content, "old_ribbon_tap not found in docbreak"
    content = content.replace(old_ribbon_tap, new_ribbon_tap)

    # 5. Patch message listener
    old_msg = """        } else if (msg.type === "ob:toggle-amoled") {"""
    new_msg = """        } else if (msg.type === "ob:set-autosave") {
          autoSaveEnabled = !!msg.enabled;
          localStorage.setItem("wordcraft.autosave", autoSaveEnabled ? "true" : "false");
          showToast(autoSaveEnabled ? "AutoSave: ON" : "AutoSave: OFF");
        } else if (msg.type === "ob:toggle-draw") {
          setDrawMode(!drawModeActive);
        } else if (msg.type === "ob:set-draw") {
          setDrawMode(!!msg.active);
        } else if (msg.type === "ob:insert-picture" && msg.bytes) {
          const u8 = msg.bytes instanceof Uint8Array ? msg.bytes : new Uint8Array(msg.bytes);
          injectFileIntoWordCraft(msg.fileName || "Picture.png", u8, msg.mimeType || "image/png");
          setPictureSizing(true);
        } else if (msg.type === "ob:toggle-picsize") {
          setPictureSizing(!pictureSizingActive);
        } else if (msg.type === "ob:resize-picture") {
          applyPictureScale(msg.scalePercent || 100);
        } else if (msg.type === "ob:toggle-amoled") {"""
    assert old_msg in content, "old_msg not found in docbreak"
    content = content.replace(old_msg, new_msg)

    p.write_text(content, encoding="utf-8")
    print("Successfully patched docbreak-engine.html")


def patch_index_html():
    p = ROOT / "index.html"
    content = p.read_text(encoding="utf-8")

    # 1. Add Picture Sizer CSS styles
    pic_sizer_css = """
    /* Picture Sizing Floating Toolbar */
    .ob-pic-sizer {
      position: fixed;
      bottom: calc(16px + env(safe-area-inset-bottom, 0px));
      left: 50%;
      transform: translateX(-50%);
      width: min(92vw, 480px);
      background: rgba(15, 21, 35, 0.96);
      backdrop-filter: blur(16px);
      -webkit-backdrop-filter: blur(16px);
      border: 1px solid var(--ob-border-strong);
      border-radius: 14px;
      padding: 12px 14px;
      box-shadow: 0 12px 36px rgba(0, 0, 0, 0.6);
      z-index: 10000;
      display: flex;
      flex-direction: column;
      gap: 10px;
      animation: obSlideUp 0.2s cubic-bezier(0.16, 1, 0.3, 1);
    }
    .ob-pic-sizer.hidden {
      display: none !important;
    }
    .ob-pic-sizer-header {
      display: flex;
      align-items: center;
      justify-content: space-between;
      border-bottom: 1px solid var(--ob-border);
      padding-bottom: 6px;
    }
    .ob-pic-sizer-title {
      font-size: 13px;
      font-weight: 700;
      color: var(--ob-text);
      display: flex;
      align-items: center;
      gap: 6px;
    }
    .ob-pic-sizer-scale-val {
      background: rgba(59, 130, 246, 0.2);
      color: #60a5fa;
      padding: 2px 7px;
      border-radius: 6px;
      font-size: 11.5px;
      font-family: monospace;
      font-weight: 700;
    }
    .ob-pic-stepper-row {
      display: flex;
      align-items: center;
      gap: 10px;
    }
    .ob-pic-step-btn {
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 4px;
      height: 32px;
      padding: 0 10px;
      border-radius: 8px;
      background: var(--ob-surface-hover);
      border: 1px solid var(--ob-border);
      color: var(--ob-text);
      font-size: 12px;
      font-weight: 600;
      cursor: pointer;
      user-select: none;
      -webkit-user-select: none;
    }
    .ob-pic-step-btn:active {
      background: var(--ob-surface-active);
    }
    .ob-pic-slider {
      flex: 1;
      height: 6px;
      border-radius: 999px;
      background: var(--ob-border-strong);
      outline: none;
      -webkit-appearance: none;
      appearance: none;
      cursor: pointer;
    }
    .ob-pic-slider::-webkit-slider-thumb {
      -webkit-appearance: none;
      appearance: none;
      width: 18px;
      height: 18px;
      border-radius: 50%;
      background: #3b82f6;
      border: 2px solid #ffffff;
      box-shadow: 0 2px 6px rgba(0, 0, 0, 0.4);
      cursor: pointer;
    }
    .ob-pic-presets-row {
      display: flex;
      align-items: center;
      gap: 6px;
      overflow-x: auto;
      scrollbar-width: none;
      -webkit-overflow-scrolling: touch;
      padding-bottom: 2px;
    }
    .ob-pic-presets-row::-webkit-scrollbar {
      display: none;
    }
    .ob-pic-preset-btn {
      flex: 1;
      min-width: 44px;
      height: 28px;
      border-radius: 6px;
      background: var(--ob-surface);
      border: 1px solid var(--ob-border);
      color: var(--ob-text-muted);
      font-size: 11.5px;
      font-weight: 600;
      cursor: pointer;
      text-align: center;
      padding: 0 4px;
      user-select: none;
    }
    .ob-pic-preset-btn.active, .ob-pic-preset-btn:active {
      background: #2563eb;
      color: #ffffff;
      border-color: #3b82f6;
    }
    .ob-pic-touch-hint {
      font-size: 11px;
      color: var(--ob-text-dim);
      display: flex;
      align-items: center;
      gap: 5px;
    }
    .ob-action-icon-btn.active {
      background: rgba(59, 130, 246, 0.25) !important;
      border-color: #3b82f6 !important;
      color: #60a5fa !important;
    }
"""
    assert "</style>" in content
    content = content.replace("</style>", pic_sizer_css + "\n  </style>")

    # 2. Add AutoSave, Draw, Picture, Size buttons to ob-suite-bar-right
    old_suite_bar_right = """      <div class="ob-suite-bar-right">
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-save" title="Save to Android Storage">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/></svg>
          </span>
          <span>Save</span>
        </button>
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-share" title="Share Document">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" y1="13.51" x2="15.42" y2="17.49"/><line x1="15.41" y1="6.51" x2="8.59" y2="10.49"/></svg>
          </span>
        </button>
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-kblock" title="Lock/Unlock Virtual Keyboard">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="2" y="4" width="20" height="16" rx="2"/><line x1="6" y1="8" x2="6.01" y2="8"/><line x1="10" y1="8" x2="10.01" y2="8"/><line x1="14" y1="8" x2="14.01" y2="8"/><line x1="18" y1="8" x2="18.01" y2="8"/><line x1="6" y1="12" x2="6.01" y2="12"/><line x1="18" y1="12" x2="18.01" y2="12"/><line x1="8" y1="16" x2="16" y2="16"/></svg>
          </span>
        </button>
      </div>"""

    new_suite_bar_right = """      <div class="ob-suite-bar-right">
        <!-- Suite AutoSave Toggle Button -->
        <button type="button" class="ob-action-icon-btn active" id="ob-editor-btn-autosave" title="Toggle AutoSave">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/></svg>
          </span>
          <span id="ob-autosave-badge">Auto: ON</span>
        </button>

        <!-- Doc Break Draw / Inking Mode Toggle Button (Doc Break only) -->
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-draw" title="Toggle Draw / Inking Mode (Drag to Draw Strokes)">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.121 2.121 0 0 1 3 3L7 19l-4 1 1-4L16.5 3.5z"/></svg>
          </span>
          <span id="ob-draw-badge">Draw</span>
        </button>

        <!-- Insert Picture Button (All 3 Apps) -->
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-picture" title="Insert Picture from Device Storage">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/></svg>
          </span>
          <span>Picture</span>
        </button>

        <!-- Picture Size Button (All 3 Apps) -->
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-picsize" title="Resize / Scale Picture">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/></svg>
          </span>
          <span>Size</span>
        </button>

        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-save" title="Save to Android Storage">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z"/><polyline points="17 21 17 13 7 13 7 21"/><polyline points="7 3 7 8 15 8"/></svg>
          </span>
          <span>Save</span>
        </button>
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-share" title="Share Document">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><line x1="8.59" y1="13.51" x2="15.42" y2="17.49"/><line x1="15.41" y1="6.51" x2="8.59" y2="10.49"/></svg>
          </span>
        </button>
        <button type="button" class="ob-action-icon-btn" id="ob-editor-btn-kblock" title="Lock/Unlock Virtual Keyboard">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"><rect x="2" y="4" width="20" height="16" rx="2"/><line x1="6" y1="8" x2="6.01" y2="8"/><line x1="10" y1="8" x2="10.01" y2="8"/><line x1="14" y1="8" x2="14.01" y2="8"/><line x1="18" y1="8" x2="18.01" y2="8"/><line x1="6" y1="12" x2="6.01" y2="12"/><line x1="18" y1="12" x2="18.01" y2="12"/><line x1="8" y1="16" x2="16" y2="16"/></svg>
          </span>
        </button>
      </div>"""
    assert old_suite_bar_right in content, "old_suite_bar_right not found in index.html"
    content = content.replace(old_suite_bar_right, new_suite_bar_right)

    # 3. Add Picture Sizer Floating Toolbar HTML and hidden picture file picker
    pic_sizer_html = """
    <!-- Floating Picture Sizing Controller (All 3 Apps) -->
    <div id="ob-pic-sizer" class="ob-pic-sizer hidden" role="region" aria-label="Picture Sizing Controls">
      <div class="ob-pic-sizer-header">
        <div class="ob-pic-sizer-title">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><polyline points="21 15 16 10 5 21"/></svg>
          </span>
          <span>Picture Size &amp; Scale</span>
          <span class="ob-pic-sizer-scale-val" id="ob-pic-scale-val">100%</span>
        </div>
        <button type="button" class="ob-nav-icon-btn" id="ob-btn-close-picsizer" title="Done Sizing">
          <span class="ob-icon" style="width:14px;height:14px;">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>
          </span>
        </button>
      </div>
      <div class="ob-pic-stepper-row">
        <button type="button" class="ob-pic-step-btn" id="ob-pic-step-minus" title="Shrink Picture (-10%)">
          <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><line x1="5" y1="12" x2="19" y2="12"/></svg>
          <span>-10%</span>
        </button>
        <input type="range" class="ob-pic-slider" id="ob-pic-slider" min="15" max="250" value="100" step="5" />
        <button type="button" class="ob-pic-step-btn" id="ob-pic-step-plus" title="Enlarge Picture (+10%)">
          <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>
          <span>+10%</span>
        </button>
      </div>
      <div class="ob-pic-presets-row">
        <button type="button" class="ob-pic-preset-btn" data-scale="25">25%</button>
        <button type="button" class="ob-pic-preset-btn" data-scale="50">50%</button>
        <button type="button" class="ob-pic-preset-btn" data-scale="75">75%</button>
        <button type="button" class="ob-pic-preset-btn active" data-scale="100">100%</button>
        <button type="button" class="ob-pic-preset-btn" data-scale="125">125%</button>
        <button type="button" class="ob-pic-preset-btn" data-scale="150">150%</button>
        <button type="button" class="ob-pic-preset-btn" data-scale="200">200%</button>
        <button type="button" class="ob-pic-preset-btn" id="ob-pic-preset-fit" data-scale="100">Fit</button>
      </div>
      <div class="ob-pic-touch-hint">
        <svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>
        <span>Touch tip: Pinch with 2 fingers or drag corner handles on canvas to resize</span>
      </div>
    </div>

    <!-- Hidden Picture Input for Web/Browser fallback -->
    <input type="file" id="ob-suite-picture-picker" accept="image/png,image/jpeg,image/webp,image/gif,image/bmp" style="display:none;" />
"""
    assert "</section>" in content
    content = content.replace("</section>", "</section>" + pic_sizer_html)

    # 4. Add AutoSave row in Settings modal
    old_settings_row = """        <!-- AMOLED Dark Mode Row -->
        <div class="ob-settings-row">
          <div class="ob-settings-info">
            <div class="ob-settings-label">AMOLED True-Black Dark Mode</div>
            <div class="ob-settings-desc">Pure #000000 black background for OLED screens &amp; battery saving.</div>
          </div>
          <label class="ob-toggle">
            <input type="checkbox" id="ob-toggle-amoled-input">
            <span class="ob-toggle-slider"></span>
          </label>
        </div>"""

    new_settings_row = """        <!-- AutoSave Toggle Row -->
        <div class="ob-settings-row">
          <div class="ob-settings-info">
            <div class="ob-settings-label">AutoSave Projects</div>
            <div class="ob-settings-desc">Automatically save state every 3 seconds of inactivity and on minimizing.</div>
          </div>
          <label class="ob-toggle">
            <input type="checkbox" id="ob-toggle-autosave-input" checked>
            <span class="ob-toggle-slider"></span>
          </label>
        </div>

        <!-- AMOLED Dark Mode Row -->
        <div class="ob-settings-row">
          <div class="ob-settings-info">
            <div class="ob-settings-label">AMOLED True-Black Dark Mode</div>
            <div class="ob-settings-desc">Pure #000000 black background for OLED screens &amp; battery saving.</div>
          </div>
          <label class="ob-toggle">
            <input type="checkbox" id="ob-toggle-amoled-input">
            <span class="ob-toggle-slider"></span>
          </label>
        </div>"""
    assert old_settings_row in content, "old_settings_row not found in index.html"
    content = content.replace(old_settings_row, new_settings_row)

    # 5. Wire up JavaScript for AutoSave, Draw Mode, Insert Picture, Picture Sizing
    js_wiring = """
      let isAutoSaveActive = localStorage.getItem("officebreak.autosave") !== "false";
      let isDrawModeActive = false;
      let isPicSizingActive = false;
      let currentPicScale = 100;

      const autoSaveBtn = document.getElementById("ob-editor-btn-autosave");
      const autoSaveBadge = document.getElementById("ob-autosave-badge");
      const autoSaveInput = document.getElementById("ob-toggle-autosave-input");
      const drawBtn = document.getElementById("ob-editor-btn-draw");
      const drawBadge = document.getElementById("ob-draw-badge");
      const pictureBtn = document.getElementById("ob-editor-btn-picture");
      const picSizeBtn = document.getElementById("ob-editor-btn-picsize");
      const picSizerEl = document.getElementById("ob-pic-sizer");
      const picScaleValEl = document.getElementById("ob-pic-scale-val");
      const picSliderEl = document.getElementById("ob-pic-slider");
      const picStepMinusBtn = document.getElementById("ob-pic-step-minus");
      const picStepPlusBtn = document.getElementById("ob-pic-step-plus");
      const picCloseBtn = document.getElementById("ob-btn-close-picsizer");
      const picPickerEl = document.getElementById("ob-suite-picture-picker");

      function updateAutoSaveUI(active) {
        isAutoSaveActive = active;
        localStorage.setItem("officebreak.autosave", isAutoSaveActive ? "true" : "false");
        if (autoSaveBtn) {
          if (isAutoSaveActive) {
            autoSaveBtn.classList.add("active");
            if (autoSaveBadge) autoSaveBadge.textContent = "Auto: ON";
          } else {
            autoSaveBtn.classList.remove("active");
            if (autoSaveBadge) autoSaveBadge.textContent = "Auto: OFF";
          }
        }
        if (autoSaveInput) {
          autoSaveInput.checked = isAutoSaveActive;
        }
      }
      updateAutoSaveUI(isAutoSaveActive);

      if (autoSaveBtn) {
        autoSaveBtn.addEventListener("click", function () {
          updateAutoSaveUI(!isAutoSaveActive);
          showToast(isAutoSaveActive ? "AutoSave: ON" : "AutoSave: OFF");
          if (activeEngineFrame && activeEngineFrame.contentWindow) {
            activeEngineFrame.contentWindow.postMessage({ type: "ob:set-autosave", enabled: isAutoSaveActive }, "*");
          }
        });
      }

      if (autoSaveInput) {
        autoSaveInput.addEventListener("change", function () {
          updateAutoSaveUI(!!autoSaveInput.checked);
          showToast(isAutoSaveActive ? "AutoSave: ON" : "AutoSave: OFF");
          if (activeEngineFrame && activeEngineFrame.contentWindow) {
            activeEngineFrame.contentWindow.postMessage({ type: "ob:set-autosave", enabled: isAutoSaveActive }, "*");
          }
        });
      }

      // Draw Mode Toggle (Doc Break only)
      if (drawBtn) {
        drawBtn.addEventListener("click", function () {
          if (activeEngineFrame && activeEngineFrame.contentWindow) {
            activeEngineFrame.contentWindow.postMessage({ type: "ob:toggle-draw" }, "*");
          }
        });
      }

      function updateDrawUI(active) {
        isDrawModeActive = !!active;
        if (drawBtn) {
          if (isDrawModeActive) {
            drawBtn.classList.add("active");
            if (drawBadge) drawBadge.textContent = "✏️ Draw ON";
          } else {
            drawBtn.classList.remove("active");
            if (drawBadge) drawBadge.textContent = "Draw";
          }
        }
      }

      // Insert Picture across all 3 apps
      function triggerPicturePicker() {
        if (window.location.protocol === "file:" && cmdFrame) {
          cmdFrame.src = "wordcraft://pick-image?" + Date.now();
        } else if (picPickerEl) {
          picPickerEl.value = "";
          picPickerEl.click();
        }
      }

      if (pictureBtn) {
        pictureBtn.addEventListener("click", triggerPicturePicker);
      }

      if (picPickerEl) {
        picPickerEl.addEventListener("change", async function () {
          const file = picPickerEl.files && picPickerEl.files[0];
          if (!file) return;
          const ab = await file.arrayBuffer();
          const u8 = new Uint8Array(ab);
          injectPickedImage(file.name, u8, file.type || "image/png");
        });
      }

      function injectPickedImage(name, u8, mime) {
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
      }

      window.onAndroidImagePicked = function (mimeType, b64Data) {
        try {
          const ext = (mimeType && mimeType.indexOf("jpeg") !== -1) ? "jpg" : "png";
          const bytes = Shared.base64ToBytes(b64Data);
          injectPickedImage("Picture." + ext, bytes, mimeType || "image/png");
        } catch (err) {
          showToast("Could not insert image: " + err.message);
        }
      };

      // Picture Sizing Controller
      function setPicSizerVisible(visible) {
        isPicSizingActive = !!visible;
        if (picSizerEl) {
          if (isPicSizingActive) {
            picSizerEl.classList.remove("hidden");
            if (picSizeBtn) picSizeBtn.classList.add("active");
          } else {
            picSizerEl.classList.add("hidden");
            if (picSizeBtn) picSizeBtn.classList.remove("active");
          }
        }
        if (activeEngineFrame && activeEngineFrame.contentWindow) {
          activeEngineFrame.contentWindow.postMessage({ type: "ob:toggle-picsize", active: isPicSizingActive }, "*");
        }
      }

      if (picSizeBtn) {
        picSizeBtn.addEventListener("click", function () {
          setPicSizerVisible(!isPicSizingActive);
        });
      }

      if (picCloseBtn) {
        picCloseBtn.addEventListener("click", function () {
          setPicSizerVisible(false);
          showToast("Picture size applied");
        });
      }

      function applyScaleFromHub(scale) {
        currentPicScale = Math.max(15, Math.min(250, Math.round(scale)));
        if (picScaleValEl) picScaleValEl.textContent = currentPicScale + "%";
        if (picSliderEl) picSliderEl.value = currentPicScale;
        document.querySelectorAll(".ob-pic-preset-btn").forEach(function (btn) {
          btn.classList.toggle("active", btn.getAttribute("data-scale") === String(currentPicScale));
        });
        if (activeEngineFrame && activeEngineFrame.contentWindow) {
          activeEngineFrame.contentWindow.postMessage({ type: "ob:resize-picture", scalePercent: currentPicScale }, "*");
        }
      }

      if (picSliderEl) {
        picSliderEl.addEventListener("input", function () {
          applyScaleFromHub(Number(picSliderEl.value));
        });
      }

      if (picStepMinusBtn) {
        picStepMinusBtn.addEventListener("click", function () {
          applyScaleFromHub(currentPicScale - 10);
        });
      }

      if (picStepPlusBtn) {
        picStepPlusBtn.addEventListener("click", function () {
          applyScaleFromHub(currentPicScale + 10);
        });
      }

      document.querySelectorAll(".ob-pic-preset-btn").forEach(function (btn) {
        btn.addEventListener("click", function () {
          const s = Number(btn.getAttribute("data-scale") || 100);
          applyScaleFromHub(s);
        });
      });
"""
    assert "window.addEventListener(\"message\", function (e) {" in content
    content = content.replace("window.addEventListener(\"message\", function (e) {", js_wiring + "\n      window.addEventListener(\"message\", function (e) {")

    # 6. Update openEditor to show/hide Draw button and set AutoSave on engine load
    old_open_editor_end = """        document.getElementById("ob-active-app-badge").textContent = cfg.label;
        document.getElementById("ob-active-doc-title").textContent = meta.title;

        hubView.classList.add("hidden");
        editorShell.classList.remove("hidden");"""

    new_open_editor_end = """        document.getElementById("ob-active-app-badge").textContent = cfg.label;
        document.getElementById("ob-active-doc-title").textContent = meta.title;

        // Show Draw button ONLY for Doc Break
        if (drawBtn) {
          drawBtn.style.display = (meta.appType === "docbreak") ? "flex" : "none";
        }
        updateDrawUI(false);
        setPicSizerVisible(false);

        hubView.classList.add("hidden");
        editorShell.classList.remove("hidden");"""
    assert old_open_editor_end in content, "old_open_editor_end not found in index.html"
    content = content.replace(old_open_editor_end, new_open_editor_end)

    # 7. Add message handlers in index.html for child engine events
    old_msg_listen = """        if (msg.type === "ob:project-saved") {
          refreshFeed();
        }"""

    new_msg_listen = """        if (msg.type === "ob:project-saved") {
          refreshFeed();
        } else if (msg.type === "ob:kblock-state") {
          const btn = document.getElementById("ob-editor-btn-kblock");
          if (btn) btn.classList.toggle("active", !!msg.locked);
        } else if (msg.type === "ob:draw-mode-state") {
          updateDrawUI(!!msg.active);
        } else if (msg.type === "ob:picture-sizing-state") {
          setPicSizerVisible(!!msg.active);
        } else if (msg.type === "ob:picture-scale-updated" && msg.scalePercent) {
          currentPicScale = msg.scalePercent;
          if (picScaleValEl) picScaleValEl.textContent = currentPicScale + "%";
          if (picSliderEl) picSliderEl.value = currentPicScale;
        } else if (msg.type === "ob:engine-ready") {
          if (activeEngineFrame && activeEngineFrame.contentWindow) {
            activeEngineFrame.contentWindow.postMessage({ type: "ob:set-autosave", enabled: isAutoSaveActive }, "*");
          }
        }"""
    assert old_msg_listen in content, "old_msg_listen not found in index.html"
    content = content.replace(old_msg_listen, new_msg_listen)

    p.write_text(content, encoding="utf-8")
    print("Successfully patched index.html")


if __name__ == "__main__":
    patch_deckcraft()
    patch_gridcraft()
    patch_docbreak()
    patch_index_html()
    print("ALL FILES SUCCESSFULLY PATCHED!")
