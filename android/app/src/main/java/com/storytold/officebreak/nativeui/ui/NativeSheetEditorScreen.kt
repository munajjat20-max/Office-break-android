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
import androidx.compose.material.icons.filled.Terminal
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Redo
import androidx.compose.material.icons.filled.Save
import androidx.compose.material.icons.filled.Undo
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.rust.GridSnapshot
import com.storytold.officebreak.nativeui.rust.NativeRustBridge
import com.storytold.officebreak.nativeui.services.NativeFileService
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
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

    var snapshot by remember {
        mutableStateOf(GridSnapshot(true, "gridcraft-0.19.1", 0.0, listOf("Sheet1"), 0, 24, 10, false, false, emptyMap()))
    }
    var selectedRow by remember { mutableIntStateOf(0) }
    var selectedCol by remember { mutableIntStateOf(0) }
    var formulaInput by remember { mutableStateOf("") }
    var statusText by remember { mutableStateOf("Loading GridCraft 0.19.1...") }
    var isLoading by remember { mutableStateOf(true) }
    var isSaving by remember { mutableStateOf(false) }
    var showPalette by remember { mutableStateOf(false) }
    val allCommands = remember { NativeRustBridge.gcListCommands() }

    fun localSheetFile(): File {
        val dir = File(context.filesDir, "native_sheets").apply { mkdirs() }
        return File(dir, "${document.id}.xlsx")
    }

    fun syncFormulaFromSelection(snap: GridSnapshot, r: Int, c: Int) {
        formulaInput = snap.cells[r to c]?.edit.orEmpty()
    }

    fun runGridCommand(cmd: String, params: JSONObject = JSONObject(), label: String = cmd) {
        scope.launch {
            val res = withContext(Dispatchers.IO) {
                NativeRustBridge.gcExecute(cmd, params)
            }
            snapshot = res
            syncFormulaFromSelection(res, selectedRow, selectedCol)
            statusText = if (res.ok) {
                String.format("%s (%.2f ms)", label, res.parseMs)
            } else {
                res.error ?: "$label failed"
            }
        }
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
        val opened = withContext(Dispatchers.IO) {
            NativeRustBridge.gcOpen(document.name, bytes)
        }
        snapshot = opened
        selectedRow = 0
        selectedCol = 0
        syncFormulaFromSelection(opened, 0, 0)
        statusText = if (opened.ok) {
            String.format("GridCraft 0.19.1 opened in %.2f ms", opened.parseMs)
        } else {
            opened.error ?: "Opened new workbook"
        }
        isLoading = false
    }

    val cellBg = if (darkTheme) Color(0xFF0E1422) else Color(0xFFFFFFFF)
    val cellHeaderBg = if (darkTheme) Color(0xFF162033) else Color(0xFFF1F5F9)
    val cellText = if (darkTheme) Color(0xFFF1F5F9) else Color(0xFF0F172A)
    val cellBorder = if (darkTheme) Color(0xFF26334D) else Color(0xFFCBD5E1)

    val currentCoord = "${colIndexToLetters(selectedCol)}${selectedRow + 1}"
    val selectedCell = snapshot.cells[selectedRow to selectedCol]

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
                    color = Color(0x3310B981),
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, Color(0xFF10B981))
                ) {
                    Text(
                        text = "GRIDCRAFT 0.19.1",
                        color = Color(0xFF6EE7B7),
                        fontSize = 9.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false,
                        modifier = Modifier.padding(horizontal = 7.dp, vertical = 1.dp)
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
                            NativeRustBridge.gcSave(document.name)
                        }
                        if (bytes.isEmpty()) {
                            statusText = "Save failed: GridCraft returned 0 bytes"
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

        // Formatting & Command Toolbar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 10.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            OutlinedButton(
                onClick = { showPalette = true },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Terminal, contentDescription = "Commands", modifier = Modifier.size(15.dp))
                Spacer(Modifier.width(4.dp))
                Text("All", fontSize = 12.sp)
            }
            OutlinedButton(
                enabled = snapshot.canUndo,
                onClick = { runGridCommand("edit.undo", JSONObject(), "Undo") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Undo, contentDescription = "Undo", modifier = Modifier.size(15.dp))
            }
            OutlinedButton(
                enabled = snapshot.canRedo,
                onClick = { runGridCommand("edit.redo", JSONObject(), "Redo") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Redo, contentDescription = "Redo", modifier = Modifier.size(15.dp))
            }
            FilterChip(
                selected = selectedCell?.bold == true,
                onClick = {
                    val next = !(selectedCell?.bold ?: false)
                    runGridCommand("home.bold", JSONObject().put("range", currentCoord).put("on", next), "Bold")
                },
                label = { Text("B", fontWeight = FontWeight.ExtraBold) }
            )
            FilterChip(
                selected = selectedCell?.italic == true,
                onClick = {
                    val next = !(selectedCell?.italic ?: false)
                    runGridCommand("home.italic", JSONObject().put("range", currentCoord).put("on", next), "Italic")
                },
                label = { Text("I", fontStyle = FontStyle.Italic, fontWeight = FontWeight.Bold) }
            )
            OutlinedButton(
                onClick = {
                    runGridCommand("cell.set", JSONObject().put("cell", currentCoord).put("input", ""), "Clear $currentCoord")
                },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Text("Clear", fontSize = 11.5.sp)
            }
        }

        // Formula Bar (500+ real GridCraft Excel formulas!)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .padding(horizontal = 10.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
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
                value = formulaInput,
                onValueChange = { formulaInput = it },
                placeholder = { Text("Value or any Excel =FORMULA()", fontSize = 12.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            Button(
                onClick = {
                    runGridCommand(
                        "cell.set",
                        JSONObject().put("cell", currentCoord).put("input", formulaInput),
                        "Set $currentCoord"
                    )
                },
                shape = RoundedCornerShape(6.dp),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 10.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.EclipseGreen)
            ) {
                Icon(Icons.Default.Check, contentDescription = "Apply", modifier = Modifier.size(18.dp))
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
                    for (c in 0 until snapshot.colCount) {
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
                for (rIdx in 0 until snapshot.rowCount) {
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
                        for (cIdx in 0 until snapshot.colCount) {
                            val isSel = rIdx == selectedRow && cIdx == selectedCol
                            val cellData = snapshot.cells[rIdx to cIdx]
                            Box(
                                modifier = Modifier
                                    .width(104.dp)
                                    .height(36.dp)
                                    .background(if (isSel) Color(0x2810B981) else cellBg)
                                    .border(if (isSel) 1.5.dp else 0.5.dp, if (isSel) MoltenTokens.EclipseGreen else cellBorder)
                                    .clickable {
                                        selectedRow = rIdx
                                        selectedCol = cIdx
                                        formulaInput = cellData?.edit.orEmpty()
                                    }
                                    .padding(horizontal = 6.dp),
                                contentAlignment = Alignment.CenterStart
                            ) {
                                Text(
                                    text = cellData?.display.orEmpty(),
                                    color = cellText,
                                    fontSize = 12.5.sp,
                                    fontWeight = if (cellData?.bold == true) FontWeight.Bold else FontWeight.Normal,
                                    fontStyle = if (cellData?.italic == true) FontStyle.Italic else FontStyle.Normal,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis
                                )
                            }
                        }
                    }
                }
            }
        }

        // Multi-Sheet Tabs + Telemetry Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 10.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            snapshot.sheetNames.forEachIndexed { idx, sName ->
                val active = idx == snapshot.activeSheet
                FilterChip(
                    selected = active,
                    onClick = {
                        runGridCommand("sheet.activate", JSONObject().put("sheet", sName), "Sheet: $sName")
                    },
                    label = { Text(sName, fontSize = 11.5.sp) }
                )
            }
            OutlinedButton(
                onClick = { runGridCommand("sheet.add", JSONObject(), "Added sheet") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 2.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Add, contentDescription = "Add Sheet", modifier = Modifier.size(14.dp))
            }
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.Surface)
                .padding(horizontal = 14.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "${snapshot.cells.size} cells • ${snapshot.rowCount}×${snapshot.colCount}",
                color = MoltenTokens.TextMuted,
                fontSize = 11.sp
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

    if (showPalette) {
        CommandPaletteDialog(
            title = "GridCraft Commands",
            accentColor = MoltenTokens.EclipseGreen,
            commands = allCommands,
            onDismiss = { showPalette = false },
            onRunCommand = { id, params, label -> runGridCommand(id, params, label) }
        )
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
