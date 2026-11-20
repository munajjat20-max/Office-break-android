package com.storytold.officebreak;

import android.app.AlertDialog;
import android.content.Context;
import android.content.DialogInterface;
import android.content.Intent;
import android.net.Uri;
import android.print.PrintDocumentAdapter;
import android.print.PrintManager;
import android.util.Log;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import androidx.webkit.WebViewAssetLoader;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.nio.charset.StandardCharsets;
import java.util.Collections;
import java.util.HashMap;
import java.util.Map;

/**
 * O1 / N3 / N14: WebViewClient serving https://appassets.androidplatform.net/ via WebViewAssetLoader
 * with forced application/wasm & text/javascript MIME types, Cache-Control headers,
 * /__ob__/migrate/<name> handler, and 404 Not Found for any external host.
 */
public class WebBridge extends WebViewClient {
    private static final String TAG = "OfficeBreakWebBridge";
    public static final String APP_HOST = "appassets.androidplatform.net";
    public static final String APP_ORIGIN = "https://" + APP_HOST;

    public final MainActivity activity;
    private final WebViewAssetLoader assetLoader;

    public WebBridge(final MainActivity activity, final MigrationManager migrationManager) {
        super();
        this.activity = activity;

        final WebViewAssetLoader.AssetsPathHandler rawAssetsHandler =
            new WebViewAssetLoader.AssetsPathHandler(activity);

        this.assetLoader = new WebViewAssetLoader.Builder()
            .setDomain(APP_HOST)
            // O3: Serve migrated files under /__ob__/migrate/<name>
            .addPathHandler("/__ob__/migrate/", new WebViewAssetLoader.PathHandler() {
                @Override
                public WebResourceResponse handle(String path) {
                    try {
                        String clean = MigrationManager.sanitizeFileName(path);
                        File f = new File(migrationManager.getMigrationDir(), clean);
                        if (!f.exists() || !f.isFile()) {
                            return create404Response();
                        }
                        String mime = clean.endsWith(".json") ? "application/json" : "application/octet-stream";
                        Map<String, String> headers = new HashMap<String, String>();
                        headers.put("Cache-Control", "no-store");
                        headers.put("Access-Control-Allow-Origin", APP_ORIGIN);
                        return new WebResourceResponse(mime, "UTF-8", 200, "OK", headers, new FileInputStream(f));
                    } catch (Exception e) {
                        Log.w(TAG, "Migration path handler error for " + path, e);
                        return create404Response();
                    }
                }
            })
            // O1: Wrapping handler forcing application/wasm for .wasm, text/javascript for .js, and Cache-Control
            .addPathHandler("/assets/", new WebViewAssetLoader.PathHandler() {
                @Override
                public WebResourceResponse handle(String path) {
                    WebResourceResponse base = rawAssetsHandler.handle(path);
                    if (base == null || base.getData() == null) {
                        return create404Response();
                    }
                    String lower = path != null ? path.toLowerCase() : "";
                    String mime = base.getMimeType();
                    String encoding = base.getEncoding();
                    boolean immutable = false;

                    if (lower.endsWith(".wasm")) {
                        mime = "application/wasm";
                        encoding = null;
                        immutable = true;
                    } else if (lower.endsWith(".js") || lower.endsWith(".mjs")) {
                        mime = "text/javascript";
                        encoding = "UTF-8";
                        immutable = true;
                    } else if (lower.endsWith(".html")) {
                        mime = "text/html";
                        encoding = "UTF-8";
                    } else if (lower.endsWith(".ttf") || lower.endsWith(".ttc") || lower.endsWith(".otf")) {
                        mime = "font/ttf";
                        encoding = null;
                        immutable = true;
                    } else if (lower.endsWith(".ico")) {
                        mime = "image/x-icon";
                        immutable = true;
                    }

                    Map<String, String> headers = new HashMap<String, String>();
                    if (base.getResponseHeaders() != null) {
                        headers.putAll(base.getResponseHeaders());
                    }
                    headers.put(
                        "Cache-Control",
                        immutable ? "public, max-age=31536000, immutable" : "no-cache"
                    );
                    headers.put("Access-Control-Allow-Origin", APP_ORIGIN);
                    return new WebResourceResponse(mime, encoding, 200, "OK", headers, base.getData());
                }
            })
            .build();
    }

    static WebResourceResponse create404Response() {
        return new WebResourceResponse(
            "text/plain",
            "UTF-8",
            404,
            "Not Found",
            Collections.singletonMap("Cache-Control", "no-store"),
            new ByteArrayInputStream("Not Found".getBytes(StandardCharsets.UTF_8))
        );
    }

    @Override
    public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
        if (request == null || request.getUrl() == null) {
            return create404Response();
        }
        Uri uri = request.getUrl();
        String scheme = uri.getScheme();
        String host = uri.getHost();

        // Allow wordcraft:// bridge commands to be handled by shouldOverrideUrlLoading
        if ("wordcraft".equalsIgnoreCase(scheme)) {
            return null;
        }

        // O1: Return 404 for any host other than appassets.androidplatform.net
        if (!"https".equalsIgnoreCase(scheme) || !APP_HOST.equalsIgnoreCase(host)) {
            return create404Response();
        }

        WebResourceResponse resp = assetLoader.shouldInterceptRequest(uri);
        return resp != null ? resp : create404Response();
    }

    @Override
    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
        if (request == null || request.getUrl() == null) return false;
        return handleUrlNavigation(view, request.getUrl().toString());
    }

    @Override
    @SuppressWarnings("deprecation")
    public boolean shouldOverrideUrlLoading(WebView view, String url) {
        return handleUrlNavigation(view, url);
    }

    private boolean handleUrlNavigation(WebView view, final String url) {
        if (url == null) return false;

        // O1 / N14: Allow internal https://appassets.androidplatform.net/assets/public/ pages
        if (url.startsWith(APP_ORIGIN + "/assets/public/") || url.startsWith("file:///android_asset/public/")) {
            return false;
        }

        // Legacy wordcraft:// bridge commands
        if (url.startsWith("wordcraft://")) {
            if (url.startsWith("wordcraft://kbd-lock")) {
                activity.hideSoftKeyboardOnly();
                return true;
            }
            if (url.startsWith("wordcraft://kbd-unlock")) {
                activity.unlockSoftKeyboard();
                return true;
            }
            if (url.startsWith("wordcraft://minimize-app")) {
                activity.moveTaskToBack(true);
                return true;
            }
            if (url.startsWith("wordcraft://open-doc")) {
                activity.launchOpenDocumentPicker();
                return true;
            }
            if (url.startsWith("wordcraft://pick-image")) {
                activity.launchPickImagePicker();
                return true;
            }
            if (url.startsWith("wordcraft://save-mime?")) {
                activity.pendingSaveMime = url.substring(22);
                return true;
            }
            if (url.startsWith("wordcraft://save-data?")) {
                activity.pendingSaveB64 = url.substring(22);
                return true;
            }
            if (url.startsWith("wordcraft://save-doc?")) {
                String title = Uri.decode(url.substring(21));
                activity.launchCreateDocumentPicker(title, null);
                return true;
            }
            if (url.startsWith("wordcraft://share?")) {
                String title = Uri.decode(url.substring(18));
                activity.shareLegacyPendingBuffer(title);
                return true;
            }
            if (url.startsWith("wordcraft://print?")) {
                String jobName = Uri.decode(url.substring(18));
                PrintManager pm = (PrintManager) activity.getSystemService(Context.PRINT_SERVICE);
                if (pm != null) {
                    PrintDocumentAdapter adapter = view.createPrintDocumentAdapter(jobName);
                    pm.print(jobName, adapter, null);
                }
                return true;
            }
            if (url.startsWith("wordcraft://clipboard-set?")) {
                String text = Uri.decode(url.substring(26));
                activity.obNative.clipboardSet(text);
                return true;
            }
            if (url.startsWith("wordcraft://dictate")) {
                activity.launchSpeechRecognizer();
                return true;
            }
            if (url.startsWith("wordcraft://tts-speak?")) {
                String text = Uri.decode(url.substring(22));
                activity.speakAloud(text);
                return true;
            }
            if (url.startsWith("wordcraft://tts-stop")) {
                activity.stopSpeakingAloud();
                return true;
            }
            if (url.startsWith("wordcraft://check-intent")) {
                activity.handleIncomingIntent(activity.getIntent());
                return true;
            }
            return true;
        }

        // N14: Confirm external http(s) / mailto document links before opening in system browser
        if (url.startsWith("http://") || url.startsWith("https://") || url.startsWith("mailto:")) {
            new AlertDialog.Builder(activity)
                .setTitle("Open External Link")
                .setMessage("Open this link outside Office Break?\n\n" + url)
                .setPositiveButton("Open", new DialogInterface.OnClickListener() {
                    @Override
                    public void onClick(DialogInterface d, int w) {
                        try {
                            Intent browserIntent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                            browserIntent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                            activity.startActivity(browserIntent);
                        } catch (Exception e) {
                            activity.notifyJsError("No application can open this link: " + e.getMessage());
                        }
                    }
                })
                .setNegativeButton("Cancel", null)
                .show();
            return true;
        }

        Log.w(TAG, "Blocked navigation to disallowed URL: " + url);
        return true;
    }

    @Override
    public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
        boolean crashed = detail != null && detail.didCrash();
        Log.e(TAG, "WebView render process gone (didCrash=" + crashed + ")");
        activity.handleWebViewRendererGone(crashed);
        return true;
    }
}
