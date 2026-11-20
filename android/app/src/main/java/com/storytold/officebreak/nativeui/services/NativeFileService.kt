package com.storytold.officebreak.nativeui.services

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import com.storytold.officebreak.nativeui.model.AppModule
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.ByteArrayOutputStream

data class SafFileMetadata(
    val uri: Uri,
    val displayName: String,
    val mimeType: String,
    val sizeBytes: Long,
    val module: AppModule
)

class NativeFileService(private val context: Context) {

    fun takePersistablePermissions(uri: Uri): Boolean {
        return try {
            context.contentResolver.takePersistableUriPermission(
                uri,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
            true
        } catch (_: SecurityException) {
            try {
                context.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                true
            } catch (_: SecurityException) {
                false
            }
        }
    }

    fun resolveMetadata(uri: Uri): SafFileMetadata {
        var name = "Document.docx"
        var size = 0L
        try {
            val cols = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE)
            context.contentResolver.query(uri, cols, null, null, null)?.use { c ->
                if (c.moveToFirst()) {
                    val ni = c.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val si = c.getColumnIndex(OpenableColumns.SIZE)
                    if (ni >= 0) c.getString(ni)?.takeIf { it.isNotBlank() }?.let { name = it }
                    if (si >= 0 && !c.isNull(si)) size = c.getLong(si)
                }
            }
        } catch (_: Exception) {}

        val mime = context.contentResolver.getType(uri) ?: inferMimeType(name)
        return SafFileMetadata(uri, name, mime, size, inferModule(name, mime))
    }

    fun isUriAccessible(uriString: String?): Boolean {
        if (uriString.isNullOrBlank()) return false
        return try {
            context.contentResolver.openAssetFileDescriptor(Uri.parse(uriString), "r")?.use { true } ?: false
        } catch (_: Exception) {
            false
        }
    }

    suspend fun readBytes(uri: Uri): Result<ByteArray> = withContext(Dispatchers.IO) {
        try {
            val out = ByteArrayOutputStream()
            val buf = ByteArray(65536)
            var total = 0L
            context.contentResolver.openInputStream(uri)?.use { stream ->
                while (true) {
                    val read = stream.read(buf)
                    if (read <= 0) break
                    total += read
                    if (total > MAX_FILE_BYTES) {
                        return@withContext Result.failure(IllegalStateException("File exceeds 512 MB limit"))
                    }
                    out.write(buf, 0, read)
                }
            } ?: return@withContext Result.failure(IllegalStateException("Cannot open SAF input stream"))
            Result.success(out.toByteArray())
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    suspend fun writeBytesAtomic(uri: Uri, data: ByteArray): Result<Unit> = withContext(Dispatchers.IO) {
        try {
            context.contentResolver.openOutputStream(uri, "wt")?.use { out ->
                out.write(data)
                out.flush()
            } ?: return@withContext Result.failure(IllegalStateException("Cannot open SAF output stream"))
            Result.success(Unit)
        } catch (e: Exception) {
            Result.failure(e)
        }
    }

    companion object {
        const val MAX_FILE_BYTES: Long = 512L * 1024L * 1024L

        fun inferModule(fileName: String, mimeType: String = ""): AppModule {
            val lower = fileName.lowercase()
            val m = mimeType.lowercase()
            return when {
                lower.endsWith(".xlsx") || lower.endsWith(".xls") || lower.endsWith(".csv") ||
                    lower.endsWith(".tsv") || lower.endsWith(".ods") ||
                    m.contains("spreadsheet") || m.contains("excel") || m.contains("csv") -> AppModule.ECLIPSE_BREAK
                lower.endsWith(".pptx") || lower.endsWith(".ppt") || lower.endsWith(".odp") ||
                    m.contains("presentation") || m.contains("powerpoint") -> AppModule.SLIDE_BREAK
                else -> AppModule.DOC_BREAK
            }
        }

        fun inferMimeType(fileName: String): String {
            val lower = fileName.lowercase()
            return when {
                lower.endsWith(".docx") -> "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
                lower.endsWith(".doc") -> "application/msword"
                lower.endsWith(".odt") -> "application/vnd.oasis.opendocument.text"
                lower.endsWith(".rtf") -> "application/rtf"
                lower.endsWith(".md") -> "text/markdown"
                lower.endsWith(".txt") -> "text/plain"
                lower.endsWith(".xlsx") -> "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
                lower.endsWith(".xls") -> "application/vnd.ms-excel"
                lower.endsWith(".csv") -> "text/csv"
                lower.endsWith(".tsv") -> "text/tab-separated-values"
                lower.endsWith(".ods") -> "application/vnd.oasis.opendocument.spreadsheet"
                lower.endsWith(".pptx") -> "application/vnd.openxmlformats-officedocument.presentationml.presentation"
                lower.endsWith(".ppt") -> "application/ms-powerpoint"
                lower.endsWith(".odp") -> "application/vnd.oasis.opendocument.presentation"
                else -> "application/octet-stream"
            }
        }
    }
}
