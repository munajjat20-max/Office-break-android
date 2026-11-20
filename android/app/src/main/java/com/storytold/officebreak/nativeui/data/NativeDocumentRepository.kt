package com.storytold.officebreak.nativeui.data

import android.content.Context
import android.net.Uri
import com.storytold.officebreak.RecentFilesManager
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.services.NativeDocumentDatabase
import com.storytold.officebreak.nativeui.services.NativeFileService
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.util.UUID

class NativeDocumentRepository(context: Context) {
    private val appContext = context.applicationContext
    private val db = NativeDocumentDatabase(appContext)
    private val recentManager = RecentFilesManager(appContext.filesDir)
    private val fileService = NativeFileService(appContext)

    private val _documents = MutableStateFlow<List<DocumentRecord>>(emptyList())
    val documents: StateFlow<List<DocumentRecord>> = _documents.asStateFlow()

    init {
        syncFromLegacyRecentsAndLoad()
    }

    fun syncFromLegacyRecentsAndLoad() {
        val existing = db.getAll().associateBy { it.uri ?: it.id }.toMutableMap()
        try {
            val legacyEntries: List<RecentFilesManager.RecentEntry> = recentManager.getEntries()
            for (entry in legacyEntries) {
                val uri = entry.uriString?.takeIf { it.isNotBlank() }
                val key = uri ?: entry.docId
                if (key != null && !existing.containsKey(key)) {
                    val name = entry.displayName?.ifBlank { "Document.docx" } ?: "Document.docx"
                    val record = DocumentRecord(
                        id = entry.docId?.ifBlank { UUID.randomUUID().toString() } ?: UUID.randomUUID().toString(),
                        name = name,
                        module = NativeFileService.inferModule(name, entry.mime ?: ""),
                        uri = uri,
                        sizeBytes = entry.size,
                        updatedAtMs = entry.lastOpenedMs
                    )
                    db.upsert(record)
                    existing[key] = record
                }
            }
        } catch (_: Exception) {}
        _documents.value = db.getAll()
    }

    fun importFromSafUri(uri: Uri): DocumentRecord {
        fileService.takePersistablePermissions(uri)
        val meta = fileService.resolveMetadata(uri)
        val uriStr = uri.toString()
        val existing = _documents.value.firstOrNull { it.uri == uriStr }
        val record = (existing ?: DocumentRecord(
            id = UUID.randomUUID().toString(),
            name = ensureUniqueName(meta.displayName),
            module = meta.module,
            uri = uriStr
        )).copy(
            name = existing?.name ?: ensureUniqueName(meta.displayName),
            sizeBytes = meta.sizeBytes,
            updatedAtMs = System.currentTimeMillis()
        )
        db.upsert(record)
        try {
            recentManager.recordRecent(
                record.id,
                uriStr,
                record.name,
                meta.mimeType,
                record.sizeBytes,
                true,
                record.updatedAtMs
            )
        } catch (_: Exception) {}
        _documents.value = db.getAll()
        return record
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
        db.upsert(record)
        _documents.value = db.getAll()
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
        db.upsert(updated)
        _documents.value = db.getAll()
        return Result.success(updated)
    }

    fun togglePinned(id: String) {
        val target = _documents.value.firstOrNull { it.id == id } ?: return
        db.upsert(target.copy(pinned = !target.pinned))
        _documents.value = db.getAll()
    }

    fun setTag(id: String, tag: String) {
        val target = _documents.value.firstOrNull { it.id == id } ?: return
        db.upsert(target.copy(tag = tag))
        _documents.value = db.getAll()
    }

    fun deleteDocument(id: String) {
        val target = _documents.value.firstOrNull { it.id == id }
        if (target?.uri != null) {
            try { recentManager.removeByUri(target.uri) } catch (_: Exception) {}
        }
        db.deleteById(id)
        _documents.value = db.getAll()
    }

    fun isDocumentAvailable(doc: DocumentRecord): Boolean =
        doc.uri == null || fileService.isUriAccessible(doc.uri)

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
}
