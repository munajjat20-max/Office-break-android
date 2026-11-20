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

data class WordSnapshot(
    val ok: Boolean,
    val engine: String,
    val parseMs: Double,
    val pageCount: Int,
    val wordCount: Int,
    val charCount: Int,
    val canUndo: Boolean,
    val canRedo: Boolean,
    val plainText: String,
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
    private external fun nativeWcOpen(name: String, bytes: ByteArray): String

    @JvmStatic
    private external fun nativeWcExecute(cmd: String, paramsJson: String): String

    @JvmStatic
    private external fun nativeWcRenderPagePng(pageIndex: Int, scale: Float, darkMode: Boolean): ByteArray

    @JvmStatic
    private external fun nativeWcSave(name: String): ByteArray

    @JvmStatic
    private external fun nativeGcOpen(name: String, bytes: ByteArray): String

    @JvmStatic
    private external fun nativeGcExecute(cmd: String, paramsJson: String): String

    @JvmStatic
    private external fun nativeGcSave(name: String): ByteArray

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
                backend = obj.optString("backend", "wordcraft-0.18.1+gridcraft-0.19.1"),
                arch = obj.optString("arch", "unknown")
            )
        } catch (e: Exception) {
            NativeEngineInfo(false, "error", "2.6.6", "error", "unknown", e.message)
        }
    }

    fun wcOpen(name: String, bytes: ByteArray): WordSnapshot {
        if (!loaded) {
            return WordSnapshot(false, "unavailable", 0.0, 1, 0, 0, false, false, "", "Rust library not loaded")
        }
        return parseWordSnapshot(nativeWcOpen(name, bytes))
    }

    fun wcExecute(cmd: String, params: JSONObject = JSONObject()): WordSnapshot {
        if (!loaded) {
            return WordSnapshot(false, "unavailable", 0.0, 1, 0, 0, false, false, "", "Rust library not loaded")
        }
        return parseWordSnapshot(nativeWcExecute(cmd, params.toString()))
    }

    fun wcRenderPagePng(pageIndex: Int, scale: Float = 1.5f, darkMode: Boolean = false): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            nativeWcRenderPagePng(pageIndex, scale, darkMode)
        } catch (_: Exception) {
            ByteArray(0)
        }
    }

    fun wcSave(name: String): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            nativeWcSave(name)
        } catch (_: Exception) {
            ByteArray(0)
        }
    }

    private fun parseWordSnapshot(rawJson: String): WordSnapshot {
        return try {
            val root = JSONObject(rawJson)
            WordSnapshot(
                ok = root.optBoolean("ok", false),
                engine = root.optString("engine", "wordcraft-0.18.1"),
                parseMs = root.optDouble("parse_ms", 0.0),
                pageCount = root.optInt("page_count", 1).coerceAtLeast(1),
                wordCount = root.optInt("word_count", 0),
                charCount = root.optInt("char_count", 0),
                canUndo = root.optBoolean("can_undo", false),
                canRedo = root.optBoolean("can_redo", false),
                plainText = root.optString("plain_text", ""),
                error = root.optString("error", "").takeIf { it.isNotBlank() }
            )
        } catch (e: Exception) {
            WordSnapshot(false, "wordcraft-0.18.1", 0.0, 1, 0, 0, false, false, "", e.message)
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
}
