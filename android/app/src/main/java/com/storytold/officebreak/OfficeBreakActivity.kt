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
import android.system.Os
import android.util.Log
import android.widget.Toast
import android.window.OnBackInvokedCallback
import android.window.OnBackInvokedDispatcher
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import java.io.ByteArrayOutputStream
import java.io.File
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
        private const val REQ_OPEN_FONTS = 4103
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
    private external fun nativeOnUserFontsChanged()
    private external fun nativeOnAppPaused()
    private external fun nativeOnScreenMetricsChanged(widthDp: Int, heightDp: Int)

    override fun onCreate(savedInstanceState: Bundle?) {
        prepareUnifiedFontDirectory()
        super.onCreate(savedInstanceState)
        setupWindowInsetsListener()
        setupBackNavigation()
        reportSystemTheme(resources.configuration)
        reportScreenMetrics()
        handleIncomingIntent(intent)
    }

    private fun prepareUnifiedFontDirectory() {
        try {
            val localShare = File(filesDir, ".local/share")
            val fontsDir = File(localShare, "fonts")
            if (!fontsDir.exists()) fontsDir.mkdirs()

            try {
                Os.setenv("HOME", filesDir.absolutePath, true)
                Os.setenv("XDG_DATA_HOME", localShare.absolutePath, true)
            } catch (e: Exception) {
                Log.w(TAG, "Unable to set HOME/XDG_DATA_HOME env", e)
            }

            val marker = File(fontsDir, ".version")
            val expected = BuildConfig.VERSION_CODE.toString()
            if (!marker.exists() || marker.readText().trim() != expected) {
                val assetList = assets.list("") ?: emptyArray()
                for (name in assetList) {
                    val lower = name.lowercase()
                    if (!lower.endsWith(".ttf") && !lower.endsWith(".otf")) continue
                    val outFile = File(fontsDir, name)
                    assets.open(name).use { input ->
                        FileOutputStream(outFile).use { output ->
                            input.copyTo(output)
                        }
                    }
                }
                marker.writeText(expected)
            }

            val userFontsDir = File(filesDir, "user_fonts")
            if (userFontsDir.isDirectory) {
                userFontsDir.listFiles()?.forEach { f ->
                    val lower = f.name.lowercase()
                    if (f.isFile && (lower.endsWith(".ttf") || lower.endsWith(".otf"))) {
                        val dest = File(fontsDir, f.name)
                        if (!dest.exists() || dest.length() != f.length()) {
                            f.copyTo(dest, overwrite = true)
                        }
                    }
                }
            }
        } catch (e: Exception) {
            Log.e(TAG, "Failed to prepare unified font directory", e)
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        reportSystemTheme(newConfig)
        reportScreenMetrics()
    }

    private fun reportScreenMetrics() {
        try {
            val dm = resources.displayMetrics
            val density = dm.density.coerceAtLeast(1f)
            val wDp = (dm.widthPixels / density).toInt().coerceAtLeast(1)
            val hDp = (dm.heightPixels / density).toInt().coerceAtLeast(1)
            nativeOnScreenMetricsChanged(wDp, hDp)
        } catch (_: Throwable) {}
    }

    override fun onPause() {
        try {
            nativeOnAppPaused()
        } catch (_: Throwable) {}
        super.onPause()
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
    fun shareFileBytes(fileName: String, mimeType: String, data: ByteArray) {
        ioExecutor.execute {
            try {
                val shareDir = File(cacheDir, "shared_exports")
                if (!shareDir.exists()) shareDir.mkdirs()
                val safeName = fileName.replace(Regex("[^A-Za-z0-9._ -]"), "_").ifBlank { "Document.pdf" }
                val outFile = File(shareDir, safeName)
                outFile.writeBytes(data)
                val uri = FileProvider.getUriForFile(
                    this,
                    "${BuildConfig.APPLICATION_ID}.fileprovider",
                    outFile
                )
                val resolvedMime = mimeType.ifBlank { "*/*" }
                runOnUiThread {
                    try {
                        val sendIntent = Intent(Intent.ACTION_SEND).apply {
                            type = resolvedMime
                            putExtra(Intent.EXTRA_STREAM, uri)
                            putExtra(Intent.EXTRA_SUBJECT, safeName)
                            clipData = ClipData.newRawUri(safeName, uri)
                            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        }
                        val chooser = Intent.createChooser(sendIntent, "Share $safeName")
                        chooser.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        startActivity(chooser)
                    } catch (e: Exception) {
                        Log.e(TAG, "Failed to start share chooser", e)
                        showToast("Could not share file: ${e.message}")
                    }
                }
            } catch (e: Exception) {
                Log.e(TAG, "Failed to stage file for sharing", e)
                showToast("Could not prepare file for sharing: ${e.message}")
            }
        }
    }

    @Suppress("unused")
    fun launchFontPicker() {
        runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                }
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_OPEN_FONTS)
            } catch (e: Exception) {
                Log.e(TAG, "Failed to launch font picker", e)
                showToast("Could not open font picker: ${e.message}")
            }
        }
    }

    private fun isValidFontMagic(bytes: ByteArray): Boolean {
        if (bytes.size < 4) return false
        val b0 = bytes[0].toInt() and 0xFF
        val b1 = bytes[1].toInt() and 0xFF
        val b2 = bytes[2].toInt() and 0xFF
        val b3 = bytes[3].toInt() and 0xFF
        // TrueType (00 01 00 00), OpenType CFF ('OTTO'), TrueType Collection ('ttcf'), Apple TrueType ('true')
        return (b0 == 0x00 && b1 == 0x01 && b2 == 0x00 && b3 == 0x00) ||
            (b0 == 0x4F && b1 == 0x54 && b2 == 0x54 && b3 == 0x4F) ||
            (b0 == 0x74 && b1 == 0x74 && b2 == 0x63 && b3 == 0x66) ||
            (b0 == 0x74 && b1 == 0x72 && b2 == 0x75 && b3 == 0x65)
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
        pendingSaveName = File(suggestedName).name.replace(Regex("^ob_\\d+_"), "").ifBlank { "Document.docx" }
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

            REQ_OPEN_FONTS -> {
                if (resultCode != Activity.RESULT_OK || data == null) return
                val uris = mutableListOf<Uri>()
                data.clipData?.let { clip ->
                    for (i in 0 until clip.itemCount) {
                        clip.getItemAt(i)?.uri?.let { uris.add(it) }
                    }
                }
                if (uris.isEmpty()) {
                    data.data?.let { uris.add(it) }
                }
                if (uris.isEmpty()) return
                ioExecutor.execute {
                    val fontsDir = java.io.File(filesDir, "user_fonts")
                    if (!fontsDir.exists()) fontsDir.mkdirs()
                    var imported = 0
                    for (u in uris) {
                        try {
                            val rawName = queryDisplayName(u) ?: "CustomFont.ttf"
                            val safeName = rawName.replace(Regex("[^A-Za-z0-9._-]"), "_")
                            val bytes = contentResolver.openInputStream(u)?.use { it.readBytes() } ?: continue
                            if (bytes.size > 32 * 1024 * 1024 || !isValidFontMagic(bytes)) continue
                            java.io.File(fontsDir, safeName).writeBytes(bytes)
                            val unifiedDir = File(filesDir, ".local/share/fonts")
                            if (!unifiedDir.exists()) unifiedDir.mkdirs()
                            File(unifiedDir, safeName).writeBytes(bytes)
                            imported++
                        } catch (e: Exception) {
                            Log.w(TAG, "Skipping invalid font URI $u", e)
                        }
                    }
                    if (imported > 0) {
                        showToast("Imported $imported font(s)")
                        nativeOnUserFontsChanged()
                    } else {
                        showToast("No valid .ttf/.otf font files selected")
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
                val isPdf = displayName.lowercase().endsWith(".pdf") ||
                    (bytes.size >= 5 && bytes[0] == '%'.code.toByte() && bytes[1] == 'P'.code.toByte() &&
                        bytes[2] == 'D'.code.toByte() && bytes[3] == 'F'.code.toByte() && bytes[4] == '-'.code.toByte())
                if (isPdf) {
                    showToast("This file is inaccessible by Office Break.")
                    nativeOnFileCancelled(resolvedApp, reqId)
                    return@execute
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
