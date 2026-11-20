package com.storytold.officebreak.nativeui.rust

import org.json.JSONArray
import org.json.JSONObject

data class NativeEngineInfo(
    val loaded: Boolean,
    val engine: String,
    val version: String,
    val backend: String,
    val arch: String,
    val error: String? = null
)

data class NativeParagraph(
    val id: String,
    val style: String = "Body",
    val text: String = "",
    val bold: Boolean = false,
    val italic: Boolean = false
)

data class NativeDocModel(
    val title: String,
    val paragraphs: List<NativeParagraph>
)

data class NativeDocStats(
    val paragraphs: Int = 0,
    val words: Int = 0,
    val chars: Int = 0
)

data class NativeParseResult(
    val ok: Boolean,
    val parseMs: Double,
    val doc: NativeDocModel,
    val stats: NativeDocStats,
    val error: String? = null
)

object NativeRustBridge {
    private var loaded = false
    private var initError: String? = null

    init {
        try {
            System.loadLibrary("officebreak_native")
            loaded = true
        } catch (t: Throwable) {
            loaded = false
            initError = t.message ?: t.javaClass.simpleName
        }
    }

    @JvmStatic
    private external fun nativeGetEngineInfo(): String

    @JvmStatic
    private external fun nativeParseDocx(bytes: ByteArray): String

    @JvmStatic
    private external fun nativeBuildDocx(docJson: String): ByteArray

    @JvmStatic
    private external fun nativeComputeStats(docJson: String): String

    fun isLoaded(): Boolean = loaded

    fun getEngineInfo(): NativeEngineInfo {
        if (!loaded) {
            return NativeEngineInfo(
                loaded = false,
                engine = "unavailable",
                version = "2.6.6",
                backend = "kotlin-fallback",
                arch = "none",
                error = initError
            )
        }
        return try {
            val obj = JSONObject(nativeGetEngineInfo())
            NativeEngineInfo(
                loaded = true,
                engine = obj.optString("engine", "officebreak_native"),
                version = obj.optString("version", "2.6.6"),
                backend = obj.optString("backend", "rust-ooxml-poc"),
                arch = obj.optString("arch", "unknown")
            )
        } catch (e: Exception) {
            NativeEngineInfo(false, "error", "2.6.6", "error", "unknown", e.message)
        }
    }

    fun parseDocx(bytes: ByteArray, fallbackTitle: String = "Document.docx"): NativeParseResult {
        if (!loaded) {
            val fallbackDoc = NativeDocModel(
                title = fallbackTitle,
                paragraphs = listOf(NativeParagraph("p_0", "Body", ""))
            )
            return NativeParseResult(
                ok = false,
                parseMs = 0.0,
                doc = fallbackDoc,
                stats = NativeDocStats(1, 0, 0),
                error = "Rust native library not loaded: ${initError ?: "unknown"}"
            )
        }
        return try {
            val root = JSONObject(nativeParseDocx(bytes))
            val ok = root.optBoolean("ok", false)
            val parseMs = root.optDouble("parse_ms", 0.0)
            val err = root.optString("error", "").takeIf { it.isNotBlank() }

            val docObj = root.optJSONObject("doc")
            val paras = mutableListOf<NativeParagraph>()
            if (docObj != null) {
                val arr = docObj.optJSONArray("paragraphs")
                if (arr != null) {
                    for (i in 0 until arr.length()) {
                        val p = arr.optJSONObject(i) ?: continue
                        paras.add(
                            NativeParagraph(
                                id = p.optString("id", "p_$i"),
                                style = p.optString("style", "Body"),
                                text = p.optString("text", ""),
                                bold = p.optBoolean("bold", false),
                                italic = p.optBoolean("italic", false)
                            )
                        )
                    }
                }
            }
            if (paras.isEmpty()) {
                paras.add(NativeParagraph("p_0", "Body", ""))
            }
            val statsObj = root.optJSONObject("stats")
            val stats = NativeDocStats(
                paragraphs = statsObj?.optInt("paragraphs", paras.size) ?: paras.size,
                words = statsObj?.optInt("words", 0) ?: 0,
                chars = statsObj?.optInt("chars", 0) ?: 0
            )
            NativeParseResult(
                ok = ok,
                parseMs = parseMs,
                doc = NativeDocModel(fallbackTitle, paras),
                stats = stats,
                error = err
            )
        } catch (e: Exception) {
            val fallbackDoc = NativeDocModel(fallbackTitle, listOf(NativeParagraph("p_0", "Body", "")))
            NativeParseResult(false, 0.0, fallbackDoc, NativeDocStats(1, 0, 0), e.message)
        }
    }

    fun buildDocx(doc: NativeDocModel): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            nativeBuildDocx(serializeDoc(doc))
        } catch (_: Exception) {
            ByteArray(0)
        }
    }

    fun computeStats(doc: NativeDocModel): NativeDocStats {
        if (!loaded) {
            val words = doc.paragraphs.sumOf { p ->
                p.text.trim().takeIf { it.isNotEmpty() }?.split(Regex("\\s+"))?.size ?: 0
            }
            val chars = doc.paragraphs.sumOf { it.text.length }
            return NativeDocStats(doc.paragraphs.size, words, chars)
        }
        return try {
            val obj = JSONObject(nativeComputeStats(serializeDoc(doc)))
            NativeDocStats(
                paragraphs = obj.optInt("paragraphs", doc.paragraphs.size),
                words = obj.optInt("words", 0),
                chars = obj.optInt("chars", 0)
            )
        } catch (_: Exception) {
            NativeDocStats(doc.paragraphs.size, 0, 0)
        }
    }

    private fun serializeDoc(doc: NativeDocModel): String {
        val root = JSONObject()
        root.put("title", doc.title)
        val arr = JSONArray()
        doc.paragraphs.forEach { p ->
            val po = JSONObject()
            po.put("id", p.id)
            po.put("style", p.style)
            po.put("text", p.text)
            po.put("bold", p.bold)
            po.put("italic", p.italic)
            arr.put(po)
        }
        root.put("paragraphs", arr)
        return root.toString()
    }
}
