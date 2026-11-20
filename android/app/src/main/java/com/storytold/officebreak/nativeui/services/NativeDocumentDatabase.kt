package com.storytold.officebreak.nativeui.services

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.database.sqlite.SQLiteOpenHelper
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.DocumentRecord

class NativeDocumentDatabase(context: Context) :
    SQLiteOpenHelper(context.applicationContext, "officebreak_native_docs.db", null, 1) {

    override fun onCreate(db: SQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS documents (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                module TEXT NOT NULL,
                uri TEXT,
                size_bytes INTEGER NOT NULL DEFAULT 0,
                updated_at_ms INTEGER NOT NULL,
                tag TEXT NOT NULL DEFAULT 'General',
                pinned INTEGER NOT NULL DEFAULT 0
            )
            """.trimIndent()
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS idx_docs_updated ON documents(updated_at_ms DESC)")
    }

    override fun onUpgrade(db: SQLiteDatabase, oldVersion: Int, newVersion: Int) {
        // Schema v1
    }

    fun getAll(): List<DocumentRecord> {
        val out = mutableListOf<DocumentRecord>()
        readableDatabase.rawQuery(
            "SELECT id, name, module, uri, size_bytes, updated_at_ms, tag, pinned FROM documents ORDER BY pinned DESC, updated_at_ms DESC",
            null
        ).use { c ->
            while (c.moveToNext()) {
                val modName = c.getString(2)
                val mod = AppModule.values().firstOrNull { it.name == modName } ?: AppModule.DOC_BREAK
                out.add(
                    DocumentRecord(
                        id = c.getString(0),
                        name = c.getString(1),
                        module = mod,
                        uri = c.getString(3),
                        sizeBytes = c.getLong(4),
                        updatedAtMs = c.getLong(5),
                        tag = c.getString(6) ?: "General",
                        pinned = c.getInt(7) != 0
                    )
                )
            }
        }
        return out
    }

    fun upsert(doc: DocumentRecord) {
        val cv = ContentValues().apply {
            put("id", doc.id)
            put("name", doc.name)
            put("module", doc.module.name)
            put("uri", doc.uri)
            put("size_bytes", doc.sizeBytes)
            put("updated_at_ms", doc.updatedAtMs)
            put("tag", doc.tag)
            put("pinned", if (doc.pinned) 1 else 0)
        }
        writableDatabase.insertWithOnConflict("documents", null, cv, SQLiteDatabase.CONFLICT_REPLACE)
    }

    fun deleteById(id: String) {
        writableDatabase.delete("documents", "id = ?", arrayOf(id))
    }
}
