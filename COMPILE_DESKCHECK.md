# Office Break v2.6.2 — Android API & Java Compile Desk-Check (`COMPILE_DESKCHECK.md`)

**Status: NOT COMPILED** *(No `javac`, `d8`, `aapt2`, or Android SDK `android.jar` is installed in the sandbox VM. All Java files below were desk-checked line-by-line against Android SDK API 29–36, `androidx.webkit:webkit:1.12.1`, `androidx.activity:activity:1.9.3`, and `androidx.core:core:1.15.0`.)*

## 1. Line-by-Line Findings & Fixes Table

| File | Line(s) | Problem Found | Fix Applied |
| :--- | :--- | :--- | :--- |
| `ObNative.java` | `192` | Called `migration.saveMigrationSettings(settingsJson)` on `MigrationManager`, but `MigrationManager.java` line 89 declares the method as `saveSettingsJson(String)`. Would fail `javac` with `cannot find symbol: method saveMigrationSettings(String)`. | Changed `ObNative.java` line 192 to `migration.saveSettingsJson(settingsJson);`. |
| `ObNative.java` | `9` | Unused import `java.nio.charset.StandardCharsets;`. | Removed unused import. |
| `MainActivity.java` | `84–85` | `requestWindowFeature(Window.FEATURE_NO_TITLE)` was called after `super.onCreate(savedInstanceState)`. In `ComponentActivity`, requesting window features after `super.onCreate` can throw `AndroidRuntimeException` if the decor view is initialized during `super.onCreate`. | Moved `requestWindowFeature(Window.FEATURE_NO_TITLE)` before `super.onCreate(savedInstanceState)`. |
| `MainActivity.java` | `101–117` | `ViewCompat.setOnApplyWindowInsetsListener` was registered without calling `WindowCompat.setDecorFitsSystemWindows(window, false)`, and `window.setStatusBarColor` / `setNavigationBarColor` are deprecated in API 35–36 (`compileSdk 36`). | Added `WindowCompat.setDecorFitsSystemWindows(window, false)` and `@SuppressWarnings("deprecation")` on `onCreate`. |
| `MainActivity.java` | `186–208` | `migrationWebView` (`new WebView(this)`) was never attached to a parent `ViewGroup`, which can stall WebView IndexedDB callbacks on some Chromium builds, and needed `removeView` before `destroy()`. | Added `migrationWebView` (`1x1`, `View.INVISIBLE`) to `rootContainer` during migration and called `rootContainer.removeView(migrationWebView)` before `migrationWebView.destroy()`. |
| `MainActivity.java` | `352, 360, 384, 391, 401, 656` | `Intent.getParcelableExtra(String)`, `Intent.getParcelableArrayListExtra(String)`, and `Activity.startActivityForResult(Intent, int)` are deprecated in API 33+ / `ComponentActivity` when compiling against `compileSdk 36` while supporting `minSdk 29`. | Added `@SuppressWarnings("deprecation")` to `handleIncomingIntent`, `launchOpenDocumentPicker`, `launchPickImagePicker`, `launchCreateDocumentPicker`, and `launchSpeechRecognizer`. |
| `WebBridge.java` | `55–59, 97–108` | Used 3-argument `new WebResourceResponse(mime, encoding, stream)` followed by `setResponseHeaders(headers)`, which leaves statusCode at `0` / reasonPhrase `null` unless the 6-argument constructor is used. | Replaced both with the 6-argument constructor `new WebResourceResponse(mime, encoding, 200, "OK", headers, stream)` (available since API 21). |

## 2. Verified API Signatures & Annotations Checklist (`NOT COMPILED`)

- **`WebViewClient` Overrides (`WebBridge.java`)**:
  - `public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request)` (API 21+)
  - `public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request)` (API 24+)
  - `public boolean shouldOverrideUrlLoading(WebView view, String url)` (API 1+, `@SuppressWarnings("deprecation")`)
  - `public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail)` (API 26+, returns `true`)
- **`androidx.webkit:webkit:1.12.1` (`WebBridge.java`)**:
  - `new WebViewAssetLoader.Builder().setDomain(APP_HOST).addPathHandler(String, WebViewAssetLoader.PathHandler).build()`
  - `new WebViewAssetLoader.AssetsPathHandler(Context)`
  - `assetLoader.shouldInterceptRequest(Uri)`
- **`androidx.activity:activity:1.9.3` (`MainActivity.java`)**:
  - `MainActivity extends ComponentActivity`
  - `new OnBackPressedCallback(false) { @Override public void handleOnBackPressed() { ... } }`
  - `getOnBackPressedDispatcher().addCallback(this, backCallback)`
- **`@JavascriptInterface` Methods in `ObNative.java` (All 21 Public & Annotated)**:
  1. `public void setBackIntercept(final boolean enabled)`
  2. `public String readChunk(String token, int offset, int length)`
  3. `public void releaseReadToken(String token)`
  4. `public String beginSave(String docId, String suggestedName, String mime, String mode)`
  5. `public boolean writeChunk(String saveId, String base64Chunk)`
  6. `public void endSave(final String saveId)`
  7. `public void shareFile(final String name, final String mime, final String saveId)`
  8. `public boolean clipboardSet(String text)`
  9. `public String clipboardGet()`
  10. `public void startDictation()`
  11. `public void ttsSpeak(final String text)`
  12. `public void ttsStop()`
  13. `public void showToast(final String message)`
  14. `public boolean isMigrationDone()`
  15. `public boolean beginMigrationItem(String itemKey)`
  16. `public boolean writeMigrationChunk(String itemKey, String base64Chunk)`
  17. `public boolean endMigrationItem(String itemKey)`
  18. `public boolean saveMigrationSettings(String settingsJson)`
  19. `public void completeMigrationExport(final String manifestJson)`
  20. `public void cleanupMigratedFiles()`
  21. `public void reportMigrationError(final String errorMsg)`
  22. `public String getRecentFilesJson()`
  23. `public boolean removeRecentUri(String uriString)`
  24. `public void openPersistedRecentUri(final String uriString)`
