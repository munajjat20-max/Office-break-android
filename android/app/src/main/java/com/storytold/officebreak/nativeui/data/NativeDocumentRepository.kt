package com.storytold.officebreak.nativeui.data

import android.content.Context
import com.storytold.officebreak.RecentFilesManager
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.DocumentRecord
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import java.util.UUID

/**
 * Native Document Repository bridging existing Java RecentFilesManager (Phase 1).
 * Supports listing, creation, duplicate-safe renaming, tagging, pinning, and deletion.
 */
class NativeDocumentRepository(context: Context) {
    private val recentManager = RecentFilesManager(context.applicationContext.filesDir)
    private val _documents = MutableStateFlow<List<DocumentRecord>>(emptyList())
    val documents: StateFlow<List<DocumentRecord>> = _documents.asStateFlow()

    init {
        reloadFromNativeRecents()
    }

    fun reloadFromNativeRecents() {
        val loaded = mutableListOf<DocumentRecord>()
        try {
            val json = recentManager.getRecentFilesJson()
            val arr = JSONArray(json)
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val name = obj.optString("name", "Document.docx")
                val uri = obj.optString("uri", "")
                val size = obj.optLong("size", 0L)
                val ts = obj.optLong("lastOpenedMs", System.currentTimeMillis())
                loaded.add(
                    DocumentRecord(
                        id = obj.optString("docId", "").ifBlank { UUID.randomUUID().toString() },
                        name = name,
                        module = inferModule(name),
                        uri = uri.ifBlank { null },
                        sizeBytes = size,
                        updatedAtMs = ts
                    )
                )
            }
        } catch (_: Exception) {
            // Keep empty list safely on first launch
        }
        _documents.value = loaded
    }

    fun createDocument(baseName: String, module: AppModule): DocumentRecord {
        val uniqueName = ensureUniqueName(
            if (baseName.endsWith(module.defaultExtension, ignoreCase = true)) baseName
            else baseName + module.defaultExtension
        )
        val record = DocumentRecord(
            id = UUID.randomUUID().toString(),
            name = uniqueName,
            module = module,
            updatedAtMs = System.currentTimeMillis()
        )
        _documents.value = listOf(record) + _documents.value
        return record
    }

    fun renameDocument(id: String, requestedName: String): Result<DocumentRecord> {
        val trimmed = requestedName.trim()
        if (trimmed.isEmpty()) return Result.failure(IllegalArgumentException("Name cannot be empty"))
        val existing = _documents.value.firstOrNull { it.id == id }
            ?: return Result.failure(IllegalArgumentException("Document not found"))
        if (_documents.value.any { it.id != id && it.name.equals(trimmed, ignoreCase = true) }) {
            return Result.failure(IllegalStateException("A file named \"$trimmed\" already exists"))
        }
        val updated = existing.copy(name = trimmed, updatedAtMs = System.currentTimeMillis())
        _documents.value = _documents.value.map { if (it.id == id) updated else it }
        return Result.success(updated)
    }

    fun togglePinned(id: String) {
        _documents.value = _documents.value.map {
            if (it.id == id) it.copy(pinned = !it.pinned) else it
        }
    }

    fun setTag(id: String, tag: String) {
        _documents.value = _documents.value.map {
            if (it.id == id) it.copy(tag = tag) else it
        }
    }

    fun deleteDocument(id: String) {
        val target = _documents.value.firstOrNull { it.id == id }
        if (target?.uri != null) {
            try { recentManager.removeUri(target.uri) } catch (_: Exception) {}
        }
        _documents.value = _documents.value.filterNot { it.id == id }
    }

    private fun ensureUniqueName(candidate: String): String {
        val existing = _documents.value.map { it.name.lowercase() }.toSet()
        if (!existing.contains(candidate.lowercase())) return candidate
        val dot = candidate.lastIndexOf('.')
        val stem = if (dot > 0) candidate.substring(0, dot) else candidate
        val ext = if (dot > 0) candidate.substring(dot) else ""
        var n = 2
        while (existing.contains("$stem $n$ext".lowercase())) n++
        return "$stem $n$ext"
    }

    companion object {
        fun inferModule(fileName: String): AppModule {
            val lower = fileName.lowercase()
            return when {
                lower.endsWith(".xlsx") || lower.endsWith(".xls") || lower.endsWith(".csv") ||
                    lower.endsWith(".tsv") || lower.endsWith(".ods") -> AppModule.ECLIPSE_BREAK
                lower.endsWith(".pptx") || lower.endsWith(".ppt") || lower.endsWith(".odp") -> AppModule.SLIDE_BREAK
                else -> AppModule.DOC_BREAK
            }
        }
    }
}
