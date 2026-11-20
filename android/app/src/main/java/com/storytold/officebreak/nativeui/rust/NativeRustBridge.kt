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

data class GridCellData(
    val row: Int,
    val col: Int,
    val display: String,
    val edit: String,
    val bold: Boolean = false,
    val italic: Boolean = false
)

data class GridSnapshot(
    val ok: Boolean,
    val engine: String,
    val parseMs: Double,
    val sheetNames: List<String>,
    val activeSheet: Int,
    val rowCount: Int,
    val colCount: Int,
    val canUndo: Boolean,
    val canRedo: Boolean,
    val cells: Map<Pair<Int, Int>, GridCellData>,
    val error: String? = null
)

data class NativeSlide(
    val id: String,
    val title: String,
    val body: String
)

data class NativeDeckModel(
    val title: String,
    val slides: List<NativeSlide>
)

data class NativePptxParseResult(
    val ok: Boolean,
    val parseMs: Double,
    val deck: NativeDeckModel,
    val slideCount: Int,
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
    private external fun nativeGcOpen(name: String, bytes: ByteArray): String

    @JvmStatic
    private external fun nativeGcExecute(cmd: String, paramsJson: String): String

    @JvmStatic
    private external fun nativeGcSave(name: String): ByteArray

    @JvmStatic
    private external fun nativeParseDocx(bytes: ByteArray): String

    @JvmStatic
    private external fun nativeBuildDocx(docJson: String): ByteArray

    @JvmStatic
    private external fun nativeComputeStats(docJson: String): String

    @JvmStatic
    private external fun nativeParsePptx(bytes: ByteArray): String

    @JvmStatic
    private external fun nativeBuildPptx(deckJson: String): ByteArray

    fun isLoaded(): Boolean = loaded

    fun getEngineInfo(): NativeEngineInfo {
        if (!loaded) {
            return NativeEngineInfo(false, "unavailable", "2.6.6", "kotlin-fallback", "none", initError)
        }
        return try {
            val obj = JSONObject(nativeGetEngineInfo())
            NativeEngineInfo(
                loaded = true,
                engine = obj.optString("engine", "officebreak_native"),
                version = obj.optString("version", "2.6.6"),
                backend = obj.optString("backend", "gridcraft-0.19.1+ooxml"),
                arch = obj.optString("arch", "unknown")
            )
        } catch (e: Exception) {
            NativeEngineInfo(false, "error", "2.6.6", "error", "unknown", e.message)
        }
    }

    fun gcOpen(name: String, bytes: ByteArray): GridSnapshot {
        if (!loaded) {
            return GridSnapshot(false, "unavailable", 0.0, listOf("Sheet1"), 0, 24, 10, false, false, emptyMap(), "Rust library not loaded")
        }
        return parseGridSnapshot(nativeGcOpen(name, bytes))
    }

    fun gcExecute(cmd: String, params: JSONObject = JSONObject()): GridSnapshot {
        if (!loaded) {
            return GridSnapshot(false, "unavailable", 0.0, listOf("Sheet1"), 0, 24, 10, false, false, emptyMap(), "Rust library not loaded")
        }
        return parseGridSnapshot(nativeGcExecute(cmd, params.toString()))
    }

    fun gcSave(name: String): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            nativeGcSave(name)
        } catch (_: Exception) {
            ByteArray(0)
        }
    }

    private fun parseGridSnapshot(rawJson: String): GridSnapshot {
        return try {
            val root = JSONObject(rawJson)
            val ok = root.optBoolean("ok", false)
            val engine = root.optString("engine", "gridcraft-0.19.1")
            val parseMs = root.optDouble("parse_ms", 0.0)
            val err = root.optString("error", "").takeIf { it.isNotBlank() }

            val namesArr = root.optJSONArray("sheet_names")
            val sheetNames = mutableListOf<String>()
            if (namesArr != null) {
                for (i in 0 until namesArr.length()) {
                    sheetNames.add(namesArr.optString(i, "Sheet${i + 1}"))
                }
            }
            if (sheetNames.isEmpty()) sheetNames.add("Sheet1")

            val activeSheet = root.optInt("active_sheet", 0)
            val rowCount = root.optInt("row_count", 24).coerceAtLeast(16)
            val colCount = root.optInt("col_count", 10).coerceAtLeast(8)
            val canUndo = root.optBoolean("can_undo", false)
            val canRedo = root.optBoolean("can_redo", false)

            val cellsMap = mutableMapOf<Pair<Int, Int>, GridCellData>()
            val cellsArr = root.optJSONArray("cells")
            if (cellsArr != null) {
                for (i in 0 until cellsArr.length()) {
                    val c = cellsArr.optJSONObject(i) ?: continue
                    val rIdx = c.optInt("r", -1)
                    val cIdx = c.optInt("c", -1)
                    if (rIdx >= 0 && cIdx >= 0) {
                        cellsMap[rIdx to cIdx] = GridCellData(
                            row = rIdx,
                            col = cIdx,
                            display = c.optString("display", ""),
                            edit = c.optString("edit", ""),
                            bold = c.optBoolean("bold", false),
                            italic = c.optBoolean("italic", false)
                        )
                    }
                }
            }

            GridSnapshot(ok, engine, parseMs, sheetNames, activeSheet, rowCount, colCount, canUndo, canRedo, cellsMap, err)
        } catch (e: Exception) {
            GridSnapshot(false, "gridcraft-0.19.1", 0.0, listOf("Sheet1"), 0, 24, 10, false, false, emptyMap(), e.message)
        }
    }

    fun parseDocx(bytes: ByteArray, fallbackTitle: String = "Document.docx"): NativeParseResult {
        if (!loaded) {
            val fallbackDoc = NativeDocModel(fallbackTitle, listOf(NativeParagraph("p_0", "Body", "")))
            return NativeParseResult(false, 0.0, fallbackDoc, NativeDocStats(1, 0, 0), "Rust native library not loaded")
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
            if (paras.isEmpty()) paras.add(NativeParagraph("p_0", "Body", ""))
            val statsObj = root.optJSONObject("stats")
            val stats = NativeDocStats(
                paragraphs = statsObj?.optInt("paragraphs", paras.size) ?: paras.size,
                words = statsObj?.optInt("words", 0) ?: 0,
                chars = statsObj?.optInt("chars", 0) ?: 0
            )
            NativeParseResult(ok, parseMs, NativeDocModel(fallbackTitle, paras), stats, err)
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

    fun parsePptx(bytes: ByteArray, fallbackTitle: String = "Presentation.pptx"): NativePptxParseResult {
        val fallbackSlides = listOf(NativeSlide("s_1", "Slide 1", "• First point\n• Second point"))
        if (!loaded) {
            return NativePptxParseResult(false, 0.0, NativeDeckModel(fallbackTitle, fallbackSlides), 1, "Rust native library not loaded")
        }
        return try {
            val root = JSONObject(nativeParsePptx(bytes))
            val ok = root.optBoolean("ok", false)
            val parseMs = root.optDouble("parse_ms", 0.0)
            val err = root.optString("error", "").takeIf { it.isNotBlank() }
            val deckObj = root.optJSONObject("deck")
            val slidesArr = deckObj?.optJSONArray("slides")
            val slides = mutableListOf<NativeSlide>()
            if (slidesArr != null) {
                for (i in 0 until slidesArr.length()) {
                    val s = slidesArr.optJSONObject(i) ?: continue
                    slides.add(
                        NativeSlide(
                            id = s.optString("id", "s_${i + 1}"),
                            title = s.optString("title", "Slide ${i + 1}"),
                            body = s.optString("body", "")
                        )
                    )
                }
            }
            val finalSlides = if (slides.isEmpty()) fallbackSlides else slides
            NativePptxParseResult(ok, parseMs, NativeDeckModel(fallbackTitle, finalSlides), finalSlides.size, err)
        } catch (e: Exception) {
            NativePptxParseResult(false, 0.0, NativeDeckModel(fallbackTitle, fallbackSlides), 1, e.message)
        }
    }

    fun buildPptx(deck: NativeDeckModel): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            val root = JSONObject()
            root.put("title", deck.title)
            val arr = JSONArray()
            deck.slides.forEach { s ->
                val obj = JSONObject()
                obj.put("id", s.id)
                obj.put("title", s.title)
                obj.put("body", s.body)
                arr.put(obj)
            }
            root.put("slides", arr)
            nativeBuildPptx(root.toString())
        } catch (_: Exception) {
            ByteArray(0)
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
