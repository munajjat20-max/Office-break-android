package com.storytold.officebreak

import android.app.Activity
import android.app.NativeActivity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintDocumentInfo
import android.print.PrintManager
import android.provider.OpenableColumns
import android.util.Log
import android.widget.Toast
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.io.ByteArrayOutputStream
import java.io.FileOutputStream
import java.util.concurrent.Executors

/**
 * Office Break v3.3.0 — Pure Native Rust Activity (Phase A: SAF, PrintManager, Back Priority, WindowInsets, Clipboard).
 */
class OfficeBreakActivity : NativeActivity() {

    companion object {
        private const val TAG = "OfficeBreakNative"
        private const val REQ_OPEN_DOCUMENT = 4101
        private const val REQ_CREATE_DOCUMENT = 4102
        const val MAX_FILE_BYTES = 512L * 1024L * 1024L

        init {
            System.loadLibrary("officebreak_native")
        }
    }

    private val ioExecutor = Executors.newSingleThreadExecutor()
    private var backCallback: OnBackInvokedCallback? = null

    @Volatile private var pendingOpenAppHint: Int = -1
    @Volatile private var pendingOpenReqId: Long = 0L
    @Volatile private var pendingSaveBytes: ByteArray? = null
    @Volatile private var pendingSaveName: String = "Document.docx"

    private external fun nativeOnFileOpened(appHint: Int, reqId: Long, name: String, bytes: ByteArray)
    private external fun nativeOnFileCancelled(appHint: Int, reqId: Long)
    private external fun nativeSwitchApp(appHint: Int)
    private external fun nativeOnBackPressed(): Boolean
    private external fun nativeOnInsetsChanged(topDp: Int, bottomDp: Int, imeDp: Int)
    private external fun nativeOnSystemThemeChanged(isDark: Boolean)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupWindowInsetsListener()
        setupBackNavigation()
        reportSystemTheme(resources.configuration)
        handleIncomingIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        reportSystemTheme(newConfig)
    }

    private fun reportSystemTheme(config: Configuration) {
        val isDark = (config.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
        nativeOnSystemThemeChanged(isDark)
    }

    override fun onDestroy() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            backCallback?.let { cb ->
                try {
                    onBackInvokedDispatcher.unregisterOnBackInvokedCallback(cb)
                } catch (_: Exception) {}
            }
        }
        ioExecutor.shutdownNow()
        super.onDestroy()
    }

    private fun setupWindowInsetsListener() {
        val decor = window?.decorView ?: return
        ViewCompat.setOnApplyWindowInsetsListener(decor) { _, insets ->
            val density = resources.displayMetrics.density.coerceAtLeast(1f)
            val sysBars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val ime = insets.getInsets(WindowInsetsCompat.Type.ime())
            val topDp = (sysBars.top / density).toInt().coerceIn(0, 96)
            val bottomDp = (sysBars.bottom / density).toInt().coerceIn(0, 96)
            val imeDp = (ime.bottom / density).toInt().coerceIn(0, 600)
            nativeOnInsetsChanged(topDp, bottomDp, imeDp)
            insets
        }
        ViewCompat.requestApplyInsets(decor)
    }

    private fun setupBackNavigation() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val cb = OnBackInvokedCallback {
                if (!nativeOnBackPressed()) {
                    moveTaskToBack(true)
                }
            }
            backCallback = cb
            onBackInvokedDispatcher.registerOnBackInvokedCallback(
                OnBackInvokedDispatcher.PRIORITY_DEFAULT,
                cb
            )
        }
    }

    @Deprecated("Fallback for Android < 13")
    override fun onBackPressed() {
        if (!nativeOnBackPressed()) {
            moveTaskToBack(true)
        }
    }

    private fun handleIncomingIntent(intent: Intent?) {
        if (intent == null) return
        val action = intent.action ?: return

        if (action == "com.storytold.officebreak.ACTION_SHORTCUT") {
            when (intent.dataString) {
                "officebreak://shortcut/new_doc" -> nativeSwitchApp(OfficeBreakFileRouter.APP_DOC_BREAK)
                "officebreak://shortcut/new_sheet" -> nativeSwitchApp(OfficeBreakFileRouter.APP_ECLIPSE_BREAK)
                "officebreak://shortcut/new_slide" -> nativeSwitchApp(OfficeBreakFileRouter.APP_SLIDE_BREAK)
                "officebreak://shortcut/open_file" -> launchOpenPicker(-1, "document", 0L)
            }
            return
        }

        if (action == Intent.ACTION_VIEW || action == Intent.ACTION_EDIT) {
            val uri = intent.data ?: return
            val mime = intent.type ?: contentResolver.getType(uri) ?: ""
            readUriAndDispatch(uri, appHint = -1, reqId = 0L, mimeFallback = mime)
        }
    }

    @Suppress("unused")
    fun launchOpenPicker(appHint: Int, purpose: String, reqId: Long) {
        pendingOpenAppHint = appHint
        pendingOpenReqId = reqId
        runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = when (purpose.lowercase()) {
                        "picture", "image" -> "image/*"
                        "audio" -> "audio/*"
                        "video" -> "video/*"
                        else -> "*/*"
                    }
                }
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_OPEN_DOCUMENT)
            } catch (e: Exception) {
                Log.e(TAG, "Failed to launch open picker", e)
                showToast("Could not open file picker: ${e.message}")
                nativeOnFileCancelled(appHint, reqId)
            }
        }
    }

    @Suppress("unused")
    fun launchSavePicker(suggestedName: String, bytes: ByteArray) {
        pendingSaveName = suggestedName.ifBlank { "Document.docx" }
        pendingSaveBytes = bytes
        val mime = OfficeBreakFileRouter.mimeForFilename(pendingSaveName)
        runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = mime
                    putExtra(Intent.EXTRA_TITLE, pendingSaveName)
                }
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_CREATE_DOCUMENT)
            } catch (e: Exception) {
                Log.e(TAG, "Failed to launch save picker", e)
                pendingSaveBytes = null
                showToast("Could not open save picker: ${e.message}")
            }
        }
    }

    @Suppress("unused")
    fun getClipboardText(): String {
        return try {
            val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return ""
            val clip = cm.primaryClip ?: return ""
            if (clip.itemCount > 0) clip.getItemAt(0).coerceToText(this)?.toString() ?: "" else ""
        } catch (_: Exception) {
            ""
        }
    }

    @Suppress("unused")
    fun setClipboardText(text: String) {
        runOnUiThread {
            try {
                val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return@runOnUiThread
                cm.setPrimaryClip(ClipData.newPlainText("Office Break", text))
            } catch (_: Exception) {}
        }
    }

    @Suppress("unused")
    fun printPdfBytes(jobName: String, pdfBytes: ByteArray) {
        val safeName = jobName.ifBlank { "Office Break Document" }
        runOnUiThread {
            try {
                val pm = getSystemService(Context.PRINT_SERVICE) as? PrintManager
                if (pm == null) {
                    showToast("Android Print service unavailable")
                    return@runOnUiThread
                }
                val adapter = object : PrintDocumentAdapter() {
                    override fun onLayout(
                        oldAttributes: PrintAttributes?,
                        newAttributes: PrintAttributes?,
                        cancellationSignal: CancellationSignal?,
                        callback: LayoutResultCallback?,
                        extras: Bundle?
                    ) {
                        if (cancellationSignal?.isCanceled == true) {
                            callback?.onLayoutCancelled()
                            return
                        }
                        val info = PrintDocumentInfo.Builder(safeName)
                            .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT)
                            .setPageCount(PrintDocumentInfo.PAGE_COUNT_UNKNOWN)
                            .build()
                        callback?.onLayoutFinished(info, true)
                    }

                    override fun onWrite(
                        pages: Array<out PageRange>?,
                        destination: ParcelFileDescriptor?,
                        cancellationSignal: CancellationSignal?,
                        callback: WriteResultCallback?
                    ) {
                        if (cancellationSignal?.isCanceled == true) {
                            callback?.onWriteCancelled()
                            return
                        }
                        try {
                            FileOutputStream(destination?.fileDescriptor).use { out ->
                                out.write(pdfBytes)
                                out.flush()
                            }
                            callback?.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
                        } catch (e: Exception) {
                            callback?.onWriteFailed(e.message)
                        }
                    }
                }
                pm.print(safeName, adapter, null)
            } catch (e: Exception) {
                Log.e(TAG, "Print failed", e)
                showToast("Print failed: ${e.message}")
            }
        }
    }

    @Suppress("unused")
    fun openExternalUrl(url: String) {
        runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_VIEW, Uri.parse(url)).apply {
                    addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                }
                startActivity(intent)
            } catch (e: Exception) {
                showToast("No app found to open link")
            }
        }
    }

    @Deprecated("NativeActivity uses classic onActivityResult")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        when (requestCode) {
            REQ_OPEN_DOCUMENT -> {
                val appHint = pendingOpenAppHint
                val reqId = pendingOpenReqId
                val uri = data?.data
                if (resultCode != Activity.RESULT_OK || uri == null) {
                    nativeOnFileCancelled(appHint, reqId)
                    return
                }
                val mime = contentResolver.getType(uri) ?: ""
                readUriAndDispatch(uri, appHint, reqId, mime)
            }

            REQ_CREATE_DOCUMENT -> {
                val uri = data?.data
                val bytes = pendingSaveBytes
                val name = pendingSaveName
                pendingSaveBytes = null
                if (resultCode != Activity.RESULT_OK || uri == null || bytes == null) {
                    return
                }
                ioExecutor.execute {
                    try {
                        contentResolver.openOutputStream(uri, "wt")?.use { out ->
                            out.write(bytes)
                            out.flush()
                        } ?: throw IllegalStateException("Output stream was null")
                        showToast("Saved $name")
                    } catch (e: Exception) {
                        Log.e(TAG, "Failed writing saved file", e)
                        showToast("Save failed: ${e.message}")
                    }
                }
            }
        }
    }

    private fun readUriAndDispatch(uri: Uri, appHint: Int, reqId: Long, mimeFallback: String) {
        ioExecutor.execute {
            try {
                val displayName = queryDisplayName(uri) ?: "Document"
                val size = queryFileSize(uri)
                if (size > MAX_FILE_BYTES) {
                    showToast("File exceeds 512 MB limit")
                    nativeOnFileCancelled(appHint, reqId)
                    return@execute
                }
                val bytes = contentResolver.openInputStream(uri)?.use { input ->
                    val baos = ByteArrayOutputStream()
                    val buf = ByteArray(64 * 1024)
                    var total = 0L
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        total += n
                        if (total > MAX_FILE_BYTES) {
                            throw IllegalStateException("File exceeds 512 MB limit")
                        }
                        baos.write(buf, 0, n)
                    }
                    baos.toByteArray()
                } ?: throw IllegalStateException("Could not open input stream")

                val resolvedApp = if (appHint >= 0) {
                    appHint
                } else {
                    OfficeBreakFileRouter.routeAppHint(displayName, mimeFallback)
                }
                nativeOnFileOpened(resolvedApp, reqId, displayName, bytes)
            } catch (e: Exception) {
                Log.e(TAG, "Error reading URI $uri", e)
                showToast("Error opening file: ${e.message}")
                nativeOnFileCancelled(appHint, reqId)
            }
        }
    }

    private fun queryDisplayName(uri: Uri): String? {
        return try {
            contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            }
        } catch (_: Exception) {
            uri.lastPathSegment
        }
    }

    private fun queryFileSize(uri: Uri): Long {
        return try {
            contentResolver.query(uri, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { c ->
                if (c.moveToFirst() && !c.isNull(0)) c.getLong(0) else -1L
            } ?: -1L
        } catch (_: Exception) {
            -1L
        }
    }

    private fun showToast(msg: String) {
        runOnUiThread {
            Toast.makeText(this, msg, Toast.LENGTH_SHORT).show()
        }
    }
}
