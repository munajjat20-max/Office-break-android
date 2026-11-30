package com.storytold.officebreak

import java.io.File
import java.io.IOException
import java.util.Locale

/**
 * Holds files waiting for the user to choose a destination. They live on disk so that
 * a save still completes if Android ends the app while the system file picker is open.
 */
class PendingSaveStore(
    private val directory: File,
    private val clock: () -> Long = System::currentTimeMillis
) {
    private var sequence = 0

    /** Returns a token naming the entry. Throws IOException if it cannot be stored. */
    @Synchronized
    fun add(name: String, bytes: ByteArray): String {
        if (!directory.isDirectory && !directory.mkdirs()) {
            throw IOException("Cannot create $directory")
        }
        sequence = (sequence + 1) % 10000
        val token = String.format(Locale.ROOT, "%013d_%04d", clock(), sequence)
        try {
            // The data file is written last: an entry is listed only once it is complete.
            OfficeBreakFiles.writeAtomically(nameFile(token)) { it.write(name.toByteArray(Charsets.UTF_8)) }
            OfficeBreakFiles.writeAtomically(binFile(token)) { it.write(bytes) }
        } catch (e: IOException) {
            remove(token)
            throw e
        }
        return token
    }

    /** Tokens of complete entries, oldest first. */
    fun tokens(): List<String> =
        directory.listFiles()
            ?.filter { it.isFile && it.name.endsWith(".bin") }
            ?.map { it.name.removeSuffix(".bin") }
            ?.sorted()
            ?: emptyList()

    fun dataFile(token: String): File? = binFile(token).takeIf { it.isFile }

    fun name(token: String): String =
        nameFile(token).takeIf { it.isFile }?.readText(Charsets.UTF_8)?.ifBlank { null } ?: "Document"

    fun remove(token: String) {
        binFile(token).delete()
        nameFile(token).delete()
    }

    fun clear() {
        directory.listFiles()?.forEach { it.delete() }
    }

    private fun binFile(token: String) = File(directory, "$token.bin")

    private fun nameFile(token: String) = File(directory, "$token.name")
}
