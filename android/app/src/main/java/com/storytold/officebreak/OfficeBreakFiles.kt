package com.storytold.officebreak

import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.Locale

class FileTooLargeException(val limitBytes: Long) : IOException("File is larger than $limitBytes bytes")

/**
 * File handling rules used by OfficeBreakActivity. No Android classes, so unit tests can run them.
 */
object OfficeBreakFiles {
    private const val MIB = 1024L * 1024L
    const val MIN_INPUT_LIMIT = 16L * MIB
    const val MAX_INPUT_BYTES = 256L * MIB
    const val MAX_FONT_BYTES = 32L * MIB
    private const val MAX_NAME_BYTES = 150

    /** A document is held in memory several times while it opens, so the limit follows free memory. */
    fun inputLimit(availableMemory: Long): Long =
        (availableMemory / 6).coerceIn(MIN_INPUT_LIMIT, MAX_INPUT_BYTES)

    fun copyLimited(input: InputStream, output: OutputStream, limit: Long): Long {
        val buffer = ByteArray(64 * 1024)
        var total = 0L
        while (true) {
            val count = input.read(buffer)
            if (count < 0) return total
            total += count
            if (total > limit) throw FileTooLargeException(limit)
            output.write(buffer, 0, count)
        }
    }

    /** What to call a chosen folder: its path on the device's own storage, otherwise its name. */
    fun folderLabel(documentId: String, displayName: String?): String =
        documentId.substringAfter("primary:", "").ifEmpty { displayName?.ifBlank { null } ?: "your folder" }

    fun isPdf(name: String, header: ByteArray): Boolean =
        name.lowercase(Locale.ROOT).endsWith(".pdf") ||
            (header.size >= 5 && String(header, 0, 5, Charsets.US_ASCII) == "%PDF-")

    /** Keeps names in any language; replaces only characters that file systems reject. */
    fun shareName(raw: String): String {
        val cleaned = raw
            .map { if (it in "\\/:*?\"<>|" || it.isISOControl()) '_' else it }
            .joinToString("")
            .trim()
            .trimStart('.')
        if (cleaned.isEmpty()) return "Document"
        val dot = cleaned.lastIndexOf('.')
        val extension = if (dot > 0 && cleaned.length - dot <= 16) cleaned.substring(dot) else ""
        var stem = cleaned.substring(0, cleaned.length - extension.length)
        while (stem.isNotEmpty() && (stem + extension).toByteArray(Charsets.UTF_8).size > MAX_NAME_BYTES) {
            stem = stem.dropLast(if (stem.last().isLowSurrogate()) 2 else 1)
        }
        return stem + extension
    }

    fun isFontName(name: String): Boolean {
        val lower = name.lowercase(Locale.ROOT)
        return lower.endsWith(".ttf") || lower.endsWith(".otf")
    }

    fun shadowsBundledFont(name: String, bundled: Collection<String>): Boolean =
        bundled.any { it.equals(name, ignoreCase = true) }

    /** Storage name for an imported font. It never replaces one of the bundled fonts. */
    fun fontFileName(raw: String, bundled: Collection<String>): String {
        var name = raw.replace(Regex("[^A-Za-z0-9._-]"), "_").trimStart('.').takeLast(100)
        if (!isFontName(name)) name = "${name.ifEmpty { "CustomFont" }}.ttf"
        return if (shadowsBundledFont(name, bundled)) "user_$name" else name
    }

    /**
     * Structural check of a TrueType/OpenType file: the table directory must fit,
     * every table must lie inside the file and the essential tables must exist.
     * Matches looks_like_font in the native library.
     */
    fun looksLikeFont(bytes: ByteArray): Boolean {
        fun be(offset: Long, width: Int): Long? {
            if (offset < 0 || offset + width > bytes.size) return null
            var value = 0L
            for (i in 0 until width) {
                value = (value shl 8) or (bytes[(offset + i).toInt()].toLong() and 0xFF)
            }
            return value
        }

        val collection = bytes.size >= 4 && String(bytes, 0, 4, Charsets.US_ASCII) == "ttcf"
        val start = if (collection) be(12, 4) ?: return false else 0L
        val version = be(start, 4) ?: return false
        if (version != 0x00010000L && version != 0x4F54544FL && version != 0x74727565L) return false
        val count = be(start + 4, 2) ?: return false
        if (count == 0L || count > 512L) return false

        val required = setOf("cmap", "head", "hhea", "hmtx", "maxp")
        val found = HashSet<String>()
        for (index in 0 until count.toInt()) {
            val record = start + 12 + index * 16L
            val offset = be(record + 8, 4) ?: return false
            val length = be(record + 12, 4) ?: return false
            if (offset + length > bytes.size) return false
            val tag = String(bytes, record.toInt(), 4, Charsets.ISO_8859_1)
            if (tag in required) found.add(tag)
        }
        return found.size == required.size
    }

    /** Writes through a temporary file so a reader never sees a partial result. */
    fun writeAtomically(target: File, write: (OutputStream) -> Unit) {
        val parent = target.absoluteFile.parentFile ?: throw IOException("No parent directory for $target")
        if (!parent.isDirectory && !parent.mkdirs()) throw IOException("Cannot create $parent")
        val temp = File(parent, "${target.name}.part")
        try {
            FileOutputStream(temp).use { out ->
                write(out)
                out.flush()
                out.fd.sync()
            }
            if (!temp.renameTo(target)) throw IOException("Cannot replace $target")
        } finally {
            temp.delete()
        }
    }
}
