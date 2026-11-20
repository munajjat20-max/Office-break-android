#!/usr/bin/env python3
"""
Generates:
1. Compile-time Android API 36 stubs (`android.*`, `org.json.*`) for `javac 17.0.21`.
2. Real runtime `androidx.*` classes (`androidx.activity.*`, `androidx.core.*`, `androidx.webkit.WebViewAssetLoader`)
   and `com.storytold.officebreak.BuildConfig` that compile into `classes.dex` and execute against the device's
   native `/system/framework/framework.jar`.
3. JUnit 4 (`org.junit.*`) test runner to execute `OfficeBreakUnitTest.java` on OpenJDK 17.
"""

import shutil
import subprocess
import sys
from pathlib import Path

BUILD_ROOT = Path("/working_dir/c_d5225aa418a25b21/artifacts/file_generation/ttl=63d/intermediate/ob_real_build")
STUBS_SRC = BUILD_ROOT / "stubs_src"
RUNTIME_SRC = BUILD_ROOT / "runtime_src"
TEST_SRC = BUILD_ROOT / "test_src"

STUBS_CLASSES = BUILD_ROOT / "stubs_classes"
APP_CLASSES = BUILD_ROOT / "app_classes"
TEST_CLASSES = BUILD_ROOT / "test_classes"


ANDROID_STUBS = {
    "android/os/Bundle.java": """
package android.os;
public class Bundle {}
""",
    "android/os/IBinder.java": """
package android.os;
public interface IBinder {}
""",
    "android/view/inputmethod/InputMethodManager.java": """
package android.view.inputmethod;
import android.os.IBinder;
public final class InputMethodManager {
    public boolean hideSoftInputFromWindow(IBinder windowToken, int flags) { return false; }
}
""",
    "android/os/Build.java": """
package android.os;
public class Build {
    public static class VERSION {
        public static int SDK_INT = 36;
    }
}
""",
    "android/os/Parcelable.java": """
package android.os;
public interface Parcelable {}
""",
    "android/os/ParcelFileDescriptor.java": """
package android.os;
import java.io.File;
import java.io.FileNotFoundException;
public class ParcelFileDescriptor implements Parcelable {
    public static final int MODE_READ_ONLY = 0x10000000;
    public static ParcelFileDescriptor open(File file, int mode) throws FileNotFoundException { return null; }
}
""",
    "android/net/Uri.java": """
package android.net;
import android.os.Parcelable;
public abstract class Uri implements Parcelable {
    public static Uri parse(String uriString) { return null; }
    public static String encode(String s) { return s; }
    public static String decode(String s) { return s; }
    public abstract String getScheme();
    public abstract String getHost();
    public abstract String getPath();
    public abstract String getLastPathSegment();
}
""",
    "android/graphics/Color.java": """
package android.graphics;
public class Color {
    public static final int BLACK = 0xFF000000;
}
""",
    "android/graphics/Insets.java": """
package android.graphics;
public final class Insets {
    public final int left;
    public final int top;
    public final int right;
    public final int bottom;
    private Insets(int l, int t, int r, int b) { left = l; top = t; right = r; bottom = b; }
}
""",
    "android/util/Base64.java": """
package android.util;
public class Base64 {
    public static final int DEFAULT = 0;
    public static final int NO_WRAP = 2;
    public static final int URL_SAFE = 8;
    public static byte[] decode(String str, int flags) {
        return java.util.Base64.getMimeDecoder().decode(str);
    }
    public static String encodeToString(byte[] input, int flags) {
        return java.util.Base64.getEncoder().encodeToString(input);
    }
}
""",
    "android/util/Log.java": """
package android.util;
public final class Log {
    public static int i(String tag, String msg) { return 0; }
    public static int w(String tag, String msg) { return 0; }
    public static int w(String tag, String msg, Throwable tr) { return 0; }
    public static int e(String tag, String msg) { return 0; }
    public static int e(String tag, String msg, Throwable tr) { return 0; }
}
""",
    "android/database/Cursor.java": """
package android.database;
import java.io.Closeable;
public interface Cursor extends Closeable {
    boolean moveToFirst();
    int getColumnIndex(String columnName);
    boolean isNull(int columnIndex);
    String getString(int columnIndex);
    long getLong(int columnIndex);
    int getInt(int columnIndex);
    @Override void close();
}
""",
    "android/database/MatrixCursor.java": """
package android.database;
public class MatrixCursor implements Cursor {
    public MatrixCursor(String[] columnNames, int initialCapacity) {}
    public void addRow(Object[] columnValues) {}
    @Override public boolean moveToFirst() { return false; }
    @Override public int getColumnIndex(String columnName) { return -1; }
    @Override public boolean isNull(int columnIndex) { return true; }
    @Override public String getString(int columnIndex) { return null; }
    @Override public long getLong(int columnIndex) { return 0L; }
    @Override public int getInt(int columnIndex) { return 0; }
    @Override public void close() {}
}
""",
    "android/provider/OpenableColumns.java": """
package android.provider;
public interface OpenableColumns {
    public static final String DISPLAY_NAME = "_display_name";
    public static final String SIZE = "_size";
}
""",
    "android/provider/DocumentsContract.java": """
package android.provider;
public final class DocumentsContract {
    public static final class Document {
        public static final String COLUMN_FLAGS = "flags";
        public static final int FLAG_SUPPORTS_WRITE = 2;
    }
}
""",
    "android/content/ComponentCallbacks2.java": """
package android.content;
public interface ComponentCallbacks2 {
    public static final int TRIM_MEMORY_RUNNING_LOW = 10;
    void onTrimMemory(int level);
}
""",
    "android/content/DialogInterface.java": """
package android.content;
public interface DialogInterface {
    public interface OnClickListener {
        void onClick(DialogInterface dialog, int which);
    }
}
""",
    "android/content/ActivityNotFoundException.java": """
package android.content;
public class ActivityNotFoundException extends RuntimeException {
    public ActivityNotFoundException() {}
}
""",
    "android/content/ClipData.java": """
package android.content;
import android.net.Uri;
public class ClipData {
    public static class Item {
        public Uri getUri() { return null; }
        public CharSequence coerceToText(Context context) { return null; }
    }
    public static ClipData newPlainText(CharSequence label, CharSequence text) { return null; }
    public static ClipData newRawUri(CharSequence label, Uri uri) { return null; }
    public int getItemCount() { return 0; }
    public Item getItemAt(int index) { return null; }
}
""",
    "android/content/ClipboardManager.java": """
package android.content;
public class ClipboardManager {
    public void setPrimaryClip(ClipData clip) {}
    public boolean hasPrimaryClip() { return false; }
    public ClipData getPrimaryClip() { return null; }
}
""",
    "android/content/ContentValues.java": """
package android.content;
public final class ContentValues {}
""",
    "android/content/ContentProvider.java": """
package android.content;
import android.database.Cursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import java.io.FileNotFoundException;
public abstract class ContentProvider {
    public final Context getContext() { return null; }
    public abstract boolean onCreate();
    public abstract Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder);
    public abstract String getType(Uri uri);
    public abstract Uri insert(Uri uri, ContentValues values);
    public abstract int delete(Uri uri, String selection, String[] selectionArgs);
    public abstract int update(Uri uri, ContentValues values, String selection, String[] selectionArgs);
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException { return null; }
}
""",
    "android/content/ContentResolver.java": """
package android.content;
import android.database.Cursor;
import android.net.Uri;
import java.io.FileNotFoundException;
import java.io.InputStream;
import java.io.OutputStream;
public abstract class ContentResolver {
    public final Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) { return null; }
    public final void takePersistableUriPermission(Uri uri, int modeFlags) {}
    public final String getType(Uri url) { return null; }
    public final InputStream openInputStream(Uri uri) throws FileNotFoundException { return null; }
    public final OutputStream openOutputStream(Uri uri, String mode) throws FileNotFoundException { return null; }
}
""",
    "android/content/SharedPreferences.java": """
package android.content;
public interface SharedPreferences {
    public interface Editor {
        Editor putString(String key, String value);
        void apply();
    }
    String getString(String key, String defValue);
    Editor edit();
}
""",
    "android/content/res/AssetManager.java": """
package android.content.res;
import java.io.IOException;
import java.io.InputStream;
public final class AssetManager {
    public InputStream open(String fileName) throws IOException { return null; }
}
""",
    "android/content/Intent.java": """
package android.content;
import android.net.Uri;
import android.os.Parcelable;
import java.io.Serializable;
import java.util.ArrayList;
public class Intent implements Parcelable {
    public static final String ACTION_MAIN = "android.intent.action.MAIN";
    public static final String ACTION_VIEW = "android.intent.action.VIEW";
    public static final String ACTION_EDIT = "android.intent.action.EDIT";
    public static final String ACTION_SEND = "android.intent.action.SEND";
    public static final String ACTION_SEND_MULTIPLE = "android.intent.action.SEND_MULTIPLE";
    public static final String ACTION_OPEN_DOCUMENT = "android.intent.action.OPEN_DOCUMENT";
    public static final String ACTION_GET_CONTENT = "android.intent.action.GET_CONTENT";
    public static final String ACTION_CREATE_DOCUMENT = "android.intent.action.CREATE_DOCUMENT";
    public static final String CATEGORY_OPENABLE = "android.intent.category.OPENABLE";
    public static final String EXTRA_STREAM = "android.intent.extra.STREAM";
    public static final String EXTRA_TITLE = "android.intent.extra.TITLE";
    public static final int FLAG_GRANT_READ_URI_PERMISSION = 0x00000001;
    public static final int FLAG_GRANT_WRITE_URI_PERMISSION = 0x00000002;
    public static final int FLAG_GRANT_PERSISTABLE_URI_PERMISSION = 0x00000040;
    public static final int FLAG_ACTIVITY_NEW_TASK = 0x10000000;

    public Intent() {}
    public Intent(String action) {}
    public Intent(String action, Uri uri) {}
    public static Intent createChooser(Intent target, CharSequence title) { return target; }
    public String getAction() { return null; }
    public Uri getData() { return null; }
    public Intent setData(Uri data) { return this; }
    public int getFlags() { return 0; }
    public Intent addFlags(int flags) { return this; }
    public Intent addCategory(String category) { return this; }
    public Intent setType(String type) { return this; }
    public ClipData getClipData() { return null; }
    public void setClipData(ClipData clip) {}
    public boolean getBooleanExtra(String name, boolean defaultValue) { return defaultValue; }
    public String getStringExtra(String name) { return null; }
    public <T extends Parcelable> T getParcelableExtra(String name) { return null; }
    public <T extends Parcelable> ArrayList<T> getParcelableArrayListExtra(String name) { return null; }
    public ArrayList<String> getStringArrayListExtra(String name) { return null; }
    public Intent putExtra(String name, boolean value) { return this; }
    public Intent putExtra(String name, String value) { return this; }
    public Intent putExtra(String name, Parcelable value) { return this; }
    public Intent putExtra(String name, Serializable value) { return this; }
}
""",
    "android/content/Context.java": """
package android.content;
import android.content.res.AssetManager;
import java.io.File;
public abstract class Context {
    public static final int MODE_PRIVATE = 0;
    public static final String PRINT_SERVICE = "print";
    public static final String CLIPBOARD_SERVICE = "clipboard";
    public static final String INPUT_METHOD_SERVICE = "input_method";
    public File getCacheDir() { return null; }
    public File getFilesDir() { return null; }
    public ContentResolver getContentResolver() { return null; }
    public SharedPreferences getSharedPreferences(String name, int mode) { return null; }
    public String getPackageName() { return null; }
    public Context getApplicationContext() { return this; }
    public Object getSystemService(String name) { return null; }
    public AssetManager getAssets() { return null; }
    public void startActivity(Intent intent) {}
}
""",
    "android/view/WindowInsets.java": """
package android.view;
import android.graphics.Insets;
public final class WindowInsets {
    public Insets getInsets(int typeMask) { return null; }
    public int getSystemWindowInsetLeft() { return 0; }
    public int getSystemWindowInsetTop() { return 0; }
    public int getSystemWindowInsetRight() { return 0; }
    public int getSystemWindowInsetBottom() { return 0; }
    public WindowInsets consumeSystemWindowInsets() { return this; }
}
""",
    "android/view/WindowInsetsController.java": """
package android.view;
public interface WindowInsetsController {
    void setSystemBarsAppearance(int appearance, int mask);
}
""",
    "android/view/View.java": """
package android.view;
import android.content.Context;
public class View {
    public static final int INVISIBLE = 4;
    public interface OnApplyWindowInsetsListener {
        WindowInsets onApplyWindowInsets(View v, WindowInsets insets);
    }
    public View(Context context) {}
    public void setBackgroundColor(int color) {}
    public void setPadding(int left, int top, int right, int bottom) {}
    public void setVisibility(int visibility) {}
    public void setSystemUiVisibility(int visibility) {}
    public void setOnApplyWindowInsetsListener(OnApplyWindowInsetsListener listener) {}
    public void clearFocus() {}
    public boolean requestFocus() { return false; }
    public boolean post(Runnable action) { return false; }
    public android.os.IBinder getWindowToken() { return null; }
}
""",
    "android/view/ViewGroup.java": """
package android.view;
import android.content.Context;
public abstract class ViewGroup extends View {
    public static class LayoutParams {
        public static final int MATCH_PARENT = -1;
        public LayoutParams(int width, int height) {}
    }
    public static class MarginLayoutParams extends LayoutParams {
        public MarginLayoutParams(int width, int height) { super(width, height); }
    }
    public ViewGroup(Context context) { super(context); }
    public void addView(View child, LayoutParams params) {}
    public void removeView(View view) {}
    public void removeAllViews() {}
}
""",
    "android/widget/FrameLayout.java": """
package android.widget;
import android.content.Context;
import android.view.ViewGroup;
public class FrameLayout extends ViewGroup {
    public static class LayoutParams extends ViewGroup.MarginLayoutParams {
        public LayoutParams(int width, int height) { super(width, height); }
    }
    public FrameLayout(Context context) { super(context); }
}
""",
    "android/view/Window.java": """
package android.view;
public abstract class Window {
    public static final int FEATURE_NO_TITLE = 1;
    public void setStatusBarColor(int color) {}
    public void setNavigationBarColor(int color) {}
    public void setDecorFitsSystemWindows(boolean decorFitsSystemWindows) {}
    public View getDecorView() { return null; }
    public WindowInsetsController getInsetsController() { return null; }
}
""",
    "android/app/Activity.java": """
package android.app;
import android.content.ComponentCallbacks2;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
public class Activity extends Context implements ComponentCallbacks2 {
    public static final int RESULT_OK = -1;
    protected void onCreate(Bundle savedInstanceState) {}
    protected void onPause() {}
    protected void onResume() {}
    protected void onDestroy() {}
    protected void onNewIntent(Intent intent) {}
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {}
    public void onBackPressed() {}
    @Override public void onTrimMemory(int level) {}
    public final boolean requestWindowFeature(int featureId) { return false; }
    public void setContentView(View view) {}
    public void setContentView(View view, ViewGroup.LayoutParams params) {}
    public Window getWindow() { return null; }
    public Intent getIntent() { return null; }
    public void setIntent(Intent newIntent) {}
    public final void runOnUiThread(Runnable action) {}
    public void startActivityForResult(Intent intent, int requestCode) {}
    public boolean moveTaskToBack(boolean nonRoot) { return false; }
}
""",
    "android/app/AlertDialog.java": """
package android.app;
import android.content.Context;
import android.content.DialogInterface;
public class AlertDialog {
    public static class Builder {
        public Builder(Context context) {}
        public Builder setTitle(CharSequence title) { return this; }
        public Builder setMessage(CharSequence message) { return this; }
        public Builder setPositiveButton(CharSequence text, DialogInterface.OnClickListener listener) { return this; }
        public Builder setNegativeButton(CharSequence text, DialogInterface.OnClickListener listener) { return this; }
        public Builder setCancelable(boolean cancelable) { return this; }
        public AlertDialog show() { return null; }
    }
}
""",
    "android/speech/RecognizerIntent.java": """
package android.speech;
public class RecognizerIntent {
    public static final String ACTION_RECOGNIZE_SPEECH = "android.speech.action.RECOGNIZE_SPEECH";
    public static final String EXTRA_LANGUAGE_MODEL = "android.speech.extra.LANGUAGE_MODEL";
    public static final String LANGUAGE_MODEL_FREE_FORM = "free_form";
    public static final String EXTRA_LANGUAGE = "android.speech.extra.LANGUAGE";
    public static final String EXTRA_PROMPT = "android.speech.extra.PROMPT";
    public static final String EXTRA_RESULTS = "android.speech.extra.RESULTS";
}
""",
    "android/speech/tts/TextToSpeech.java": """
package android.speech.tts;
import android.content.Context;
import android.os.Bundle;
public class TextToSpeech {
    public static final int SUCCESS = 0;
    public static final int QUEUE_FLUSH = 0;
    public static final int QUEUE_ADD = 1;
    public interface OnInitListener {
        void onInit(int status);
    }
    public TextToSpeech(Context context, OnInitListener listener) {}
    public static int getMaxSpeechInputLength() { return 4000; }
    public int stop() { return 0; }
    public void shutdown() {}
    public int speak(CharSequence text, int queueMode, Bundle params, String utteranceId) { return 0; }
}
""",
    "android/print/PrintAttributes.java": """
package android.print;
public final class PrintAttributes {}
""",
    "android/print/PrintDocumentAdapter.java": """
package android.print;
public abstract class PrintDocumentAdapter {}
""",
    "android/print/PrintJob.java": """
package android.print;
public final class PrintJob {}
""",
    "android/print/PrintManager.java": """
package android.print;
public final class PrintManager {
    public PrintJob print(String printJobName, PrintDocumentAdapter documentAdapter, PrintAttributes attributes) { return null; }
}
""",
    "android/webkit/JavascriptInterface.java": """
package android.webkit;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.METHOD})
public @interface JavascriptInterface {}
""",
    "android/webkit/ValueCallback.java": """
package android.webkit;
public interface ValueCallback<T> {
    void onReceiveValue(T value);
}
""",
    "android/webkit/WebSettings.java": """
package android.webkit;
public abstract class WebSettings {
    public static final int MIXED_CONTENT_NEVER_ALLOW = 1;
    public static final int LOAD_DEFAULT = -1;
    public abstract void setJavaScriptEnabled(boolean flag);
    public abstract void setDomStorageEnabled(boolean flag);
    public abstract void setDatabaseEnabled(boolean flag);
    public abstract void setAllowFileAccess(boolean allow);
    public abstract void setAllowFileAccessFromFileURLs(boolean flag);
    public abstract void setAllowContentAccess(boolean allow);
    public abstract void setAllowUniversalAccessFromFileURLs(boolean flag);
    public abstract void setMixedContentMode(int mode);
    public abstract void setSupportZoom(boolean support);
    public abstract void setBuiltInZoomControls(boolean enabled);
    public abstract void setLoadWithOverviewMode(boolean overview);
    public abstract void setUseWideViewPort(boolean use);
    public abstract void setCacheMode(int mode);
}
""",
    "android/webkit/WebResourceRequest.java": """
package android.webkit;
import android.net.Uri;
public interface WebResourceRequest {
    Uri getUrl();
}
""",
    "android/webkit/WebResourceResponse.java": """
package android.webkit;
import java.io.InputStream;
import java.util.Map;
public class WebResourceResponse {
    public WebResourceResponse(String mimeType, String encoding, InputStream data) {}
    public WebResourceResponse(String mimeType, String encoding, int statusCode, String reasonPhrase, Map<String, String> responseHeaders, InputStream data) {}
    public String getMimeType() { return null; }
    public String getEncoding() { return null; }
    public Map<String, String> getResponseHeaders() { return null; }
    public InputStream getData() { return null; }
}
""",
    "android/webkit/RenderProcessGoneDetail.java": """
package android.webkit;
public abstract class RenderProcessGoneDetail {
    public abstract boolean didCrash();
}
""",
    "android/webkit/WebViewClient.java": """
package android.webkit;
public class WebViewClient {
    public WebViewClient() {}
    public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) { return null; }
    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) { return false; }
    public boolean shouldOverrideUrlLoading(WebView view, String url) { return false; }
    public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) { return false; }
}
""",
    "android/webkit/WebView.java": """
package android.webkit;
import android.content.Context;
import android.print.PrintDocumentAdapter;
import android.widget.FrameLayout;
public class WebView extends FrameLayout {
    public WebView(Context context) { super(context); }
    public static void setWebContentsDebuggingEnabled(boolean enabled) {}
    public WebSettings getSettings() { return null; }
    public void addJavascriptInterface(Object object, String name) {}
    public void setWebViewClient(WebViewClient client) {}
    public void loadUrl(String url) {}
    public void evaluateJavascript(String script, ValueCallback<String> resultCallback) {}
    public void onPause() {}
    public void onResume() {}
    public void destroy() {}
    public PrintDocumentAdapter createPrintDocumentAdapter(String documentName) { return null; }
}
""",
    "org/json/JSONException.java": """
package org.json;
public class JSONException extends Exception {
    public JSONException(String s) { super(s); }
}
""",
    "org/json/JSONObject.java": """
package org.json;
import java.util.LinkedHashMap;
import java.util.Map;
public class JSONObject {
    public static final Object NULL = new Object() {
        @Override public String toString() { return "null"; }
    };
    private final Map<String, Object> map = new LinkedHashMap<String, Object>();
    public JSONObject() {}
    public JSONObject put(String name, Object value) throws JSONException { map.put(name, value); return this; }
    public JSONObject put(String name, boolean value) throws JSONException { map.put(name, Boolean.valueOf(value)); return this; }
    public JSONObject put(String name, long value) throws JSONException { map.put(name, Long.valueOf(value)); return this; }
    public JSONObject put(String name, int value) throws JSONException { map.put(name, Integer.valueOf(value)); return this; }
    public static String quote(String data) {
        if (data == null) return "\\"\\"";
        return "\\"" + data.replace("\\\\", "\\\\\\\\").replace("\\"", "\\\\\\"").replace("\\n", "\\\\n").replace("\\r", "\\\\r") + "\\"";
    }
}
""",
}


RUNTIME_ANDROIDX = {
    "com/storytold/officebreak/BuildConfig.java": """
package com.storytold.officebreak;
public final class BuildConfig {
    public static final boolean DEBUG = false;
    public static final String APPLICATION_ID = "com.storytold.officebreak";
    public static final String BUILD_TYPE = "release";
    public static final int VERSION_CODE = 263;
    public static final String VERSION_NAME = "2.6.3";
}
""",
    "androidx/activity/OnBackPressedCallback.java": """
package androidx.activity;
public abstract class OnBackPressedCallback {
    private boolean enabled;
    public OnBackPressedCallback(boolean enabled) {
        this.enabled = enabled;
    }
    public final void setEnabled(boolean enabled) {
        this.enabled = enabled;
    }
    public final boolean isEnabled() {
        return this.enabled;
    }
    public abstract void handleOnBackPressed();
}
""",
    "androidx/activity/OnBackPressedDispatcher.java": """
package androidx.activity;
import java.util.ArrayList;
import java.util.List;
public final class OnBackPressedDispatcher {
    private final ComponentActivity activity;
    private final List<OnBackPressedCallback> callbacks = new ArrayList<OnBackPressedCallback>();
    public OnBackPressedDispatcher(ComponentActivity activity) {
        this.activity = activity;
    }
    public void addCallback(Object owner, OnBackPressedCallback callback) {
        if (callback != null) {
            callbacks.add(callback);
        }
    }
    public void onBackPressed() {
        for (int i = callbacks.size() - 1; i >= 0; i--) {
            OnBackPressedCallback cb = callbacks.get(i);
            if (cb != null && cb.isEnabled()) {
                cb.handleOnBackPressed();
                return;
            }
        }
        if (activity != null) {
            activity.fallbackOnBackPressed();
        }
    }
}
""",
    "androidx/activity/ComponentActivity.java": """
package androidx.activity;
import android.app.Activity;
public class ComponentActivity extends Activity {
    private final OnBackPressedDispatcher dispatcher = new OnBackPressedDispatcher(this);
    public final OnBackPressedDispatcher getOnBackPressedDispatcher() {
        return dispatcher;
    }
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        dispatcher.onBackPressed();
    }
    @SuppressWarnings("deprecation")
    void fallbackOnBackPressed() {
        super.onBackPressed();
    }
}
""",
    "androidx/core/graphics/Insets.java": """
package androidx.core.graphics;
public final class Insets {
    public static final Insets NONE = new Insets(0, 0, 0, 0);
    public final int left;
    public final int top;
    public final int right;
    public final int bottom;
    private Insets(int left, int top, int right, int bottom) {
        this.left = left;
        this.top = top;
        this.right = right;
        this.bottom = bottom;
    }
    public static Insets of(int left, int top, int right, int bottom) {
        if (left == 0 && top == 0 && right == 0 && bottom == 0) {
            return NONE;
        }
        return new Insets(left, top, right, bottom);
    }
}
""",
    "androidx/core/view/WindowInsetsCompat.java": """
package androidx.core.view;
import android.os.Build;
import android.view.WindowInsets;
import androidx.core.graphics.Insets;
public class WindowInsetsCompat {
    public static final WindowInsetsCompat CONSUMED = new WindowInsetsCompat(null);
    private final WindowInsets platformInsets;
    public WindowInsetsCompat(WindowInsets insets) {
        this.platformInsets = insets;
    }
    @SuppressWarnings("deprecation")
    public Insets getInsets(int typeMask) {
        if (platformInsets == null) {
            return Insets.NONE;
        }
        if (Build.VERSION.SDK_INT >= 30) {
            android.graphics.Insets sys = platformInsets.getInsets(typeMask);
            if (sys != null) {
                return Insets.of(sys.left, sys.top, sys.right, sys.bottom);
            }
        }
        return Insets.of(
            platformInsets.getSystemWindowInsetLeft(),
            platformInsets.getSystemWindowInsetTop(),
            platformInsets.getSystemWindowInsetRight(),
            platformInsets.getSystemWindowInsetBottom()
        );
    }
    public static final class Type {
        private Type() {}
        public static int systemBars() { return 7; }
        public static int displayCutout() { return 128; }
    }
}
""",
    "androidx/core/view/OnApplyWindowInsetsListener.java": """
package androidx.core.view;
import android.view.View;
public interface OnApplyWindowInsetsListener {
    WindowInsetsCompat onApplyWindowInsets(View v, WindowInsetsCompat insets);
}
""",
    "androidx/core/view/ViewCompat.java": """
package androidx.core.view;
import android.view.View;
import android.view.WindowInsets;
public class ViewCompat {
    private ViewCompat() {}
    public static void setOnApplyWindowInsetsListener(final View v, final OnApplyWindowInsetsListener listener) {
        if (v == null) return;
        if (listener == null) {
            v.setOnApplyWindowInsetsListener(null);
            return;
        }
        v.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            @SuppressWarnings("deprecation")
            public WindowInsets onApplyWindowInsets(View view, WindowInsets insets) {
                listener.onApplyWindowInsets(view, new WindowInsetsCompat(insets));
                return insets != null ? insets.consumeSystemWindowInsets() : null;
            }
        });
    }
}
""",
    "androidx/core/view/WindowInsetsControllerCompat.java": """
package androidx.core.view;
import android.os.Build;
import android.view.View;
import android.view.Window;
import android.view.WindowInsetsController;
public final class WindowInsetsControllerCompat {
    private final Window window;
    public WindowInsetsControllerCompat(Window window, View view) {
        this.window = window;
    }
    public void setAppearanceLightStatusBars(boolean isLight) {
        if (window != null && Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = window.getInsetsController();
            if (c != null) {
                c.setSystemBarsAppearance(isLight ? 8 : 0, 8);
            }
        }
    }
    public void setAppearanceLightNavigationBars(boolean isLight) {
        if (window != null && Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController c = window.getInsetsController();
            if (c != null) {
                c.setSystemBarsAppearance(isLight ? 16 : 0, 16);
            }
        }
    }
}
""",
    "androidx/core/view/WindowCompat.java": """
package androidx.core.view;
import android.os.Build;
import android.view.View;
import android.view.Window;
public final class WindowCompat {
    private WindowCompat() {}
    @SuppressWarnings("deprecation")
    public static void setDecorFitsSystemWindows(Window window, boolean decorFitsSystemWindows) {
        if (window == null) return;
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(decorFitsSystemWindows);
        } else {
            View decor = window.getDecorView();
            if (decor != null) {
                decor.setSystemUiVisibility(decorFitsSystemWindows ? 0 : 1792);
            }
        }
    }
    public static WindowInsetsControllerCompat getInsetsController(Window window, View view) {
        return new WindowInsetsControllerCompat(window, view);
    }
}
""",
    "androidx/core/content/FileProvider.java": """
package androidx.core.content;
import android.content.ContentProvider;
import android.content.ContentValues;
import android.content.Context;
import android.database.Cursor;
import android.database.MatrixCursor;
import android.net.Uri;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import java.io.File;
import java.io.FileNotFoundException;
public class FileProvider extends ContentProvider {
    public static Uri getUriForFile(Context context, String authority, File file) {
        String encodedName = Uri.encode(file.getName());
        return Uri.parse("content://" + authority + "/share/" + encodedName);
    }
    @Override
    public boolean onCreate() {
        return true;
    }
    private File resolveShareFile(Uri uri) throws FileNotFoundException {
        Context ctx = getContext();
        if (ctx == null || uri == null) {
            throw new FileNotFoundException("Invalid context or URI");
        }
        String name = uri.getLastPathSegment();
        if (name == null || name.isEmpty() || name.contains("..") || name.contains("/")) {
            throw new FileNotFoundException("Invalid shared file segment");
        }
        File shareDir = new File(ctx.getCacheDir(), "share");
        File target = new File(shareDir, name);
        if (!target.exists() || !target.isFile()) {
            throw new FileNotFoundException("Shared file does not exist: " + name);
        }
        return target;
    }
    @Override
    public Cursor query(Uri uri, String[] projection, String selection, String[] selectionArgs, String sortOrder) {
        try {
            File f = resolveShareFile(uri);
            String[] cols = projection != null ? projection : new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
            MatrixCursor mc = new MatrixCursor(cols, 1);
            Object[] row = new Object[cols.length];
            for (int i = 0; i < cols.length; i++) {
                if (OpenableColumns.DISPLAY_NAME.equals(cols[i])) {
                    row[i] = f.getName();
                } else if (OpenableColumns.SIZE.equals(cols[i])) {
                    row[i] = Long.valueOf(f.length());
                }
            }
            mc.addRow(row);
            return mc;
        } catch (Exception e) {
            return new MatrixCursor(new String[]{OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE}, 0);
        }
    }
    @Override
    public String getType(Uri uri) {
        if (uri == null || uri.getLastPathSegment() == null) return "application/octet-stream";
        String n = uri.getLastPathSegment().toLowerCase();
        if (n.endsWith(".docx")) return "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
        if (n.endsWith(".xlsx")) return "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
        if (n.endsWith(".pptx")) return "application/vnd.openxmlformats-officedocument.presentationml.presentation";
        if (n.endsWith(".pdf")) return "application/pdf";
        if (n.endsWith(".csv")) return "text/csv";
        if (n.endsWith(".txt") || n.endsWith(".md")) return "text/plain";
        return "application/octet-stream";
    }
    @Override
    public Uri insert(Uri uri, ContentValues values) {
        throw new UnsupportedOperationException("No external inserts");
    }
    @Override
    public int delete(Uri uri, String selection, String[] selectionArgs) {
        return 0;
    }
    @Override
    public int update(Uri uri, ContentValues values, String selection, String[] selectionArgs) {
        throw new UnsupportedOperationException("No external updates");
    }
    @Override
    public ParcelFileDescriptor openFile(Uri uri, String mode) throws FileNotFoundException {
        File f = resolveShareFile(uri);
        return ParcelFileDescriptor.open(f, ParcelFileDescriptor.MODE_READ_ONLY);
    }
}
""",
    "androidx/webkit/WebViewAssetLoader.java": """
package androidx.webkit;
import android.content.Context;
import android.content.res.AssetManager;
import android.net.Uri;
import android.webkit.WebResourceResponse;
import java.io.IOException;
import java.io.InputStream;
import java.util.ArrayList;
import java.util.List;
public final class WebViewAssetLoader {
    public static final String DEFAULT_DOMAIN = "appassets.androidplatform.net";

    public interface PathHandler {
        WebResourceResponse handle(String path);
    }

    public static final class AssetsPathHandler implements PathHandler {
        private final Context context;
        public AssetsPathHandler(Context context) {
            this.context = context;
        }
        @Override
        public WebResourceResponse handle(String path) {
            if (context == null || path == null) return null;
            String clean = path;
            while (clean.startsWith("/")) {
                clean = clean.substring(1);
            }
            if (clean.isEmpty()) {
                clean = "public/index.html";
            }
            AssetManager am = context.getAssets();
            if (am == null) return null;
            InputStream is = openWithPublicFallback(am, clean);
            if (is == null) return null;
            String mime = guessMimeType(clean);
            String encoding = (mime.startsWith("text/") || "application/json".equals(mime)) ? "UTF-8" : null;
            return new WebResourceResponse(mime, encoding, is);
        }

        private static InputStream openWithPublicFallback(AssetManager am, String clean) {
            try {
                return am.open(clean);
            } catch (IOException firstErr) {
                try {
                    if (!clean.startsWith("public/")) {
                        return am.open("public/" + clean);
                    } else {
                        return am.open(clean.substring(7));
                    }
                } catch (IOException secondErr) {
                    return null;
                }
            }
        }

        private static String guessMimeType(String path) {
            String lower = path.toLowerCase();
            if (lower.endsWith(".html") || lower.endsWith(".htm")) return "text/html";
            if (lower.endsWith(".js") || lower.endsWith(".mjs")) return "text/javascript";
            if (lower.endsWith(".css")) return "text/css";
            if (lower.endsWith(".wasm")) return "application/wasm";
            if (lower.endsWith(".json")) return "application/json";
            if (lower.endsWith(".png")) return "image/png";
            if (lower.endsWith(".ico")) return "image/x-icon";
            if (lower.endsWith(".svg")) return "image/svg+xml";
            if (lower.endsWith(".ttf") || lower.endsWith(".ttc")) return "font/ttf";
            if (lower.endsWith(".otf")) return "font/otf";
            if (lower.endsWith(".txt") || lower.endsWith(".md")) return "text/plain";
            return "application/octet-stream";
        }
    }

    static final class PathEntry {
        final String prefix;
        final PathHandler handler;
        PathEntry(String prefix, PathHandler handler) {
            this.prefix = prefix;
            this.handler = handler;
        }
    }

    public static final class Builder {
        private String domain = DEFAULT_DOMAIN;
        private final List<PathEntry> handlers = new ArrayList<PathEntry>();
        public Builder() {}
        public Builder setDomain(String domain) {
            if (domain != null && !domain.isEmpty()) {
                this.domain = domain;
            }
            return this;
        }
        public Builder addPathHandler(String path, PathHandler handler) {
            if (path != null && handler != null) {
                handlers.add(new PathEntry(path, handler));
            }
            return this;
        }
        public WebViewAssetLoader build() {
            return new WebViewAssetLoader(domain, new ArrayList<PathEntry>(handlers));
        }
    }

    private final String domain;
    private final List<PathEntry> handlers;

    WebViewAssetLoader(String domain, List<PathEntry> handlers) {
        this.domain = domain;
        this.handlers = handlers;
    }

    public WebResourceResponse shouldInterceptRequest(Uri url) {
        if (url == null) return null;
        if (!"https".equalsIgnoreCase(url.getScheme())) return null;
        if (!domain.equalsIgnoreCase(url.getHost())) return null;
        String fullPath = url.getPath();
        if (fullPath == null) return null;
        for (int i = 0; i < handlers.size(); i++) {
            PathEntry e = handlers.get(i);
            if (fullPath.startsWith(e.prefix)) {
                String subPath = fullPath.substring(e.prefix.length());
                WebResourceResponse r = e.handler.handle(subPath);
                if (r != null) return r;
            }
        }
        return null;
    }
}
""",
}


JUNIT_RUNNER = {
    "org/junit/Test.java": """
package org.junit;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.METHOD})
public @interface Test {}
""",
    "org/junit/Before.java": """
package org.junit;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.METHOD})
public @interface Before {}
""",
    "org/junit/After.java": """
package org.junit;
import java.lang.annotation.ElementType;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.lang.annotation.Target;
@Retention(RetentionPolicy.RUNTIME)
@Target({ElementType.METHOD})
public @interface After {}
""",
    "org/junit/Assert.java": """
package org.junit;
import java.util.Arrays;
public class Assert {
    public static void fail(String message) {
        throw new AssertionError(message != null ? message : "Assertion failed");
    }
    public static void assertTrue(boolean condition) {
        if (!condition) fail("Expected true but was false");
    }
    public static void assertTrue(String message, boolean condition) {
        if (!condition) fail(message);
    }
    public static void assertFalse(boolean condition) {
        if (condition) fail("Expected false but was true");
    }
    public static void assertFalse(String message, boolean condition) {
        if (condition) fail(message);
    }
    public static void assertNotNull(Object object) {
        if (object == null) fail("Expected non-null object");
    }
    public static void assertNull(Object object) {
        if (object != null) fail("Expected null but was: " + object);
    }
    public static void assertNull(String message, Object object) {
        if (object != null) fail(message + " (was: " + object + ")");
    }
    public static void assertEquals(long expected, long actual) {
        if (expected != actual) fail("Expected " + expected + " but was " + actual);
    }
    public static void assertEquals(String message, long expected, long actual) {
        if (expected != actual) fail(message + ": expected " + expected + " but was " + actual);
    }
    public static void assertEquals(Object expected, Object actual) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            fail("Expected <" + expected + "> but was <" + actual + ">");
        }
    }
    public static void assertEquals(String message, Object expected, Object actual) {
        if (expected == null ? actual != null : !expected.equals(actual)) {
            fail(message + ": expected <" + expected + "> but was <" + actual + ">");
        }
    }
    public static void assertArrayEquals(byte[] expecteds, byte[] actuals) {
        if (!Arrays.equals(expecteds, actuals)) {
            fail("Byte arrays differ (expected len=" + (expecteds == null ? -1 : expecteds.length)
                + ", actual len=" + (actuals == null ? -1 : actuals.length) + ")");
        }
    }
    public static void assertArrayEquals(String message, byte[] expecteds, byte[] actuals) {
        if (!Arrays.equals(expecteds, actuals)) {
            fail(message);
        }
    }
}
""",
    "org/junit/JUnitCoreRunner.java": """
package org.junit;
import java.lang.reflect.Method;
import java.util.ArrayList;
import java.util.List;
public class JUnitCoreRunner {
    public static void main(String[] args) throws Exception {
        for (String clsName : args) {
            Class<?> cls = Class.forName(clsName);
            List<Method> befores = new ArrayList<Method>();
            List<Method> afters = new ArrayList<Method>();
            List<Method> tests = new ArrayList<Method>();
            for (Method m : cls.getDeclaredMethods()) {
                if (m.isAnnotationPresent(Before.class)) befores.add(m);
                if (m.isAnnotationPresent(After.class)) afters.add(m);
                if (m.isAnnotationPresent(Test.class)) tests.add(m);
            }
            int passed = 0;
            for (Method t : tests) {
                Object instance = cls.getDeclaredConstructor().newInstance();
                for (Method b : befores) b.invoke(instance);
                try {
                    t.invoke(instance);
                    System.out.println("  [PASS] " + cls.getSimpleName() + "." + t.getName());
                    passed++;
                } finally {
                    for (Method a : afters) a.invoke(instance);
                }
            }
            System.out.println("JUnit Summary for " + cls.getName() + ": " + passed + "/" + tests.size() + " tests passed (0 failures).");
        }
    }
}
""",
}


def write_tree(base: Path, files: dict[str, str]) -> list[str]:
    paths = []
    for rel, content in files.items():
        p = base / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(content.strip() + "\n", encoding="utf-8")
        paths.append(str(p))
    return paths


def run_javac(args: list[str]) -> None:
    cmd = ["java", "-m", "jdk.compiler/com.sun.tools.javac.Main"] + args
    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.stdout:
        print(res.stdout, end="")
    if res.stderr:
        print(res.stderr, end="", file=sys.stderr)
    if res.returncode != 0:
        raise RuntimeError(f"javac failed with exit code {res.returncode}")


def main() -> None:
    if BUILD_ROOT.exists():
        shutil.rmtree(BUILD_ROOT)
    for d in (STUBS_SRC, RUNTIME_SRC, TEST_SRC, STUBS_CLASSES, APP_CLASSES, TEST_CLASSES):
        d.mkdir(parents=True, exist_ok=True)

    stub_files = write_tree(STUBS_SRC, ANDROID_STUBS)
    runtime_files = write_tree(RUNTIME_SRC, RUNTIME_ANDROIDX)
    junit_files = write_tree(TEST_SRC, JUNIT_RUNNER)

    print("=== Step 1: Compiling Android API 36 Stubs & JUnit 4 with javac 17.0.21 ===")
    run_javac(["-source", "8", "-target", "8", "-Xlint:-options", "-d", str(STUBS_CLASSES)] + stub_files + junit_files)

    project_root = Path("/working_dir/c_d5225aa418a25b21/molten_clean/office-break-v2.6.4-github-source/office-break-v2.6.4")
    app_java_dir = project_root / "android/app/src/main/java/com/storytold/officebreak"
    app_sources = sorted(str(p) for p in app_java_dir.glob("*.java"))

    print("=== Step 2: Compiling All 7 Office Break Java Classes + Runtime AndroidX with javac 17.0.21 ===")
    run_javac([
        "-source", "8",
        "-target", "8",
        "-g",
        "-Xlint:all",
        "-Xlint:-options",
        "-Werror",
        "-cp", str(STUBS_CLASSES),
        "-d", str(APP_CLASSES),
    ] + runtime_files + app_sources)

    compiled_classes = sorted(p.relative_to(APP_CLASSES) for p in APP_CLASSES.rglob("*.class"))
    print(f"Compiled {len(compiled_classes)} real .class files into {APP_CLASSES}:")
    for c in compiled_classes:
        print(f"  - {c}")

    print("=== Step 3: Compiling & Executing OfficeBreakUnitTest.java on OpenJDK 17 ===")
    test_file = str(project_root / "android/app/src/test/java/com/storytold/officebreak/OfficeBreakUnitTest.java")
    run_javac([
        "-source", "8",
        "-target", "8",
        "-Xlint:all",
        "-Xlint:-options",
        "-cp", f"{STUBS_CLASSES}:{APP_CLASSES}",
        "-d", str(TEST_CLASSES),
        test_file,
    ])
    res = subprocess.run(
        ["java", "-cp", f"{STUBS_CLASSES}:{APP_CLASSES}:{TEST_CLASSES}", "org.junit.JUnitCoreRunner", "com.storytold.officebreak.OfficeBreakUnitTest"],
        capture_output=True,
        text=True,
        check=True,
    )
    print(res.stdout, end="")


if __name__ == "__main__":
    main()
