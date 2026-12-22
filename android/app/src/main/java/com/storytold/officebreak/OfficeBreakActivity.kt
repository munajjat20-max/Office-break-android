package com.storytold.officebreak

import android.app.Activity
import android.app.ActivityManager
import android.app.NativeActivity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.os.Process
import android.provider.DocumentsContract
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
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * Office Break v3.3.0 — Pure Native Rust Activity (Phase A: SAF, PrintManager, Back Priority, WindowInsets, Clipboard).
 */
class OfficeBreakActivity : NativeActivity() {

    companion object {
        private const val TAG = "OfficeBreakNative"
        private const val REQ_OPEN_DOCUMENT = 4101
        private const val REQ_CREATE_DOCUMENT = 4102
        private const val REQ_OPEN_FONTS = 4103
        private const val REQ_OPEN_FOLDER = 4104
        private const val FOLDER_PREFS = "save_folder"
        private const val FOLDER_URI = "uri"
        private const val FOLDER_ACCESS =
            Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        // Results of writeToSaveFolder, matching save_folder.rs.
        private const val FOLDER_SAVED = 0
        private const val FOLDER_EXISTS = 1
        private const val FOLDER_FAILED = 2
        private const val SAVE_PREFS = "save_picker"
        private const val SAVE_TOKEN = "token"

        init {
            System.loadLibrary("officebreak_native")
        }
    }

    private val ioExecutor = Executors.newSingleThreadExecutor()

    @Volatile private var pendingOpenAppHint: Int = -1
    @Volatile private var pendingOpenReqId: Long = 0L
    private val pendingSaves by lazy { PendingSaveStore(File(filesDir, "pending_saves")) }
    private val writingSaves: MutableSet<String> = ConcurrentHashMap.newKeySet()
    // Touched only on the UI thread. Deliberately not persisted: after a restart no picker is showing.
    private var savePickerOpen = false

    private external fun nativeOnFileOpened(appHint: Int, reqId: Long, name: String, path: String)
    private external fun nativeOnFileCancelled(appHint: Int, reqId: Long)
    private external fun nativeSwitchApp(appHint: Int)
    private external fun nativeOnBackPressed(): Boolean
    private external fun nativeOnInsetsChanged(topDp: Int, bottomDp: Int, imeDp: Int)
    private external fun nativeOnSystemThemeChanged(isDark: Boolean)
    private external fun nativeOnUserFontsChanged()
    private external fun nativeOnAppPaused()
    private external fun nativeOnScreenMetricsChanged(widthDp: Int, heightDp: Int)
    private external fun nativeOnSaveFolderChanged(name: String)
    private external fun nativeOnFolderSave(reqId: Long, status: Int, detail: String)

    override fun onCreate(savedInstanceState: Bundle?) {
        // The native library reads these variables as soon as it starts.
        setFontEnvironment()
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) {
            // A fresh start: no picker result can still arrive for older saves.
            pendingSaves.clear()
            getSharedPreferences(SAVE_PREFS, Context.MODE_PRIVATE).edit().clear().apply()
        }
        File(cacheDir, "incoming").listFiles()?.forEach { it.delete() }
        // Queued first, so fonts are in place before an incoming file is read.
        ioExecutor.execute {
            prepareUnifiedFontDirectory()
            copyLicenseTexts()
        }
        ioExecutor.execute { reportSaveFolder() }
        setupWindowInsetsListener()
        setupBackNavigation()
        reportSystemTheme(resources.configuration)
        reportScreenMetrics()
        handleIncomingIntent(intent)
    }

    private fun setFontEnvironment() {
        try {
            Os.setenv("HOME", filesDir.absolutePath, true)
            Os.setenv("XDG_DATA_HOME", File(filesDir, ".local/share").absolutePath, true)
        } catch (e: Exception) {
            Log.w(TAG, "Unable to set HOME/XDG_DATA_HOME env", e)
        }
    }

    private fun bundledFontNames(): Set<String> =
        (assets.list("") ?: emptyArray()).filter { OfficeBreakFiles.isFontName(it) }.toSet()

    private fun prepareUnifiedFontDirectory() {
        try {
            val fontsDir = File(filesDir, ".local/share/fonts")
            if (!fontsDir.isDirectory) fontsDir.mkdirs()
            val userFontsDir = File(filesDir, "user_fonts")
            val bundled = bundledFontNames()
            if (bundled.isEmpty()) return

            // Earlier versions let an imported font take the file name of a bundled one.
            userFontsDir.listFiles()
                ?.filter { it.isFile && OfficeBreakFiles.shadowsBundledFont(it.name, bundled) }
                ?.forEach { it.renameTo(File(userFontsDir, "user_${it.name}")) }

            val marker = File(fontsDir, ".version")
            val expected = BuildConfig.VERSION_CODE.toString()
            val upgraded = !marker.exists() || marker.readText().trim() != expected
            for (name in bundled) {
                val outFile = File(fontsDir, name)
                if (upgraded || !outFile.isFile) {
                    OfficeBreakFiles.writeAtomically(outFile) { output ->
                        assets.open(name).use { input -> input.copyTo(output) }
                    }
                }
            }

            val userFonts = userFontsDir.listFiles()
                ?.filter {
                    it.isFile && OfficeBreakFiles.isFontName(it.name) &&
                        it.length() <= OfficeBreakFiles.MAX_FONT_BYTES &&
                        OfficeBreakFiles.looksLikeFont(it.readBytes())
                }
                ?: emptyList()

            // Drop fonts left over from removed imports or earlier versions.
            val keep = bundled + userFonts.map { it.name }
            fontsDir.listFiles()
                ?.filter { it.isFile && it.name != marker.name && it.name !in keep }
                ?.forEach { it.delete() }

            for (font in userFonts) {
                val dest = File(fontsDir, font.name)
                if (!dest.exists() || dest.length() != font.length()) {
                    OfficeBreakFiles.writeAtomically(dest) { output ->
                        font.inputStream().use { input -> input.copyTo(output) }
                    }
                }
            }
            marker.writeText(expected)
        } catch (e: Exception) {
            Log.e(TAG, "Failed to prepare unified font directory", e)
        } finally {
            try {
                nativeOnUserFontsChanged()
            } catch (_: Throwable) {}
        }
    }

    /** The About screen reads licence texts from internal storage. */
    private fun copyLicenseTexts() {
        try {
            val target = File(filesDir, "licenses")
            val names = assets.list("licenses") ?: return
            target.listFiles()?.filter { it.name !in names }?.forEach { it.delete() }
            for (name in names) {
                OfficeBreakFiles.writeAtomically(File(target, name)) { output ->
                    assets.open("licenses/$name").use { input -> input.copyTo(output) }
                }
            }
        } catch (e: Exception) {
            Log.w(TAG, "Failed to copy licence texts", e)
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
        // Let a save that is already being written finish.
        ioExecutor.shutdown()
        try {
            ioExecutor.awaitTermination(3, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {}
        // NativeActivity.onDestroy waits for the native thread, but its event loop never
        // ends and cannot start twice in one process. Android starts a new process instead.
        Process.killProcess(Process.myPid())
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
            // From Android 15 the app draws behind the system bars and must make room itself.
            // Older versions already keep the window clear of the navigation bar.
            val edgeToEdge = Build.VERSION.SDK_INT >= 35
            val topDp = (sysBars.top / density).toInt().coerceIn(0, if (edgeToEdge) 96 else 32)
            val bottomDp = if (edgeToEdge) (sysBars.bottom / density).toInt().coerceIn(0, 96) else 0
            val imeDp = if (edgeToEdge) (ime.bottom / density).toInt().coerceIn(0, 600) else 0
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

        if (action == Intent.ACTION_VIEW) {
            val uri = intent.data ?: return
            // A file path from another app could point at this app's private files.
            if (uri.scheme != ContentResolver.SCHEME_CONTENT) {
                showToast("Office Break can only open files shared by a file or storage app.")
                return
            }
            val mime = intent.type ?: try {
                contentResolver.getType(uri)
            } catch (_: Exception) {
                null
            } ?: ""
            readUriAndDispatch(uri, appHint = -1, reqId = 0L, mimeFallback = mime)
        }
    }


    @Suppress("unused")
    fun shareFileBytes(fileName: String, mimeType: String, data: ByteArray) {
        ioExecutor.execute {
            try {
                val shareDir = File(cacheDir, "shared_exports")
                if (!shareDir.exists()) shareDir.mkdirs()
                val dayAgo = System.currentTimeMillis() - 24 * 60 * 60 * 1000L
                shareDir.listFiles()?.filter { it.lastModified() < dayAgo }?.forEach { it.delete() }
                val safeName = OfficeBreakFiles.shareName(fileName)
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
        val name = File(suggestedName).name.ifBlank { "Document.docx" }
        // An IOException here reaches the native caller, which tells the user.
        pendingSaves.add(name, bytes)
        runOnUiThread { showNextSavePicker() }
    }

    /** Shows one system picker at a time for the oldest file still waiting. UI thread only. */
    private fun showNextSavePicker() {
        if (savePickerOpen || isFinishing || isDestroyed) return
        val prefs = getSharedPreferences(SAVE_PREFS, Context.MODE_PRIVATE)
        for (token in pendingSaves.tokens()) {
            if (token in writingSaves) continue
            val name = pendingSaves.name(token)
            try {
                val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = OfficeBreakFileRouter.mimeForFilename(name)
                    putExtra(Intent.EXTRA_TITLE, name)
                }
                prefs.edit().putString(SAVE_TOKEN, token).apply()
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_CREATE_DOCUMENT)
                savePickerOpen = true
                return
            } catch (e: Exception) {
                Log.e(TAG, "Failed to launch save picker", e)
                pendingSaves.remove(token)
                showToast("Could not save $name: ${e.message}")
            }
        }
    }

    private fun onSaveDestinationChosen(resultCode: Int, uri: Uri?) {
        savePickerOpen = false
        val prefs = getSharedPreferences(SAVE_PREFS, Context.MODE_PRIVATE)
        val token = prefs.getString(SAVE_TOKEN, null)
        prefs.edit().remove(SAVE_TOKEN).apply()

        if (resultCode != Activity.RESULT_OK || uri == null) {
            token?.let { pendingSaves.remove(it) }
        } else {
            val source = token?.let { pendingSaves.dataFile(it) }
            if (token == null || source == null) {
                showToast("Save failed: the file is no longer available. Please save again.")
            } else {
                val name = pendingSaves.name(token)
                writingSaves.add(token)
                ioExecutor.execute { writeSavedFile(token, name, source, uri) }
            }
        }
        showNextSavePicker()
    }

    private fun writeSavedFile(token: String, name: String, source: File, uri: Uri) {
        var opened = false
        try {
            val output = contentResolver.openOutputStream(uri, "wt")
                ?: throw IllegalStateException("Output stream was null")
            opened = true
            output.use { out ->
                source.inputStream().use { input -> input.copyTo(out) }
                out.flush()
            }
            showToast("Saved $name")
        } catch (e: Exception) {
            Log.e(TAG, "Failed writing saved file", e)
            // Do not leave a partial file that looks like a successful save.
            if (opened) {
                try {
                    DocumentsContract.deleteDocument(contentResolver, uri)
                } catch (cleanup: Exception) {
                    Log.w(TAG, "Could not remove partial file", cleanup)
                }
            }
            showToast("Save failed: $name was not saved. ${e.message ?: ""}")
        } finally {
            pendingSaves.remove(token)
            writingSaves.remove(token)
        }
    }

    @Suppress("unused")
    fun launchFolderPicker() {
        runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
                    addFlags(FOLDER_ACCESS or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
                    putExtra(Intent.EXTRA_LOCAL_ONLY, true)
                }
                @Suppress("DEPRECATION")
                startActivityForResult(intent, REQ_OPEN_FOLDER)
            } catch (e: Exception) {
                Log.e(TAG, "Failed to launch folder picker", e)
                showToast("Could not open the folder picker: ${e.message}")
            }
        }
    }

    @Suppress("unused")
    fun clearSaveFolder() {
        ioExecutor.execute {
            savedFolder()?.let { releaseFolder(it) }
            folderPrefs().edit().remove(FOLDER_URI).apply()
            reportSaveFolder()
        }
    }

    /** Writes a copy into the chosen folder. An existing file is replaced only with [overwrite]. */
    @Suppress("unused")
    fun writeToSaveFolder(reqId: Long, name: String, bytes: ByteArray, overwrite: Boolean) {
        ioExecutor.execute {
            var created: Uri? = null
            try {
                val tree = savedFolder()
                    ?: throw IllegalStateException("Access to the folder was lost. Choose it again in Settings.")
                val existing = findInFolder(tree, name)
                if (existing != null && !overwrite) {
                    nativeOnFolderSave(reqId, FOLDER_EXISTS, name)
                    return@execute
                }
                val target = existing ?: DocumentsContract.createDocument(
                    contentResolver,
                    DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree)),
                    OfficeBreakFileRouter.mimeForFilename(name),
                    name
                )?.also { created = it }
                    ?: throw IllegalStateException("The file could not be created.")
                val output = contentResolver.openOutputStream(target, "wt")
                    ?: throw IllegalStateException("The file could not be opened.")
                output.use {
                    it.write(bytes)
                    it.flush()
                }
                // The storage app may have adjusted the name.
                nativeOnFolderSave(reqId, FOLDER_SAVED, queryDisplayName(target) ?: name)
            } catch (e: Exception) {
                Log.e(TAG, "Failed writing to the save folder", e)
                // Do not leave a partial new file behind.
                created?.let {
                    try {
                        DocumentsContract.deleteDocument(contentResolver, it)
                    } catch (cleanup: Exception) {
                        Log.w(TAG, "Could not remove partial file", cleanup)
                    }
                }
                nativeOnFolderSave(reqId, FOLDER_FAILED, e.message ?: "The folder could not be written.")
            }
        }
    }

    private fun onFolderChosen(uri: Uri) {
        ioExecutor.execute {
            try {
                contentResolver.takePersistableUriPermission(uri, FOLDER_ACCESS)
                val previous = savedFolder()
                folderPrefs().edit().putString(FOLDER_URI, uri.toString()).apply()
                if (previous != null && previous != uri) releaseFolder(previous)
            } catch (e: Exception) {
                Log.e(TAG, "Could not keep access to the folder", e)
                showToast("Office Break could not keep access to that folder.")
            }
            reportSaveFolder()
        }
    }

    private fun folderPrefs() = getSharedPreferences(FOLDER_PREFS, Context.MODE_PRIVATE)

    /** The chosen folder, if Android still lets this app write to it. */
    private fun savedFolder(): Uri? {
        val uri = folderPrefs().getString(FOLDER_URI, null)?.let { Uri.parse(it) } ?: return null
        return uri.takeIf { chosen ->
            contentResolver.persistedUriPermissions.any { it.uri == chosen && it.isWritePermission }
        }
    }

    private fun releaseFolder(uri: Uri) {
        try {
            contentResolver.releasePersistableUriPermission(uri, FOLDER_ACCESS)
        } catch (e: SecurityException) {
            Log.w(TAG, "Folder access was already gone", e)
        }
    }

    private fun reportSaveFolder() {
        val label = try {
            savedFolder()?.let { tree ->
                val id = DocumentsContract.getTreeDocumentId(tree)
                val root = DocumentsContract.buildDocumentUriUsingTree(tree, id)
                OfficeBreakFiles.folderLabel(id, queryDisplayName(root))
            }
        } catch (e: Exception) {
            Log.w(TAG, "Could not read the save folder", e)
            null
        }
        nativeOnSaveFolderChanged(label ?: "")
    }

    private fun findInFolder(tree: Uri, name: String): Uri? {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))
        val columns = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME
        )
        val cursor = contentResolver.query(children, columns, null, null, null)
            ?: throw IllegalStateException("The folder could not be read.")
        cursor.use {
            while (it.moveToNext()) {
                // Shared storage treats names that differ only in case as the same file.
                if (name.equals(it.getString(1), ignoreCase = true)) {
                    return DocumentsContract.buildDocumentUriUsingTree(tree, it.getString(0))
                }
            }
        }
        return null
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

            REQ_CREATE_DOCUMENT -> onSaveDestinationChosen(resultCode, data?.data)

            REQ_OPEN_FOLDER -> {
                val uri = data?.data
                if (resultCode == Activity.RESULT_OK && uri != null) onFolderChosen(uri)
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
                ioExecutor.execute { importFonts(uris) }
            }
        }
    }

    private fun importFonts(uris: List<Uri>) {
        val userDir = File(filesDir, "user_fonts")
        val unifiedDir = File(filesDir, ".local/share/fonts")
        val bundled = bundledFontNames()
        var imported = 0
        for (uri in uris) {
            try {
                val buffer = ByteArrayOutputStream()
                contentResolver.openInputStream(uri)?.use {
                    OfficeBreakFiles.copyLimited(it, buffer, OfficeBreakFiles.MAX_FONT_BYTES)
                } ?: continue
                val bytes = buffer.toByteArray()
                if (!OfficeBreakFiles.looksLikeFont(bytes)) continue
                val name = OfficeBreakFiles.fontFileName(queryDisplayName(uri) ?: "CustomFont.ttf", bundled)
                OfficeBreakFiles.writeAtomically(File(userDir, name)) { it.write(bytes) }
                OfficeBreakFiles.writeAtomically(File(unifiedDir, name)) { it.write(bytes) }
                imported++
            } catch (e: Exception) {
                Log.w(TAG, "Skipping invalid font URI $uri", e)
            } catch (e: OutOfMemoryError) {
                Log.w(TAG, "Not enough memory for font $uri", e)
            }
        }
        val skipped = uris.size - imported
        if (imported > 0) {
            showToast("Imported $imported font(s)" + if (skipped > 0) ", skipped $skipped invalid" else "")
            nativeOnUserFontsChanged()
        } else {
            showToast("No valid .ttf/.otf font files selected")
        }
    }

    private fun readUriAndDispatch(uri: Uri, appHint: Int, reqId: Long, mimeFallback: String) {
        ioExecutor.execute {
            var staged: File? = null
            try {
                val displayName = queryDisplayName(uri) ?: "Document"
                val limit = OfficeBreakFiles.inputLimit(availableMemory())
                if (queryFileSize(uri) > limit) throw FileTooLargeException(limit)

                val incoming = File(cacheDir, "incoming")
                if (!incoming.isDirectory) incoming.mkdirs()
                val file = File.createTempFile("in_", ".tmp", incoming)
                staged = file
                val input = contentResolver.openInputStream(uri)
                    ?: throw IllegalStateException("Could not open input stream")
                input.use { source ->
                    FileOutputStream(file).use { out -> OfficeBreakFiles.copyLimited(source, out, limit) }
                }

                val resolvedApp = if (appHint >= 0) {
                    appHint
                } else {
                    OfficeBreakFileRouter.routeAppHint(displayName, mimeFallback)
                }
                val header = ByteArray(5)
                val headerLength = file.inputStream().use { it.read(header) }
                if (OfficeBreakFiles.isPdf(displayName, header.copyOf(headerLength.coerceAtLeast(0)))) {
                    showToast("This file is inaccessible by Office Break.")
                    nativeOnFileCancelled(resolvedApp, reqId)
                    return@execute
                }
                // The native side reads the file during this call and deletes it.
                nativeOnFileOpened(resolvedApp, reqId, displayName, file.absolutePath)
            } catch (e: FileTooLargeException) {
                showToast("File is too large to open on this device (limit ${e.limitBytes / (1024 * 1024)} MB)")
                nativeOnFileCancelled(appHint, reqId)
            } catch (e: Exception) {
                Log.e(TAG, "Error reading URI $uri", e)
                showToast("Error opening file: ${e.message}")
                nativeOnFileCancelled(appHint, reqId)
            } catch (e: OutOfMemoryError) {
                Log.e(TAG, "Out of memory reading URI $uri", e)
                showToast("Not enough memory to open this file")
                nativeOnFileCancelled(appHint, reqId)
            } finally {
                staged?.delete()
            }
        }
    }

    private fun availableMemory(): Long {
        val info = ActivityManager.MemoryInfo()
        (getSystemService(Context.ACTIVITY_SERVICE) as? ActivityManager)?.getMemoryInfo(info)
        return info.availMem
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
