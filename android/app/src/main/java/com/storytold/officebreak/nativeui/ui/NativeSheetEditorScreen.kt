package com.storytold.officebreak.nativeui.ui

import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Save
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.rust.NativeRustBridge
import com.storytold.officebreak.nativeui.rust.NativeSheetModel
import com.storytold.officebreak.nativeui.services.NativeFileService
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

@Composable
fun NativeSheetEditorScreen(
    document: DocumentRecord,
    darkTheme: Boolean,
    onBack: () -> Unit,
    onOpenWebViewFallback: () -> Unit
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val fileService = remember(context) { NativeFileService(context) }
    val engineInfo = remember { NativeRustBridge.getEngineInfo() }

    var sheetName by remember { mutableStateOf("Sheet1") }
    var rows by remember { mutableStateOf(List(16) { List(8) { "" } }) }
    var selectedRow by remember { mutableIntStateOf(0) }
    var selectedCol by remember { mutableIntStateOf(0) }
    var statusText by remember { mutableStateOf("Loading XLSX via Rust JNI...") }
    var isLoading by remember { mutableStateOf(true) }
    var isSaving by remember { mutableStateOf(false) }

    fun localSheetFile(): File {
        val dir = File(context.filesDir, "native_sheets").apply { mkdirs() }
        return File(dir, "${document.id}.xlsx")
    }

    LaunchedEffect(document.id) {
        isLoading = true
        val bytes = withContext(Dispatchers.IO) {
            val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
            if (safUri != null) {
                fileService.readBytes(safUri).getOrElse { ByteArray(0) }
            } else {
                val f = localSheetFile()
                if (f.exists()) f.readBytes() else ByteArray(0)
            }
        }
        val parsed = withContext(Dispatchers.IO) {
            NativeRustBridge.parseXlsx(bytes, document.name)
        }
        sheetName = parsed.sheet.sheetName
        rows = parsed.sheet.rows
        selectedRow = 0
        selectedCol = 0
        statusText = if (parsed.ok) {
            String.format("Rust parsed XLSX in %.2f ms (%s)", parsed.parseMs, engineInfo.arch)
        } else {
            parsed.error ?: "Opened new workbook"
        }
        isLoading = false
    }

    val cellBg = if (darkTheme) Color(0xFF0E1422) else Color(0xFFFFFFFF)
    val cellHeaderBg = if (darkTheme) Color(0xFF162033) else Color(0xFFF1F5F9)
    val cellText = if (darkTheme) Color(0xFFF1F5F9) else Color(0xFF0F172A)
    val cellBorder = if (darkTheme) Color(0xFF26334D) else Color(0xFFCBD5E1)

    val currentCoord = "${colIndexToLetters(selectedCol)}${selectedRow + 1}"
    val currentCellRaw = rows.getOrNull(selectedRow)?.getOrNull(selectedCol).orEmpty()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MoltenTokens.BgObsidian)
            .statusBarsPadding()
            .navigationBarsPadding()
    ) {
        // Top App Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.Surface)
                .padding(horizontal = 8.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            IconButton(onClick = onBack) {
                Icon(Icons.Default.ArrowBack, contentDescription = "Back", tint = MoltenTokens.TextPrimary)
            }
            Column(modifier = Modifier.weight(1f).padding(horizontal = 4.dp)) {
                Text(
                    text = document.name,
                    color = MoltenTokens.TextPrimary,
                    fontWeight = FontWeight.Bold,
                    fontSize = 14.5.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis
                )
                Surface(
                    color = if (engineInfo.loaded) Color(0x3310B981) else Color(0x33F59E0B),
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, if (engineInfo.loaded) Color(0xFF10B981) else Color(0xFFF59E0B))
                ) {
                    Text(
                        text = if (engineInfo.loaded) "NATIVE RUST XLSX • ${engineInfo.arch}" else "FALLBACK MODE",
                        color = if (engineInfo.loaded) Color(0xFF6EE7B7) else Color(0xFFFCD34D),
                        fontSize = 9.5.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                    )
                }
            }
            TextButton(onClick = onOpenWebViewFallback) {
                Icon(Icons.Default.Language, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text("WebView", fontSize = 12.sp)
            }
            Button(
                enabled = !isSaving && !isLoading,
                onClick = {
                    scope.launch {
                        isSaving = true
                        val t0 = System.nanoTime()
                        val bytes = withContext(Dispatchers.IO) {
                            NativeRustBridge.buildXlsx(NativeSheetModel(document.name, sheetName, rows))
                        }
                        if (bytes.isEmpty()) {
                            statusText = "Save failed: Rust returned 0 bytes"
                        } else {
                            val saveResult = withContext(Dispatchers.IO) {
                                val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
                                if (safUri != null) {
                                    fileService.writeBytesAtomic(safUri, bytes)
                                } else {
                                    runCatching { localSheetFile().writeBytes(bytes) }
                                }
                            }
                            val elapsedMs = (System.nanoTime() - t0) / 1_000_000.0
                            statusText = if (saveResult.isSuccess) {
                                String.format("Saved %.1f KB XLSX in %.2f ms", bytes.size / 1024.0, elapsedMs)
                            } else {
                                "Save error: ${saveResult.exceptionOrNull()?.message ?: "unknown"}"
                            }
                        }
                        isSaving = false
                    }
                },
                shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.EclipseGreen)
            ) {
                Icon(Icons.Default.Save, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text(if (isSaving) "..." else "Save", fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            }
        }

        // Formula Bar + Row/Col Controls
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            Surface(
                color = MoltenTokens.Surface,
                shape = RoundedCornerShape(6.dp),
                border = BorderStroke(1.dp, MoltenTokens.Border)
            ) {
                Text(
                    text = currentCoord,
                    color = MoltenTokens.EclipseGreen,
                    fontWeight = FontWeight.Bold,
                    fontSize = 12.5.sp,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)
                )
            }
            OutlinedTextField(
                value = currentCellRaw,
                onValueChange = { updated ->
                    rows = rows.mapIndexed { rIdx, row ->
                        if (rIdx == selectedRow) {
                            row.mapIndexed { cIdx, v -> if (cIdx == selectedCol) updated else v }
                        } else row
                    }
                },
                placeholder = { Text("Value or =SUM(A1:A5)", fontSize = 12.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            OutlinedButton(
                onClick = {
                    val colCount = rows.firstOrNull()?.size ?: 8
                    rows = rows + listOf(List(colCount) { "" })
                },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Add, contentDescription = "Add Row", modifier = Modifier.size(14.dp))
                Text("Row", fontSize = 11.sp)
            }
        }

        // 2D Scrollable Spreadsheet Grid
        if (isLoading) {
            Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = MoltenTokens.EclipseGreen)
            }
        } else {
            val hScroll = rememberScrollState()
            val vScroll = rememberScrollState()
            val colCount = rows.firstOrNull()?.size ?: 8

            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(vScroll)
                    .horizontalScroll(hScroll)
            ) {
                // Column Header Row
                Row {
                    Box(
                        modifier = Modifier
                            .width(42.dp)
                            .height(32.dp)
                            .background(cellHeaderBg)
                            .border(0.5.dp, cellBorder),
                        contentAlignment = Alignment.Center
                    ) {
                        Text("#", color = MoltenTokens.TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold)
                    }
                    for (c in 0 until colCount) {
                        Box(
                            modifier = Modifier
                                .width(104.dp)
                                .height(32.dp)
                                .background(if (c == selectedCol) Color(0x3310B981) else cellHeaderBg)
                                .border(0.5.dp, cellBorder),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = colIndexToLetters(c),
                                color = if (c == selectedCol) MoltenTokens.EclipseGreen else MoltenTokens.TextMuted,
                                fontSize = 11.5.sp,
                                fontWeight = FontWeight.Bold
                            )
                        }
                    }
                }

                // Data Rows
                rows.forEachIndexed { rIdx, row ->
                    Row {
                        Box(
                            modifier = Modifier
                                .width(42.dp)
                                .height(36.dp)
                                .background(if (rIdx == selectedRow) Color(0x3310B981) else cellHeaderBg)
                                .border(0.5.dp, cellBorder),
                            contentAlignment = Alignment.Center
                        ) {
                            Text(
                                text = "${rIdx + 1}",
                                color = if (rIdx == selectedRow) MoltenTokens.EclipseGreen else MoltenTokens.TextMuted,
                                fontSize = 11.sp,
                                fontWeight = FontWeight.SemiBold
                            )
                        }
                        row.forEachIndexed { cIdx, rawVal ->
                            val isSel = rIdx == selectedRow && cIdx == selectedCol
                            val display = evaluateCellFormula(rawVal, rows)
                            Box(
                                modifier = Modifier
                                    .width(104.dp)
                                    .height(36.dp)
                                    .background(if (isSel) Color(0x2810B981) else cellBg)
                                    .border(if (isSel) 1.5.dp else 0.5.dp, if (isSel) MoltenTokens.EclipseGreen else cellBorder)
                                    .clickable {
                                        selectedRow = rIdx
                                        selectedCol = cIdx
                                    }
                                    .padding(horizontal = 6.dp),
                                contentAlignment = Alignment.CenterStart
                            ) {
                                Text(
                                    text = display,
                                    color = cellText,
                                    fontSize = 12.5.sp,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }
            }
        }

        // Bottom Telemetry Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.Surface)
                .padding(horizontal = 14.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "$sheetName • ${rows.size}×${rows.firstOrNull()?.size ?: 0}",
                color = MoltenTokens.TextMuted,
                fontSize = 11.5.sp
            )
            Text(
                text = statusText,
                color = Color(0xFF6EE7B7),
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}

private fun colIndexToLetters(index: Int): String {
    var idx = index
    val sb = StringBuilder()
    while (true) {
        sb.append(('A'.code + (idx % 26)).toChar())
        if (idx < 26) break
        idx = idx / 26 - 1
    }
    return sb.reverse().toString()
}

private fun evaluateCellFormula(raw: String, rows: List<List<String>>): String {
    if (!raw.startsWith("=")) return raw
    val expr = raw.substring(1).trim().uppercase()
    val rangeMatch = Regex("^(SUM|AVERAGE|MIN|MAX|COUNT)\\(([A-Z]+\\d+):([A-Z]+\\d+)\\)$").matchEntire(expr)
        ?: return raw
    val fn = rangeMatch.groupValues[1]
    val start = parseRef(rangeMatch.groupValues[2]) ?: return raw
    val end = parseRef(rangeMatch.groupValues[3]) ?: return raw
    val nums = mutableListOf<Double>()
    for (r in minOf(start.first, end.first)..maxOf(start.first, end.first)) {
        for (c in minOf(start.second, end.second)..maxOf(start.second, end.second)) {
            val v = rows.getOrNull(r)?.getOrNull(c)?.trim()?.toDoubleOrNull()
            if (v != null) nums.add(v)
        }
    }
    val res = when (fn) {
        "SUM" -> nums.sum()
        "AVERAGE" -> if (nums.isEmpty()) 0.0 else nums.average()
        "MIN" -> nums.minOrNull() ?: 0.0
        "MAX" -> nums.maxOrNull() ?: 0.0
        "COUNT" -> nums.size.toDouble()
        else -> return raw
    }
    return if (res == res.toLong().toDouble()) res.toLong().toString() else String.format("%.2f", res)
}

private fun parseRef(ref: String): Pair<Int, Int>? {
    val m = Regex("^([A-Z]+)(\\d+)$").matchEntire(ref) ?: return null
    val colStr = m.groupValues[1]
    val rowNum = m.groupValues[2].toIntOrNull() ?: return null
    if (rowNum <= 0) return null
    var col = 0
    for (ch in colStr) col = col * 26 + (ch - 'A' + 1)
    return (rowNum - 1) to (col - 1)
}
