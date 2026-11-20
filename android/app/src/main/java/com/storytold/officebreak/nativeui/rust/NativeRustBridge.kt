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

data class NativeSheetModel(
    val title: String,
    val sheetName: String = "Sheet1",
    val rows: List<List<String>>
)

data class NativeSheetStats(
    val rowCount: Int = 0,
    val colCount: Int = 0,
    val nonEmptyCells: Int = 0
)

data class NativeXlsxParseResult(
    val ok: Boolean,
    val parseMs: Double,
    val sheet: NativeSheetModel,
    val stats: NativeSheetStats,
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
    private external fun nativeParseDocx(bytes: ByteArray): String

    @JvmStatic
    private external fun nativeBuildDocx(docJson: String): ByteArray

    @JvmStatic
    private external fun nativeComputeStats(docJson: String): String

    @JvmStatic
    private external fun nativeParseXlsx(bytes: ByteArray): String

    @JvmStatic
    private external fun nativeBuildXlsx(sheetJson: String): ByteArray

    @JvmStatic
    private external fun nativeParsePptx(bytes: ByteArray): String

    @JvmStatic
    private external fun nativeBuildPptx(deckJson: String): ByteArray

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
                backend = obj.optString("backend", "rust-ooxml-suite"),
                arch = obj.optString("arch", "unknown")
            )
        } catch (e: Exception) {
            NativeEngineInfo(false, "error", "2.6.6", "error", "unknown", e.message)
        }
    }

    fun parseDocx(bytes: ByteArray, fallbackTitle: String = "Document.docx"): NativeParseResult {
        if (!loaded) {
            val fallbackDoc = NativeDocModel(fallbackTitle, listOf(NativeParagraph("p_0", "Body", "")))
            return NativeParseResult(false, 0.0, fallbackDoc, NativeDocStats(1, 0, 0), "Rust native library not loaded: ${initError ?: "unknown"}")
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

    fun parseXlsx(bytes: ByteArray, fallbackTitle: String = "Spreadsheet.xlsx"): NativeXlsxParseResult {
        val emptyGrid = List(16) { List(8) { "" } }
        if (!loaded) {
            return NativeXlsxParseResult(
                false, 0.0, NativeSheetModel(fallbackTitle, "Sheet1", emptyGrid),
                NativeSheetStats(16, 8, 0), "Rust native library not loaded"
            )
        }
        return try {
            val root = JSONObject(nativeParseXlsx(bytes))
            val ok = root.optBoolean("ok", false)
            val parseMs = root.optDouble("parse_ms", 0.0)
            val err = root.optString("error", "").takeIf { it.isNotBlank() }
            val sheetObj = root.optJSONObject("sheet")
            val sheetName = sheetObj?.optString("sheet_name", "Sheet1") ?: "Sheet1"
            val rowsArr = sheetObj?.optJSONArray("rows")
            val parsedRows = mutableListOf<List<String>>()
            if (rowsArr != null) {
                for (r in 0 until rowsArr.length()) {
                    val rowArr = rowsArr.optJSONArray(r) ?: continue
                    val rowList = mutableListOf<String>()
                    for (c in 0 until rowArr.length()) {
                        rowList.add(rowArr.optString(c, ""))
                    }
                    parsedRows.add(rowList)
                }
            }
            val finalRows = if (parsedRows.isEmpty()) emptyGrid else parsedRows
            val statsObj = root.optJSONObject("stats")
            val stats = NativeSheetStats(
                rowCount = statsObj?.optInt("row_count", finalRows.size) ?: finalRows.size,
                colCount = statsObj?.optInt("col_count", finalRows.firstOrNull()?.size ?: 0) ?: 0,
                nonEmptyCells = statsObj?.optInt("non_empty_cells", 0) ?: 0
            )
            NativeXlsxParseResult(ok, parseMs, NativeSheetModel(fallbackTitle, sheetName, finalRows), stats, err)
        } catch (e: Exception) {
            NativeXlsxParseResult(false, 0.0, NativeSheetModel(fallbackTitle, "Sheet1", emptyGrid), NativeSheetStats(16, 8, 0), e.message)
        }
    }

    fun buildXlsx(sheet: NativeSheetModel): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            val root = JSONObject()
            root.put("title", sheet.title)
            root.put("sheet_name", sheet.sheetName)
            val rowsArr = JSONArray()
            sheet.rows.forEach { row ->
                val rArr = JSONArray()
                row.forEach { cell -> rArr.put(cell) }
                rowsArr.put(rArr)
            }
            root.put("rows", rowsArr)
            nativeBuildXlsx(root.toString())
        } catch (_: Exception) {
            ByteArray(0)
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
