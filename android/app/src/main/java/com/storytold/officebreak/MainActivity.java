package com.storytold.officebreak;

import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ComponentCallbacks2;
import android.content.ContentResolver;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.SharedPreferences;
import android.database.Cursor;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.provider.DocumentsContract;
import android.provider.OpenableColumns;
import android.speech.RecognizerIntent;
import android.speech.tts.TextToSpeech;
import android.util.Base64;
import android.util.Log;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.inputmethod.InputMethodManager;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.FrameLayout;
import androidx.activity.ComponentActivity;
import androidx.activity.OnBackPressedCallback;
import androidx.core.content.FileProvider;
import androidx.core.graphics.Insets;
import androidx.core.view.OnApplyWindowInsetsListener;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import org.json.JSONObject;

/**
 * Office Break v2.6.6 Native Shell Activity.
 */
public class MainActivity extends ComponentActivity {
    private static final String TAG = "OfficeBreakMain";
    private static final String PREFS_DOC_URIS = "officebreak_persisted_doc_uris";
    private static final String EXTRA_OB_HANDLED = "com.storytold.officebreak.INTENT_HANDLED";

    public static final int REQ_OPEN_DOC = 1001;
    public static final int REQ_PICK_IMAGE = 1002;
    public static final int REQ_CREATE_DOC = 1003;
    public static final int REQ_SPEECH_DICTATE = 1004;

    public String pendingSaveB64;
    public String pendingSaveMime;
    public String pendingSaveSessionId;

    public FrameLayout rootContainer;
    public WebView webView;
    public ChunkSessionManager sessions;
    public MigrationManager migrationManager;
    public RecentFilesManager recentFilesManager;
    public ObNative obNative;
    private WebView migrationWebView;
    private OnBackPressedCallback backCallback;
    private final Map<String, Uri> tokenUriMap = new ConcurrentHashMap<String, Uri>();

    private long lastRendererCrashMs = 0L;
    int rapidCrashCount = 0;

    TextToSpeech ttsEngine;
    boolean ttsReady = false;
    private final List<String> pendingTtsQueue = new ArrayList<String>();

    @Override
    @SuppressWarnings("deprecation")
    protected void onCreate(Bundle savedInstanceState) {
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        super.onCreate(savedInstanceState);

        sessions = new ChunkSessionManager(new File(getCacheDir(), "sessions"));
        migrationManager = new MigrationManager(getFilesDir());
        recentFilesManager = new RecentFilesManager(getFilesDir());
        obNative = new ObNative(this, sessions, migrationManager, recentFilesManager);

        // N11: Wrap WebView in FrameLayout with systemBars() | displayCutout() insets
        rootContainer = new FrameLayout(this);
        rootContainer.setBackgroundColor(Color.BLACK);
        setContentView(rootContainer, new ViewGroup.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.MATCH_PARENT
        ));

        Window window = getWindow();
        if (window != null) {
            WindowCompat.setDecorFitsSystemWindows(window, false);
            window.setStatusBarColor(Color.BLACK);
            window.setNavigationBarColor(Color.BLACK);
            WindowInsetsControllerCompat controller = WindowCompat.getInsetsController(window, rootContainer);
            if (controller != null) {
                controller.setAppearanceLightStatusBars(false);
                controller.setAppearanceLightNavigationBars(false);
            }
        }

        ViewCompat.setOnApplyWindowInsetsListener(rootContainer, new OnApplyWindowInsetsListener() {
            @Override
            public WindowInsetsCompat onApplyWindowInsets(View v, WindowInsetsCompat windowInsets) {
                Insets insets = windowInsets.getInsets(
                    WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout()
                );
                v.setPadding(insets.left, insets.top, insets.right, insets.bottom);
                return WindowInsetsCompat.CONSUMED;
            }
        });

        // N2: Register OnBackPressedCallback controlled by JS ObNative.setBackIntercept(boolean)
        backCallback = new OnBackPressedCallback(false) {
            @Override
            public void handleOnBackPressed() {
                if (webView != null) {
                    webView.evaluateJavascript(
                        "window.wbOnAndroidBackPressed&&window.wbOnAndroidBackPressed()",
                        null
                    );
                }
            }
        };
        getOnBackPressedDispatcher().addCallback(this, backCallback);

        initAndAttachWebView();
        handleIncomingIntent(getIntent());
    }

    @SuppressWarnings("SetJavaScriptEnabled")
    void initAndAttachWebView() {
        if (BuildConfig.DEBUG) {
            WebView.setWebContentsDebuggingEnabled(true);
        }
        webView = new WebView(this);
        webView.setBackgroundColor(Color.BLACK);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setDatabaseEnabled(true);

        // O1 & O4: Main WebView runs on https://appassets.androidplatform.net with ALL file access flags set to false
        settings.setAllowFileAccess(false);
        settings.setAllowFileAccessFromFileURLs(false);
        settings.setAllowContentAccess(false);
        settings.setAllowUniversalAccessFromFileURLs(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setSupportZoom(false);
        settings.setBuiltInZoomControls(false);
        settings.setLoadWithOverviewMode(true);
        settings.setUseWideViewPort(true);
        settings.setCacheMode(WebSettings.LOAD_DEFAULT);

        webView.addJavascriptInterface(obNative, "ObNative");
        webView.setWebViewClient(new WebBridge(this, migrationManager));
        rootContainer.removeAllViews();
        rootContainer.addView(webView, new FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT,
            ViewGroup.LayoutParams.MATCH_PARENT
        ));

        if (!migrationManager.isMigrationDone()) {
            startLegacyOriginMigration();
        } else {
            webView.loadUrl("https://appassets.androidplatform.net/assets/public/index.html");
        }
    }

    // O3: Hidden legacy file:// WebView that streams IndexedDB/localStorage to filesDir/migration/
    @SuppressWarnings("SetJavaScriptEnabled")
    private void startLegacyOriginMigration() {
        if (migrationManager.isMigrationDone()) {
            if (webView != null) {
                webView.loadUrl("https://appassets.androidplatform.net/assets/public/index.html");
            }
            return;
        }
        migrationWebView = new WebView(this);
        WebSettings ms = migrationWebView.getSettings();
        ms.setJavaScriptEnabled(true);
        ms.setDomStorageEnabled(true);
        ms.setDatabaseEnabled(true);
        // File access enabled ONLY on this temporary hidden migration WebView (O3)
        ms.setAllowFileAccess(true);
        ms.setAllowFileAccessFromFileURLs(true);
        ms.setAllowContentAccess(false);
        ms.setAllowUniversalAccessFromFileURLs(false);
        migrationWebView.setVisibility(View.INVISIBLE);
        migrationWebView.addJavascriptInterface(obNative, "ObNative");
        if (rootContainer != null) {
            rootContainer.addView(migrationWebView, new FrameLayout.LayoutParams(1, 1));
        }
        migrationWebView.loadUrl("file:///android_asset/public/migrate.html");
    }

    public void onLegacyMigrationExportFinished() {
        if (migrationWebView != null) {
            try {
                if (rootContainer != null) {
                    rootContainer.removeView(migrationWebView);
                }
                migrationWebView.destroy();
            } catch (Exception e) {
                Log.w(TAG, "Error destroying migration WebView", e);
            }
            migrationWebView = null;
        }
        if (webView != null) {
            webView.loadUrl("https://appassets.androidplatform.net/assets/public/index.html");
        }
    }

    public void hideSoftKeyboardOnly() {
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

    public void setBackInterceptEnabled(boolean enabled) {
        if (backCallback != null) {
            backCallback.setEnabled(enabled);
        }
    }

    // N3: Lifecycle and renderer death handling
    @Override
    protected void onPause() {
        if (webView != null) {
            webView.onPause();
        }
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (webView != null) {
            webView.onResume();
        }
    }

    @Override
    protected void onDestroy() {
        if (ttsEngine != null) {
            try {
                ttsEngine.stop();
                ttsEngine.shutdown();
            } catch (Exception e) {
                Log.w(TAG, "TTS shutdown error", e);
            }
            ttsEngine = null;
        }
        if (webView != null) {
            if (rootContainer != null) {
                rootContainer.removeView(webView);
            }
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }

    @Override
    public void onTrimMemory(final int level) {
        super.onTrimMemory(level);
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW && webView != null) {
            runOnUiThread(new Runnable() {
                @Override
                public void run() {
                    if (webView != null) {
                        webView.evaluateJavascript(
                            "if(window.__obOnMemoryPressure)window.__obOnMemoryPressure(" + level + ");",
                            null
                        );
                    }
                }
            });
        }
    }

    public void handleWebViewRendererGone(boolean didCrash) {
        long now = System.currentTimeMillis();
        if (now - lastRendererCrashMs < 10000L) {
            rapidCrashCount++;
        } else {
            rapidCrashCount = 1;
        }
        lastRendererCrashMs = now;

        if (webView != null) {
            try {
                if (rootContainer != null) {
                    rootContainer.removeView(webView);
                }
                webView.destroy();
            } catch (Exception e) {
                Log.w(TAG, "Error destroying dead WebView", e);
            }
            webView = null;
        }

        if (rapidCrashCount >= 2) {
            new AlertDialog.Builder(this)
                .setTitle("Out of Memory")
                .setMessage("Office Break ran out of memory. Close some documents.")
                .setPositiveButton("Reload Hub", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface d, int w) {
                        rapidCrashCount = 0;
                        initAndAttachWebView();
                    }
                })
                .setCancelable(false)
                .show();
            return;
        }

        initAndAttachWebView();
    }

    // N4: Intent handling (onCreate + onNewIntent with deduplication)
    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleIncomingIntent(intent);
    }

    @SuppressWarnings("deprecation")
    public void handleIncomingIntent(Intent intent) {
        if (intent == null) return;
        if (intent.getBooleanExtra(EXTRA_OB_HANDLED, false)) {
            return;
        }
        String action = intent.getAction();
        if (action == null) return;

        // B3: Handle Android App Shortcuts (new_doc, new_sheet, new_slide, open_file)
        if ("com.storytold.officebreak.ACTION_SHORTCUT".equals(action) ||
            (intent.getData() != null && "officebreak".equalsIgnoreCase(intent.getData().getScheme()))) {
            intent.putExtra(EXTRA_OB_HANDLED, true);
            Uri dataUri = intent.getData();
            String shortcutAction = (dataUri != null && dataUri.getLastPathSegment() != null)
                ? dataUri.getLastPathSegment()
                : intent.getStringExtra("shortcut_id");
            if ("open_file".equals(shortcutAction)) {
                launchOpenDocumentPicker();
            } else if (shortcutAction != null && webView != null) {
                final String jsCall = "if(window.onAndroidAppShortcut)window.onAndroidAppShortcut("
                    + JSONObject.quote(shortcutAction) + ");";
                webView.post(new Runnable() {
                    @Override
                    public void run() {
                        if (webView != null) webView.evaluateJavascript(jsCall, null);
                    }
                });
            }
            return;
        }

        List<Uri> urisToOpen = new ArrayList<Uri>();
        if (Intent.ACTION_VIEW.equals(action) || Intent.ACTION_EDIT.equals(action)) {
            if (intent.getData() != null) {
                urisToOpen.add(intent.getData());
            }
        } else if (Intent.ACTION_SEND.equals(action)) {
            Uri streamUri = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (streamUri != null) {
                urisToOpen.add(streamUri);
            } else if (intent.getClipData() != null && intent.getClipData().getItemCount() > 0) {
                Uri clipUri = intent.getClipData().getItemAt(0).getUri();
                if (clipUri != null) urisToOpen.add(clipUri);
            }
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(action)) {
            ArrayList<Uri> list = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (list != null) {
                urisToOpen.addAll(list);
            }
        }

        if (!urisToOpen.isEmpty()) {
            intent.putExtra(EXTRA_OB_HANDLED, true);
            for (Uri u : urisToOpen) {
                registerAndOpenUri(u, intent.getFlags());
            }
        }
    }

    // N5: File open without full-file Base64 string allocation
    @SuppressWarnings("deprecation")
    public void launchOpenDocumentPicker() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.addFlags(
            Intent.FLAG_GRANT_READ_URI_PERMISSION
            | Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            | Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
        );
        startActivityForResult(intent, REQ_OPEN_DOC);
    }

    @SuppressWarnings("deprecation")
    public void launchPickImagePicker() {
        Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("image/*");
        startActivityForResult(intent, REQ_PICK_IMAGE);
    }

    @SuppressWarnings("deprecation")
    public void launchCreateDocumentPicker(String suggestedName, String saveSessionId) {
        this.pendingSaveSessionId = saveSessionId;
        Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        String mime = pendingSaveMime != null ? pendingSaveMime : "application/octet-stream";
        intent.setType(mime);
        intent.putExtra(Intent.EXTRA_TITLE, suggestedName != null ? suggestedName : "Document.docx");
        startActivityForResult(intent, REQ_CREATE_DOC);
    }

    private void registerAndOpenUri(Uri uri, int intentFlags) {
        if (uri == null) return;
        ContentResolver resolver = getContentResolver();
        String displayName = null;
        long size = -1L;
        int docFlags = 0;

        try (Cursor cursor = resolver.query(uri, null, null, null, null)) {
            if (cursor != null && cursor.moveToFirst()) {
                int nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME);
                if (nameIdx >= 0 && !cursor.isNull(nameIdx)) {
                    displayName = cursor.getString(nameIdx);
                }
                int sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE);
                if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                    size = cursor.getLong(sizeIdx);
                }
                int flagsIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_FLAGS);
                if (flagsIdx >= 0 && !cursor.isNull(flagsIdx)) {
                    docFlags = cursor.getInt(flagsIdx);
                }
            }
        } catch (Exception e) {
            Log.w(TAG, "Metadata query fallback for " + uri, e);
        }

        if (displayName == null || displayName.trim().isEmpty()) {
            String seg = uri.getLastPathSegment();
            displayName = (seg != null && !seg.startsWith("msf:")) ? seg : "Document.docx";
        }

        if (size > ChunkSessionManager.MAX_FILE_SIZE_BYTES) {
            notifyJsError("File is too large (" + (size / (1024 * 1024)) + " MB). Maximum supported size is 512 MB.");
            return;
        }

        boolean persistedWriteGranted = false;
        try {
            int takeFlags = (intentFlags & (Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION));
            if (takeFlags == 0) {
                takeFlags = Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION;
            }
            resolver.takePersistableUriPermission(uri, takeFlags);
            persistedWriteGranted = true;
        } catch (Exception e) {
            // Provider may not support persistable write permissions (e.g. MediaProvider / Downloads)
            Log.i(TAG, "Persistable URI permission not granted for " + uri + ": " + e.getMessage());
        }

        boolean supportsWrite = (docFlags & DocumentsContract.Document.FLAG_SUPPORTS_WRITE) != 0;
        boolean writable = persistedWriteGranted && supportsWrite;
        String mime = resolver.getType(uri);
        if (mime == null) mime = "application/octet-stream";

        String token = "tok_" + UUID.randomUUID().toString().replace("-", "");
        tokenUriMap.put(token, uri);
        if (recentFilesManager != null) {
            recentFilesManager.recordRecent(
                token,
                uri.toString(),
                displayName,
                mime,
                size,
                writable,
                System.currentTimeMillis()
            );
        }

        try {
            JSONObject meta = new JSONObject();
            meta.put("token", token);
            meta.put("name", displayName);
            meta.put("size", size);
            meta.put("mime", mime);
            meta.put("writable", writable);
            meta.put("uri", uri.toString());
            final String jsCall = "if(window.onAndroidFileOpenedV2){window.onAndroidFileOpenedV2(" + meta.toString() + ");}";
            if (webView != null) {
                webView.post(new Runnable() {
                    @Override
                    public void run() {
                        if (webView != null) webView.evaluateJavascript(jsCall, null);
                    }
                });
            }
        } catch (Exception e) {
            notifyJsError("Failed to dispatch file open metadata: " + e.getMessage());
        }
    }

    // B2: Reopen a persisted SAF URI from recent files list
    public void reopenPersistedUri(String uriString) {
        if (uriString == null || uriString.isEmpty()) return;
        try {
            Uri uri = Uri.parse(uriString);
            // Verify URI is still readable before dispatching
            try (InputStream testStream = getContentResolver().openInputStream(uri)) {
                if (testStream == null) {
                    throw new IOException("Null stream from provider");
                }
            }
            registerAndOpenUri(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        } catch (Exception e) {
            if (recentFilesManager != null) {
                recentFilesManager.removeByUri(uriString);
            }
            notifyJsToast("File permission expired or file was moved");
        }
    }

    public byte[] readTokenSlice(String token, int offset, int length) throws IOException {
        ChunkSessionManager.ReadTokenEntry memEntry = sessions.getReadTokenEntry(token);
        if (memEntry != null) {
            return sessions.readChunkBytes(token, offset, length);
        }
        Uri uri = token == null ? null : tokenUriMap.get(token);
        if (uri == null) {
            throw new IllegalArgumentException("Unknown or expired file token: " + token);
        }
        try (InputStream is = getContentResolver().openInputStream(uri)) {
            if (is == null) return new byte[0];
            long skipped = 0;
            while (skipped < offset) {
                long s = is.skip(offset - skipped);
                if (s <= 0) break;
                skipped += s;
            }
            byte[] buf = new byte[length];
            int total = 0;
            while (total < length) {
                int r = is.read(buf, total, length - total);
                if (r < 0) break;
                total += r;
            }
            if (total <= 0) return new byte[0];
            if (total == length) return buf;
            byte[] exact = new byte[total];
            System.arraycopy(buf, 0, exact, 0, total);
            return exact;
        }
    }

    // N6: Atomic chunked save with openOutputStream(uri, "wt") and SharedPreferences URI map
    public void completeChunkedSave(String saveId) {
        ChunkSessionManager.SaveSession s = sessions.getSaveSession(saveId);
        if (s == null) {
            sendSaveResultToJs(saveId, false, "Unknown save session", "", false);
            return;
        }
        pendingSaveMime = s.mime;
        SharedPreferences prefs = getSharedPreferences(PREFS_DOC_URIS, Context.MODE_PRIVATE);
        String savedUriStr = (s.docId != null && !s.docId.isEmpty()) ? prefs.getString(s.docId, null) : null;

        if ("inplace".equalsIgnoreCase(s.mode) && savedUriStr != null) {
            try {
                Uri targetUri = Uri.parse(savedUriStr);
                OutputStream os = getContentResolver().openOutputStream(targetUri, "wt");
                if (os != null) {
                    sessions.copyTempToStreamAndClean(saveId, os);
                    sendSaveResultToJs(saveId, true, null, s.suggestedName, true);
                    return;
                }
            } catch (Exception e) {
                Log.w(TAG, "In-place write denied, falling back to Save As: " + e.getMessage());
            }
        }

        // Fall back to ACTION_CREATE_DOCUMENT
        launchCreateDocumentPicker(s.suggestedName, saveId);
    }

    private void sendSaveResultToJs(String saveId, boolean ok, String error, String name, boolean uriKnown) {
        try {
            JSONObject obj = new JSONObject();
            obj.put("saveId", saveId != null ? saveId : "");
            obj.put("ok", ok);
            obj.put("error", error != null ? error : JSONObject.NULL);
            obj.put("name", name != null ? name : "");
            obj.put("uriKnown", uriKnown);
            final String script = "if(window.onAndroidSaveResult)window.onAndroidSaveResult(" + obj.toString() + ");"
                + (ok ? "if(window.onAndroidFileSaved)window.onAndroidFileSaved('Saved');" : "");
            if (webView != null) {
                webView.evaluateJavascript(script, null);
            }
        } catch (Exception e) {
            Log.e(TAG, "Error serializing save result", e);
        }
    }

    // N7: Share via FileProvider in cache/share/
    public void completeChunkedShare(String fileName, String mime, String saveId) {
        try {
            File tempFile = sessions.finalizeSaveToTempFile(saveId);
            File shareDir = new File(getCacheDir(), "share");
            if (!shareDir.exists()) {
                //noinspection ResultOfMethodCallIgnored
                shareDir.mkdirs();
            }
            String cleanName = (fileName != null && !fileName.isEmpty()) ? fileName.replaceAll("[\\\\/:*?\"<>|]", "_") : "Document.docx";
            File sharedFile = new File(shareDir, cleanName);
            try (OutputStream os = new FileOutputStream(sharedFile, false)) {
                sessions.copyTempToStreamAndClean(saveId, os);
            }
            launchShareSheetForFile(sharedFile, cleanName, mime);
        } catch (Exception e) {
            sessions.abortSave(saveId);
            notifyJsError("Failed to share file: " + e.getMessage());
        }
    }

    public void shareLegacyPendingBuffer(String fileName) {
        if (pendingSaveB64 == null) {
            notifyJsError("No document payload available to share");
            return;
        }
        try {
            byte[] raw = Base64.decode(pendingSaveB64, Base64.URL_SAFE);
            File shareDir = new File(getCacheDir(), "share");
            if (!shareDir.exists()) {
                //noinspection ResultOfMethodCallIgnored
                shareDir.mkdirs();
            }
            String cleanName = (fileName != null && !fileName.isEmpty()) ? fileName.replaceAll("[\\\\/:*?\"<>|]", "_") : "Document.docx";
            File sharedFile = new File(shareDir, cleanName);
            try (FileOutputStream fos = new FileOutputStream(sharedFile, false)) {
                fos.write(raw);
                fos.flush();
            }
            String mime = pendingSaveMime != null ? pendingSaveMime : "application/octet-stream";
            launchShareSheetForFile(sharedFile, cleanName, mime);
        } catch (Exception e) {
            notifyJsError("Share failed: " + e.getMessage());
        }
    }

    private void launchShareSheetForFile(File sharedFile, String title, String mime) {
        Uri contentUri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", sharedFile);
        Intent sendIntent = new Intent(Intent.ACTION_SEND);
        sendIntent.setType(mime != null ? mime : "application/octet-stream");
        sendIntent.putExtra(Intent.EXTRA_STREAM, contentUri);
        sendIntent.putExtra(Intent.EXTRA_TITLE, title);
        sendIntent.setClipData(ClipData.newRawUri(title, contentUri));
        sendIntent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
        Intent chooser = Intent.createChooser(sendIntent, "Share " + title);
        startActivity(chooser);
    }

    // N9: Dictation via RecognizerIntent.ACTION_RECOGNIZE_SPEECH
    @SuppressWarnings("deprecation")
    public void launchSpeechRecognizer() {
        try {
            Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE, Locale.getDefault());
            intent.putExtra(RecognizerIntent.EXTRA_PROMPT, "Speak to dictate into Office Break");
            startActivityForResult(intent, REQ_SPEECH_DICTATE);
        } catch (ActivityNotFoundException e) {
            notifyJsToast("No speech recognizer installed");
        } catch (Exception e) {
            notifyJsError("Voice dictation unavailable: " + e.getMessage());
        }
    }

    // N10: Read aloud via TextToSpeech with sentence splitting
    public void speakAloud(String text) {
        if (text == null || text.trim().isEmpty()) return;
        int maxLen = Math.min(3900, TextToSpeech.getMaxSpeechInputLength());
        List<String> chunks = TtsSentenceSplitter.splitText(text.trim(), maxLen);
        if (ttsEngine == null) {
            synchronized (pendingTtsQueue) {
                pendingTtsQueue.clear();
                pendingTtsQueue.addAll(chunks);
            }
            ttsEngine = new TextToSpeech(getApplicationContext(), new TextToSpeech.OnInitListener() {
                @Override
                public void onInit(int status) {
                    if (status == TextToSpeech.SUCCESS && ttsEngine != null) {
                        ttsReady = true;
                        flushPendingTtsQueue();
                    } else {
                        ttsReady = false;
                        notifyJsToast("Text-to-speech initialization failed");
                    }
                }
            });
            return;
        }
        if (!ttsReady) {
            synchronized (pendingTtsQueue) {
                pendingTtsQueue.clear();
                pendingTtsQueue.addAll(chunks);
            }
            return;
        }
        ttsEngine.stop();
        for (int i = 0; i < chunks.size(); i++) {
            int queueMode = (i == 0) ? TextToSpeech.QUEUE_FLUSH : TextToSpeech.QUEUE_ADD;
            ttsEngine.speak(chunks.get(i), queueMode, null, "ob_tts_" + i);
        }
    }

    void flushPendingTtsQueue() {
        List<String> copy;
        synchronized (pendingTtsQueue) {
            copy = new ArrayList<String>(pendingTtsQueue);
            pendingTtsQueue.clear();
        }
        if (ttsEngine != null && ttsReady && !copy.isEmpty()) {
            ttsEngine.stop();
            for (int i = 0; i < copy.size(); i++) {
                int queueMode = (i == 0) ? TextToSpeech.QUEUE_FLUSH : TextToSpeech.QUEUE_ADD;
                ttsEngine.speak(copy.get(i), queueMode, null, "ob_tts_" + i);
            }
        }
    }

    public void stopSpeakingAloud() {
        synchronized (pendingTtsQueue) {
            pendingTtsQueue.clear();
        }
        if (ttsEngine != null && ttsReady) {
            ttsEngine.stop();
        }
    }

    public void notifyJsToast(String msg) {
        if (webView == null || msg == null) return;
        final String escaped = JSONObject.quote(msg);
        webView.post(new Runnable() {
            @Override
            public void run() {
                if (webView != null) {
                    webView.evaluateJavascript("if(window.__obToast)window.__obToast(" + escaped + ");", null);
                }
            }
        });
    }

    public void notifyJsError(String msg) {
        Log.e(TAG, msg != null ? msg : "Unknown error");
        notifyJsToast(msg);
    }

    @Override
    @SuppressWarnings("deprecation")
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null) {
            if (requestCode == REQ_CREATE_DOC && pendingSaveSessionId != null) {
                String sid = pendingSaveSessionId;
                pendingSaveSessionId = null;
                sessions.abortSave(sid);
                sendSaveResultToJs(sid, false, "Save cancelled", "", false);
            }
            return;
        }

        if (requestCode == REQ_SPEECH_DICTATE) {
            ArrayList<String> matches = data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS);
            if (matches != null && !matches.isEmpty() && webView != null) {
                String spoken = JSONObject.quote(matches.get(0));
                webView.evaluateJavascript(
                    "if(window.onAndroidSpeechResult)window.onAndroidSpeechResult(" + spoken + ");",
                    null
                );
            }
            return;
        }

        Uri uri = data.getData();
        if (uri == null) return;
        ContentResolver resolver = getContentResolver();

        if (requestCode == REQ_CREATE_DOC) {
            if (pendingSaveSessionId != null) {
                String sid = pendingSaveSessionId;
                pendingSaveSessionId = null;
                ChunkSessionManager.SaveSession s = sessions.getSaveSession(sid);
                String docId = s != null ? s.docId : null;
                String name = s != null ? s.suggestedName : "Document";
                try {
                    OutputStream os = resolver.openOutputStream(uri, "wt");
                    if (os == null) throw new IOException("Resolver returned null OutputStream");
                    sessions.copyTempToStreamAndClean(sid, os);
                    if (docId != null && !docId.isEmpty()) {
                        getSharedPreferences(PREFS_DOC_URIS, Context.MODE_PRIVATE)
                            .edit()
                            .putString(docId, uri.toString())
                            .apply();
                    }
                    sendSaveResultToJs(sid, true, null, name, true);
                } catch (Exception e) {
                    sessions.abortSave(sid);
                    sendSaveResultToJs(sid, false, e.getMessage(), name, false);
                    notifyJsError("Failed to save file: " + e.getMessage());
                }
                return;
            }
            // Legacy fallback path (< 512 KB)
            if (pendingSaveB64 != null) {
                try (OutputStream os = resolver.openOutputStream(uri, "wt")) {
                    byte[] raw = Base64.decode(pendingSaveB64, Base64.URL_SAFE);
                    if (os != null) {
                        os.write(raw);
                        os.flush();
                    }
                    sendSaveResultToJs("legacy", true, null, "Saved", true);
                } catch (Exception e) {
                    notifyJsError("Save failed: " + e.getMessage());
                }
            }
            return;
        }

        if (requestCode == REQ_PICK_IMAGE) {
            try (InputStream is = resolver.openInputStream(uri)) {
                if (is == null) return;
                ByteArrayOutputStream baos = new ByteArrayOutputStream();
                byte[] buf = new byte[8192];
                int n;
                while ((n = is.read(buf)) >= 0) {
                    baos.write(buf, 0, n);
                    if (baos.size() > 32 * 1024 * 1024) break;
                }
                String b64 = Base64.encodeToString(baos.toByteArray(), Base64.NO_WRAP);
                String mime = resolver.getType(uri);
                if (mime == null) mime = "image/png";
                if (webView != null) {
                    webView.evaluateJavascript(
                        "window.onAndroidImagePicked(" + JSONObject.quote(mime) + "," + JSONObject.quote(b64) + ")",
                        null
                    );
                }
            } catch (Exception e) {
                notifyJsError("Image import failed: " + e.getMessage());
            }
            return;
        }

        if (requestCode == REQ_OPEN_DOC) {
            registerAndOpenUri(uri, data.getFlags());
        }
    }
}
