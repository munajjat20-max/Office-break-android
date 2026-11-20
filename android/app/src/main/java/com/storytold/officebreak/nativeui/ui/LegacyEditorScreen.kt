package com.storytold.officebreak.nativeui.ui

import android.annotation.SuppressLint
import android.graphics.Color
import android.webkit.WebSettings
import android.webkit.WebView
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import com.storytold.officebreak.nativeui.model.AppModule

/**
 * Phase 1 Temporary Compatibility Layer: hosts the existing WebView WASM editor
 * inside a native Jetpack Compose screen while editors are migrated in Phases 3–4.
 */
@SuppressLint("SetJavaScriptEnabled")
@Composable
fun LegacyEditorScreen(
    module: AppModule,
    onExitEditor: () -> Unit
) {
    val webViewRef = remember { mutableStateOf<WebView?>(null) }

    BackHandler {
        val wv = webViewRef.value
        if (wv != null) {
            wv.evaluateJavascript("window.wbOnAndroidBackPressed && window.wbOnAndroidBackPressed()") { res ->
                if (res != "true") onExitEditor()
            }
        } else {
            onExitEditor()
        }
    }

    AndroidView(
        modifier = Modifier.fillMaxSize(),
        factory = { ctx ->
            WebView(ctx).apply {
                setBackgroundColor(Color.BLACK)
                settings.javaScriptEnabled = true
                settings.domStorageEnabled = true
                settings.allowFileAccess = false
                settings.allowContentAccess = false
                settings.mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                webViewRef.value = this
                loadUrl("https://appassets.androidplatform.net/assets/public/${module.engineAsset}")
            }
        },
        onRelease = { wv ->
            webViewRef.value = null
            wv.destroy()
        }
    )
}
