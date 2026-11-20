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

data class NativeCommandItem(
    val id: String,
    val label: String,
    val params: String = ""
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

data class DeckSnapshot(
    val ok: Boolean,
    val engine: String,
    val parseMs: Double,
    val slideCount: Int,
    val activeSlide: Int,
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
    private external fun nativeWcListCommands(): String

    @JvmStatic
    private external fun nativeGcListCommands(): String

    @JvmStatic
    private external fun nativeDcListCommands(): String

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
    private external fun nativeDcOpen(name: String, bytes: ByteArray): String

    @JvmStatic
    private external fun nativeDcExecute(cmd: String, paramsJson: String): String

    @JvmStatic
    private external fun nativeDcRenderSlidePng(slideIndex: Int, targetWidth: Float): ByteArray

    @JvmStatic
    private external fun nativeDcSave(name: String): ByteArray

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
                backend = obj.optString("backend", "wordcraft+gridcraft+deckcraft"),
                arch = obj.optString("arch", "unknown")
            )
        } catch (e: Exception) {
            NativeEngineInfo(false, "error", "2.6.6", "error", "unknown", e.message)
        }
    }

    fun wcListCommands(): List<NativeCommandItem> =
        if (!loaded) emptyList() else parseCommandList(nativeWcListCommands())

    fun gcListCommands(): List<NativeCommandItem> =
        if (!loaded) emptyList() else parseCommandList(nativeGcListCommands())

    fun dcListCommands(): List<NativeCommandItem> =
        if (!loaded) emptyList() else parseCommandList(nativeDcListCommands())

    private fun parseCommandList(rawJson: String): List<NativeCommandItem> {
        return try {
            val arr = JSONArray(rawJson)
            val out = ArrayList<NativeCommandItem>(arr.length())
            for (i in 0 until arr.length()) {
                val obj = arr.optJSONObject(i) ?: continue
                val id = obj.optString("id", "")
                if (id.isNotBlank()) {
                    out.add(
                        NativeCommandItem(
                            id = id,
                            label = obj.optString("label", id),
                            params = obj.optString("params", "")
                        )
                    )
                }
            }
            out
        } catch (_: Exception) {
            emptyList()
        }
    }

    // --- WordCraft ---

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

    // --- GridCraft ---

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

    // --- DeckCraft ---

    fun dcOpen(name: String, bytes: ByteArray): DeckSnapshot {
        if (!loaded) {
            return DeckSnapshot(false, "unavailable", 0.0, 1, 0, "Rust library not loaded")
        }
        return parseDeckSnapshot(nativeDcOpen(name, bytes))
    }

    fun dcExecute(cmd: String, params: JSONObject = JSONObject()): DeckSnapshot {
        if (!loaded) {
            return DeckSnapshot(false, "unavailable", 0.0, 1, 0, "Rust library not loaded")
        }
        return parseDeckSnapshot(nativeDcExecute(cmd, params.toString()))
    }

    fun dcRenderSlidePng(slideIndex: Int, targetWidth: Float = 1280f): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            nativeDcRenderSlidePng(slideIndex, targetWidth)
        } catch (_: Exception) {
            ByteArray(0)
        }
    }

    fun dcSave(name: String): ByteArray {
        if (!loaded) return ByteArray(0)
        return try {
            nativeDcSave(name)
        } catch (_: Exception) {
            ByteArray(0)
        }
    }

    private fun parseDeckSnapshot(rawJson: String): DeckSnapshot {
        return try {
            val root = JSONObject(rawJson)
            DeckSnapshot(
                ok = root.optBoolean("ok", false),
                engine = root.optString("engine", "deckcraft-0.18.1"),
                parseMs = root.optDouble("parse_ms", 0.0),
                slideCount = root.optInt("slide_count", 1).coerceAtLeast(1),
                activeSlide = root.optInt("active_slide", 0).coerceAtLeast(0),
                error = root.optString("error", "").takeIf { it.isNotBlank() }
            )
        } catch (e: Exception) {
            DeckSnapshot(false, "deckcraft-0.18.1", 0.0, 1, 0, e.message)
        }
    }
}
