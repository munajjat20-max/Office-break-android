#!/usr/bin/env python3
"""
Applies all 5 v2.6.3 tablet UI/UX, Font Search, and Touch-Only Keyboard Lock fixes to:
- gridcraft-engine.html and deckcraft-engine.html (index.html and docbreak-engine.html already patched)
- MainActivity.java, WebBridge.java, android/app/build.gradle
- scripts/build_sdk_stubs_and_androidx.py, scripts/build_real_v262_apk.py
"""

import re
from pathlib import Path

ROOT = Path("/working_dir/c_86745e9ed7b340a2/office-break")


def patch_remaining_engine_html(filename: str) -> None:
    p = ROOT / filename
    s = p.read_text(encoding="utf-8")
    if "focusImeBridgeRespectingLock" in s:
        print(f"{filename} already patched.")
        return

    # 1. Fix guardedElementFocus
    old_focus_block = """      const origHtmlFocus = HTMLElement.prototype.focus;
      const origInputFocus = HTMLInputElement.prototype.focus;
      function guardedElementFocus(options) {
        const ef = getEframeInput();
        if (keyboardLocked && (this === imeBridge || this === ef || this === canvas)) {
          try { this.blur(); } catch (_) {}
          return;
        }
        // Never allow <canvas> or eframe's internal input (`ef`) to steal DOM focus from `#ime-bridge`!
        if (this === canvas || this === ef || (this && this.tagName === 'INPUT' && this !== imeBridge && this.id !== 'rfd-input')) {
          if (!keyboardLocked && keyboardVisible && imeBridge && true) {
            return origHtmlFocus.call(imeBridge, { preventScroll: true });
          }
          return;
        }
        return origHtmlFocus.call(this, options);
      }
      HTMLElement.prototype.focus = guardedElementFocus;
      HTMLInputElement.prototype.focus = guardedElementFocus;
      if (canvas) {
        canvas.removeAttribute('tabindex');
        canvas.addEventListener('focus', function () {
          if (!keyboardLocked && keyboardVisible && imeBridge && true) {
            origHtmlFocus.call(imeBridge, { preventScroll: true });
          }
        }, true);
      }"""

    new_focus_block = """      const origHtmlFocus = HTMLElement.prototype.focus;
      const origInputFocus = HTMLInputElement.prototype.focus;
      function focusImeBridgeRespectingLock() {
        window.__obEguiTextAgentActive = true;
        if (!imeBridge) return;
        imeBridge.readOnly = false;
        imeBridge.removeAttribute('readonly');
        const efInput = getEframeInput();
        if (efInput) {
          efInput.readOnly = false;
          efInput.removeAttribute('readonly');
        }
        if (keyboardLocked) {
          imeBridge.setAttribute('inputmode', 'none');
          if (efInput) efInput.setAttribute('inputmode', 'none');
          sendBridgeUrl('wordcraft://kbd-lock?' + Date.now());
          origInputFocus.call(imeBridge, { preventScroll: true });
          keyboardVisible = false;
        } else {
          imeBridge.setAttribute('inputmode', 'text');
          if (efInput) efInput.setAttribute('inputmode', 'text');
          sendBridgeUrl('wordcraft://kbd-unlock?' + Date.now());
          origInputFocus.call(imeBridge, { preventScroll: true });
          keyboardVisible = true;
        }
        if (!nativeSelectionModeActive) {
          if (imeBridge.value.length < IME_SENTINEL.length) {
            resetImeBridgeToSentinel();
          }
          try {
            imeBridge.setSelectionRange(imeBridge.value.length, imeBridge.value.length);
          } catch (_) {}
        }
      }
      window.__obOnEguiWantsKeyboard = focusImeBridgeRespectingLock;

      function guardedElementFocus(options) {
        const ef = getEframeInput();
        if (this === canvas || this === ef || (this && this.tagName === 'INPUT' && this !== imeBridge && this.id !== 'rfd-input')) {
          focusImeBridgeRespectingLock();
          return;
        }
        return origHtmlFocus.call(this, options);
      }
      HTMLElement.prototype.focus = guardedElementFocus;
      HTMLInputElement.prototype.focus = guardedElementFocus;
      if (canvas) {
        canvas.removeAttribute('tabindex');
        canvas.addEventListener('focus', function () {
          focusImeBridgeRespectingLock();
        }, true);
      }"""

    assert old_focus_block in s, f"Missing old_focus_block in {filename}"
    s = s.replace(old_focus_block, new_focus_block, 1)

    # 2. Fix showVirtualKeyboard, hideVirtualKeyboard, setKeyboardLocked, and imeBridge focus listener
    old_kblock_block = """      function showVirtualKeyboard(forceUnlock) {
        if (forceUnlock && keyboardLocked) {
          keyboardLocked = false;
        }
        if (keyboardLocked) return;

        imeBridge.readOnly = false;
        imeBridge.removeAttribute('readonly');
        imeBridge.setAttribute('inputmode', 'text');
        if (!nativeSelectionModeActive) {
          if (imeBridge.value.length < IME_SENTINEL.length || imeBridge.value.indexOf('Select all') !== -1 || imeBridge.value.indexOf('Document') !== -1) {
            resetImeBridgeToSentinel();
          }
        }
        sendBridgeUrl('wordcraft://kbd-unlock?' + Date.now());
        origInputFocus.call(imeBridge, { preventScroll: true });
        if (!nativeSelectionModeActive) {
          try {
            imeBridge.setSelectionRange(imeBridge.value.length, imeBridge.value.length);
          } catch (_) {}
        }
        keyboardVisible = true;
      }

      function hideVirtualKeyboard() {
        keyboardVisible = false;
        imeBridge.blur();
        const efInput = getEframeInput();
        if (efInput) efInput.blur();
        if (keyboardLocked) {
          sendBridgeUrl('wordcraft://kbd-lock?' + Date.now());
        }
      }

      function setKeyboardLocked(locked) {
        keyboardLocked = !!locked;
        lastKbLockToggleTime = performance.now();
        if (keyboardLocked) {
          imeBridge.readOnly = true;
          imeBridge.setAttribute('readonly', 'readonly');
          imeBridge.setAttribute('inputmode', 'none');
          const efInput = getEframeInput();
          if (efInput) {
            efInput.readOnly = true;
            efInput.setAttribute('readonly', 'readonly');
            efInput.setAttribute('inputmode', 'none');
          }
          hideVirtualKeyboard();
          showToast('Keyboard: LOCKED');
        } else {
          imeBridge.readOnly = false;
          imeBridge.removeAttribute('readonly');
          imeBridge.setAttribute('inputmode', 'text');
          const efInput = getEframeInput();
          if (efInput) {
            efInput.readOnly = false;
            efInput.removeAttribute('readonly');
            efInput.setAttribute('inputmode', 'text');
          }
          showToast('Keyboard: UNLOCKED (tap page to type)');
        }
      }

      const origWindowOpen = window.open ? window.open.bind(window) : null;
      window.open = function (url, target, features) {
        if (typeof url === 'string' && url.indexOf('discord.gg') !== -1) {
          setKeyboardLocked(!keyboardLocked);
          return null;
        }
        return origWindowOpen ? origWindowOpen(url, target, features) : null;
      };

      imeBridge.addEventListener('focus', function () {
        if (keyboardLocked) {
          imeBridge.blur();
          keyboardVisible = false;
        } else {"""

    new_kblock_block = """      function showVirtualKeyboard(forceUnlock) {
        if (forceUnlock && keyboardLocked) {
          keyboardLocked = false;
        }
        focusImeBridgeRespectingLock();
      }

      function hideVirtualKeyboard() {
        keyboardVisible = false;
        imeBridge.readOnly = false;
        imeBridge.removeAttribute('readonly');
        imeBridge.setAttribute('inputmode', 'none');
        const efInput = getEframeInput();
        if (efInput) {
          efInput.readOnly = false;
          efInput.removeAttribute('readonly');
          efInput.setAttribute('inputmode', 'none');
        }
        sendBridgeUrl('wordcraft://kbd-lock?' + Date.now());
        origInputFocus.call(imeBridge, { preventScroll: true });
      }

      function setKeyboardLocked(locked) {
        keyboardLocked = !!locked;
        lastKbLockToggleTime = performance.now();
        if (keyboardLocked) {
          hideVirtualKeyboard();
          showToast('Touch Keyboard: LOCKED (Physical keyboard active)');
        } else {
          showVirtualKeyboard(false);
          showToast('Touch Keyboard: UNLOCKED');
        }
      }

      const origWindowOpen = window.open ? window.open.bind(window) : null;
      window.open = function (url, target, features) {
        if (typeof url === 'string' && url.indexOf('discord.gg') !== -1) {
          setKeyboardLocked(!keyboardLocked);
          return null;
        }
        return origWindowOpen ? origWindowOpen(url, target, features) : null;
      };

      imeBridge.addEventListener('focus', function () {
        imeBridge.readOnly = false;
        imeBridge.removeAttribute('readonly');
        if (keyboardLocked) {
          imeBridge.setAttribute('inputmode', 'none');
          keyboardVisible = false;
          if (!nativeSelectionModeActive && imeBridge.value.length < IME_SENTINEL.length) {
            resetImeBridgeToSentinel();
          }
        } else {"""

    assert old_kblock_block in s, f"Missing old_kblock_block in {filename}"
    s = s.replace(old_kblock_block, new_kblock_block, 1)

    # 3. Fix dispatchRhythmicTap
    old_rhythmic_tap = """      function dispatchRhythmicTap(x, y, onComplete) {
        const ix = Math.round(x);
        const iy = Math.round(y);
        dispatchPointerDownAndMove(ix, iy);
        dispatchPointerUpAndMove(ix, iy);
        if (typeof onComplete === 'function') {
          onComplete();
        }
      }"""

    new_rhythmic_tap = """      function dispatchRhythmicTap(x, y, onComplete) {
        const ix = Math.round(x);
        const iy = Math.round(y);
        dispatchPointerDownAndMove(ix, iy);
        triggerEframeRepaint();
        requestAnimationFrame(function () {
          dispatchPointerUpAndMove(ix, iy);
          if (typeof onComplete === 'function') {
            onComplete();
          }
        });
      }"""

    assert old_rhythmic_tap in s, f"Missing old_rhythmic_tap in {filename}"
    s = s.replace(old_rhythmic_tap, new_rhythmic_tap, 1)

    # 4. In deckcraft-engine.html: prevent sendTextToEframe from tapping the slide canvas when ribbonFlyoutOpen or __obEguiTextAgentActive is true!
    if filename == "deckcraft-engine.html":
        old_deck_send = """      var slideTextEditActive = false;
      function sendTextToEframe(text) {
        if (!text) return;
        if (!slideTextEditActive) {"""
        new_deck_send = """      var slideTextEditActive = false;
      function sendTextToEframe(text) {
        if (!text) return;
        if (!slideTextEditActive && !ribbonFlyoutOpen && !window.__obEguiTextAgentActive) {"""
        assert old_deck_send in s, "Missing old_deck_send in deckcraft-engine.html"
        s = s.replace(old_deck_send, new_deck_send, 1)

    # 5. Fix touchend dispatch block in gridcraft-engine.html and deckcraft-engine.html
    s = re.sub(
        r"dispatchRhythmicTap\(sx, sy, function \(\) \{[\s\S]*?if \(isPageTap\) \{[\s\S]*?hideVirtualKeyboard\(\);\s*\}\s*\}\s*\}\);",
        """const isSearchOrFontInputTap = (
            (ly <= 36 && lx > 420) ||
            (activeRibbonTab === 'home' && ly >= 62 && ly <= 104 && lx >= 95 && lx <= 360) ||
            (isFlyoutMenuTap && lastRibbonGroupTapped === 'font')
          );
          dispatchRhythmicTap(sx, sy, function () {
            if (isPageTap && typeof hasUncommittedCellEdit !== 'undefined' && hasUncommittedCellEdit) {
              hasUncommittedCellEdit = false;
              scheduleAutoSave();
            }
            if (typeof isDoubleTapOnPage !== 'undefined' && isDoubleTapOnPage) {
              dispatchPointerDownAndMove(sx, sy);
              dispatchPointerUpAndMove(sx, sy);
            }
            if (typeof slideTextEditActive !== 'undefined' && (isDoubleTapOnPage || (isPageTap && !slideTextEditActive))) {
              slideTextEditActive = true;
            }
            if (isPageTap || isSearchOrFontInputTap) {
              positionImeBridgeAt(sx, sy, false);
              focusImeBridgeRespectingLock();
            } else if (keyboardLocked) {
              focusImeBridgeRespectingLock();
            }
          });""",
        s,
        count=1,
    )

    # 6. Fix flushAtomicAutoSave
    s = s.replace(
        "            pendingSaveResolvers.push(done);\n            triggerSilentAutoSaveNow(true);",
        "            pendingSaveResolvers.push(done);\n            triggerSilentAutoSaveNow(isExitOrManual);",
    )

    # 7. Fix Unified PC & Physical Hardware Keyboard Listener
    old_win_keydown = """      // Unified PC Keyboard Shortcut Listener
      window.addEventListener("keydown", function (e) {
        const mod = e.ctrlKey || e.metaKey;
        const k = (e.key || "").toLowerCase();"""

    new_win_keydown = """      // Unified PC & Physical Hardware Keyboard Listener (always active, even when Touch Keyboard is locked)
      window.addEventListener("keydown", function (e) {
        if (e.target === imeBridge) return;
        const mod = e.ctrlKey || e.metaKey;
        const k = (e.key || "").toLowerCase();
        if (!mod && !e.altKey && !e.isComposing) {
          if (e.key === "Backspace" || e.keyCode === 8) {
            e.preventDefault();
            e.stopPropagation();
            focusImeBridgeRespectingLock();
            dispatchSyntheticKey("Backspace", "Backspace", 8);
            scheduleAutoSave();
            return;
          }
          if (e.key === "Enter" || e.keyCode === 13) {
            e.preventDefault();
            e.stopPropagation();
            focusImeBridgeRespectingLock();
            dispatchSyntheticKey("Enter", "Enter", 13);
            scheduleAutoSave();
            return;
          }
          if (e.key && e.key.length === 1) {
            e.preventDefault();
            e.stopPropagation();
            focusImeBridgeRespectingLock();
            sendTextToEframe(e.key);
            return;
          }
        }"""

    assert old_win_keydown in s, f"Missing old_win_keydown in {filename}"
    s = s.replace(old_win_keydown, new_win_keydown, 1)

    s = s.replace("v2.6.2", "v2.6.3")
    p.write_text(s, encoding="utf-8")
    print(f"Patched {filename} successfully.")


def patch_java_and_build_scripts() -> None:
    # 1. Update WebBridge.java so wordcraft://kbd-lock hides ONLY the soft keyboard without clearing WebView focus!
    wb_path = ROOT / "android/app/src/main/java/com/storytold/officebreak/WebBridge.java"
    wb = wb_path.read_text(encoding="utf-8")
    wb = wb.replace(
        """            if (url.startsWith("wordcraft://kbd-lock")) {
                view.clearFocus();
                return true;
            }
            if (url.startsWith("wordcraft://kbd-unlock")) {
                view.requestFocus();
                return true;
            }""",
        """            if (url.startsWith("wordcraft://kbd-lock")) {
                activity.hideSoftKeyboardOnly();
                return true;
            }
            if (url.startsWith("wordcraft://kbd-unlock")) {
                activity.unlockSoftKeyboard();
                return true;
            }""",
    )
    wb_path.write_text(wb, encoding="utf-8")

    # 2. Update MainActivity.java to add hideSoftKeyboardOnly() and unlockSoftKeyboard() using InputMethodManager
    ma_path = ROOT / "android/app/src/main/java/com/storytold/officebreak/MainActivity.java"
    ma = ma_path.read_text(encoding="utf-8")
    if "import android.view.inputmethod.InputMethodManager;" not in ma:
        ma = ma.replace(
            "import android.view.Window;\n",
            "import android.view.Window;\nimport android.view.inputmethod.InputMethodManager;\n",
            1,
        )
    if "public void hideSoftKeyboardOnly()" not in ma:
        ma = ma.replace(
            "    public void setBackInterceptEnabled(boolean enabled) {",
            """    public void hideSoftKeyboardOnly() {
        if (webView != null) {
            webView.requestFocus();
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (imm != null) {
                imm.hideSoftInputFromWindow(webView.getWindowToken(), 0);
            }
        }
    }

    public void unlockSoftKeyboard() {
        if (webView != null) {
            webView.requestFocus();
        }
    }

    public void setBackInterceptEnabled(boolean enabled) {""",
            1,
        )
    ma = ma.replace("v2.6.2", "v2.6.3")
    ma_path.write_text(ma, encoding="utf-8")

    # 3. Update android/app/build.gradle to versionCode 263 / versionName "2.6.3"
    bg_path = ROOT / "android/app/build.gradle"
    bg = bg_path.read_text(encoding="utf-8")
    bg = bg.replace("versionCode 262", "versionCode 263").replace('versionName "2.6.2"', 'versionName "2.6.3"')
    bg_path.write_text(bg, encoding="utf-8")

    # 4. Update scripts/build_sdk_stubs_and_androidx.py with IBinder, InputMethodManager, getWindowToken(), consumeSystemWindowInsets(), and version 2.6.3
    stubs_path = ROOT / "scripts/build_sdk_stubs_and_androidx.py"
    st = stubs_path.read_text(encoding="utf-8")
    if "android/os/IBinder.java" not in st:
        st = st.replace(
            '    "android/os/Bundle.java": """\npackage android.os;\npublic class Bundle {}\n""",',
            '    "android/os/Bundle.java": """\npackage android.os;\npublic class Bundle {}\n""",\n'
            '    "android/os/IBinder.java": """\npackage android.os;\npublic interface IBinder {}\n""",\n'
            '    "android/view/inputmethod/InputMethodManager.java": """\npackage android.view.inputmethod;\nimport android.os.IBinder;\npublic final class InputMethodManager {\n    public boolean hideSoftInputFromWindow(IBinder windowToken, int flags) { return false; }\n}\n""",',
            1,
        )
    st = st.replace(
        '    public static final String CLIPBOARD_SERVICE = "clipboard";',
        '    public static final String CLIPBOARD_SERVICE = "clipboard";\n    public static final String INPUT_METHOD_SERVICE = "input_method";',
    )
    st = st.replace(
        '    public int getSystemWindowInsetBottom() { return 0; }',
        '    public int getSystemWindowInsetBottom() { return 0; }\n    public WindowInsets consumeSystemWindowInsets() { return this; }',
    )
    st = st.replace(
        '    public boolean post(Runnable action) { return false; }',
        '    public boolean post(Runnable action) { return false; }\n    public android.os.IBinder getWindowToken() { return null; }',
    )
    st = st.replace(
        """        v.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                listener.onApplyWindowInsets(view, new WindowInsetsCompat(insets));
                return insets;
            }
        });""",
        """        v.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            @SuppressWarnings("deprecation")
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                listener.onApplyWindowInsets(view, new WindowInsetsCompat(insets));
                return insets != null ? insets.consumeSystemWindowInsets() : null;
            }
        });""",
    )
    st = st.replace("VERSION_CODE = 262;", "VERSION_CODE = 263;").replace('VERSION_NAME = "2.6.2";', 'VERSION_NAME = "2.6.3";')
    stubs_path.write_text(st, encoding="utf-8")

    # 5. Update scripts/build_real_v262_apk.py to build versionCode 263 / versionName "2.6.3" -> office-break-v2.6.3.apk
    b_path = ROOT / "scripts/build_real_v262_apk.py"
    b = b_path.read_text(encoding="utf-8")
    b = b.replace('attr_int(NS_URI, "versionCode", 262, TYPE_INT_DEC)', 'attr_int(NS_URI, "versionCode", 263, TYPE_INT_DEC)')
    b = b.replace('"2.6.2"', '"2.6.3"')
    b = b.replace("office-break-v2.6.2.apk", "office-break-v2.6.3.apk")
    b_path.write_text(b, encoding="utf-8")
    print("Patched Java files, Android stubs, and APK builder to v2.6.3.")


def main() -> None:
    patch_remaining_engine_html("gridcraft-engine.html")
    patch_remaining_engine_html("deckcraft-engine.html")
    patch_java_and_build_scripts()


if __name__ == "__main__":
    main()
