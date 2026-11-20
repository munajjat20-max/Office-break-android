package com.storytold.officebreak

import android.app.Activity
import android.app.NativeActivity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.util.Log
import android.widget.Toast
import java.io.ByteArrayOutputStream
import java.util.concurrent.Executors

/**
 * Office Break v3.0.0 — Pure Native Rust Activity (Zero WebView / Zero WebGL).
 *
 * Subclasses android.app.NativeActivity to provide:
 *  - Android Storage Access Framework (SAF) file open & save pickers for Rust Services
 *  - Incoming ACTION_VIEW / ACTION_EDIT ("Open with Office Break") intent routing
 *  - App shortcut routing (new_doc, new_sheet, new_slide, open_file)
 */
class OfficeBreakActivity : NativeActivity() {

    companion object {
        private const val TAG = "OfficeBreakNative"
        private const val REQ_OPEN_DOCUMENT = 4101
        private const val REQ_CREATE_DOCUMENT = 4102
        const val MAX_FILE_BYTES = 512L * 1024L * 1024L // 512 MB cap

        init {
            System.loadLibrary("officebreak_native")
        }
    }

    private val ioExecutor = Executors.newSingleThreadExecutor()

    @Volatile private var pendingOpenAppHint: Int = -1
    @Volatile private var pendingOpenReqId: Long = 0L
    @Volatile private var pendingSaveBytes: ByteArray? = null
    @Volatile private var pendingSaveName: String = "Document.docx"

    private external fun nativeOnFileOpened(appHint: Int, reqId: Long, name: String, bytes: ByteArray)
    private external fun nativeOnFileCancelled(appHint: Int, reqId: Long)
    private external fun nativeSwitchApp(appHint: Int)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        handleIncomingIntent(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    override fun onDestroy() {
        ioExecutor.shutdownNow()
        super.onDestroy()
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

    /** Called from Rust JNI (`android_saf_bridge.rs`) when user taps Open / Insert Picture. */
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

    /** Called from Rust JNI (`android_saf_bridge.rs`) when user taps Save / Export. */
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
