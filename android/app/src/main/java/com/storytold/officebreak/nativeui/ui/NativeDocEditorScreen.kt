package com.storytold.officebreak.nativeui.ui

import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.Save
import androidx.compose.material.icons.filled.Undo
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.rust.NativeDocModel
import com.storytold.officebreak.nativeui.rust.NativeDocStats
import com.storytold.officebreak.nativeui.rust.NativeParagraph
import com.storytold.officebreak.nativeui.rust.NativeRustBridge
import com.storytold.officebreak.nativeui.services.NativeFileService
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.UUID

@Composable
fun NativeDocEditorScreen(
    document: DocumentRecord,
    darkTheme: Boolean,
    onBack: () -> Unit,
    onOpenWebViewFallback: () -> Unit
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val fileService = remember(context) { NativeFileService(context) }
    val engineInfo = remember { NativeRustBridge.getEngineInfo() }

    var paragraphs by remember { mutableStateOf(listOf(NativeParagraph("p_0", "Body", ""))) }
    var undoStack by remember { mutableStateOf<List<List<NativeParagraph>>>(emptyList()) }
    var activeIndex by remember { mutableIntStateOf(0) }
    var stats by remember { mutableStateOf(NativeDocStats(1, 0, 0)) }
    var statusText by remember { mutableStateOf("Loading via Rust JNI...") }
    var isLoading by remember { mutableStateOf(true) }
    var isSaving by remember { mutableStateOf(false) }

    fun localDocFile(): File {
        val dir = File(context.filesDir, "native_docs").apply { mkdirs() }
        return File(dir, "${document.id}.docx")
    }

    fun pushUndoSnapshot() {
        undoStack = (undoStack + listOf(paragraphs)).takeLast(25)
    }

    fun refreshStats(list: List<NativeParagraph>) {
        stats = NativeRustBridge.computeStats(NativeDocModel(document.name, list))
    }

    LaunchedEffect(document.id) {
        isLoading = true
        val loadedBytes: ByteArray = withContext(Dispatchers.IO) {
            val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
            if (safUri != null) {
                fileService.readBytes(safUri).getOrElse { ByteArray(0) }
            } else {
                val f = localDocFile()
                if (f.exists()) f.readBytes() else ByteArray(0)
            }
        }
        val parsed = withContext(Dispatchers.IO) {
            NativeRustBridge.parseDocx(loadedBytes, document.name)
        }
        paragraphs = parsed.doc.paragraphs
        stats = parsed.stats
        activeIndex = 0
        statusText = if (parsed.ok) {
            String.format("Rust parsed in %.2f ms (%s)", parsed.parseMs, engineInfo.arch)
        } else {
            parsed.error ?: "Opened new document"
        }
        isLoading = false
    }

    val pageBg = if (darkTheme) Color(0xFF0E1422) else Color(0xFFFFFFFF)
    val pageText = if (darkTheme) Color(0xFFF1F5F9) else Color(0xFF0F172A)
    val pageHint = if (darkTheme) Color(0xFF64748B) else Color(0xFF94A3B8)
    val activePara = paragraphs.getOrNull(activeIndex)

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
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    Surface(
                        color = if (engineInfo.loaded) Color(0x3310B981) else Color(0x33F59E0B),
                        shape = RoundedCornerShape(999.dp),
                        border = BorderStroke(
                            1.dp,
                            if (engineInfo.loaded) Color(0xFF10B981) else Color(0xFFF59E0B)
                        )
                    ) {
                        Text(
                            text = if (engineInfo.loaded) "RUST • ${engineInfo.arch}" else "FALLBACK",
                            maxLines = 1,
                            softWrap = false,
                            color = if (engineInfo.loaded) Color(0xFF6EE7B7) else Color(0xFFFCD34D),
                            fontSize = 9.5.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                        )
                    }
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
                            NativeRustBridge.buildDocx(NativeDocModel(document.name, paragraphs))
                        }
                        if (bytes.isEmpty()) {
                            statusText = "Save failed: Rust returned 0 bytes"
                        } else {
                            val saveResult = withContext(Dispatchers.IO) {
                                val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
                                if (safUri != null) {
                                    fileService.writeBytesAtomic(safUri, bytes)
                                } else {
                                    runCatching {
                                        localDocFile().writeBytes(bytes)
                                    }
                                }
                            }
                            val elapsedMs = (System.nanoTime() - t0) / 1_000_000.0
                            statusText = if (saveResult.isSuccess) {
                                String.format("Saved %.1f KB DOCX in %.2f ms", bytes.size / 1024.0, elapsedMs)
                            } else {
                                "Save error: ${saveResult.exceptionOrNull()?.message ?: "unknown"}"
                            }
                        }
                        isSaving = false
                    }
                },
                shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.PrimaryBlue)
            ) {
                Icon(Icons.Default.Save, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text(if (isSaving) "..." else "Save", fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            }
        }

        // Formatting Toolbar (Scrollable for both Phone Portrait & Tablet)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 10.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            FilterChip(
                selected = activePara?.style == "Heading1",
                onClick = {
                    if (activeIndex in paragraphs.indices) {
                        pushUndoSnapshot()
                        paragraphs = paragraphs.toMutableList().also { list ->
                            val cur = list[activeIndex]
                            list[activeIndex] = cur.copy(style = if (cur.style == "Heading1") "Body" else "Heading1")
                        }
                    }
                },
                label = { Text("H1", fontWeight = FontWeight.Bold) }
            )
            FilterChip(
                selected = activePara?.style == "Heading2",
                onClick = {
                    if (activeIndex in paragraphs.indices) {
                        pushUndoSnapshot()
                        paragraphs = paragraphs.toMutableList().also { list ->
                            val cur = list[activeIndex]
                            list[activeIndex] = cur.copy(style = if (cur.style == "Heading2") "Body" else "Heading2")
                        }
                    }
                },
                label = { Text("H2", fontWeight = FontWeight.Bold) }
            )
            FilterChip(
                selected = activePara?.bold == true,
                onClick = {
                    if (activeIndex in paragraphs.indices) {
                        pushUndoSnapshot()
                        paragraphs = paragraphs.toMutableList().also { list ->
                            val cur = list[activeIndex]
                            list[activeIndex] = cur.copy(bold = !cur.bold)
                        }
                    }
                },
                label = { Text("B", fontWeight = FontWeight.ExtraBold) }
            )
            FilterChip(
                selected = activePara?.italic == true,
                onClick = {
                    if (activeIndex in paragraphs.indices) {
                        pushUndoSnapshot()
                        paragraphs = paragraphs.toMutableList().also { list ->
                            val cur = list[activeIndex]
                            list[activeIndex] = cur.copy(italic = !cur.italic)
                        }
                    }
                },
                label = { Text("I", fontStyle = FontStyle.Italic, fontWeight = FontWeight.Bold) }
            )
            OutlinedButton(
                onClick = {
                    pushUndoSnapshot()
                    val insertAt = (activeIndex + 1).coerceIn(0, paragraphs.size)
                    val newPara = NativeParagraph(id = "p_${UUID.randomUUID().toString().take(8)}")
                    paragraphs = paragraphs.toMutableList().also { it.add(insertAt, newPara) }
                    activeIndex = insertAt
                    refreshStats(paragraphs)
                },
                shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
            ) {
                Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(15.dp))
                Spacer(Modifier.width(4.dp))
                Text("Para", fontSize = 12.sp)
            }
            OutlinedButton(
                enabled = undoStack.isNotEmpty(),
                onClick = {
                    if (undoStack.isNotEmpty()) {
                        paragraphs = undoStack.last()
                        undoStack = undoStack.dropLast(1)
                        activeIndex = activeIndex.coerceIn(0, (paragraphs.size - 1).coerceAtLeast(0))
                        refreshStats(paragraphs)
                    }
                },
                shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp)
            ) {
                Icon(Icons.Default.Undo, contentDescription = "Undo", modifier = Modifier.size(15.dp))
            }
        }

        // Document Page Canvas
        if (isLoading) {
            Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = MoltenTokens.PrimaryBlue)
            }
        } else {
            LazyColumn(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .padding(horizontal = 12.dp, vertical = 10.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                itemsIndexed(paragraphs, key = { _, p -> p.id }) { index, para ->
                    val isSelected = index == activeIndex
                    val fontSize = when (para.style) {
                        "Heading1" -> 22.sp
                        "Heading2" -> 18.sp
                        else -> 15.sp
                    }
                    val fontWeight = when {
                        para.style == "Heading1" || para.style == "Heading2" || para.bold -> FontWeight.Bold
                        else -> FontWeight.Normal
                    }
                    Surface(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { activeIndex = index },
                        shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                        color = pageBg,
                        border = BorderStroke(
                            width = if (isSelected) 1.5.dp else 1.dp,
                            color = if (isSelected) MoltenTokens.PrimaryBlue else MoltenTokens.Border
                        )
                    ) {
                        Box(modifier = Modifier.padding(horizontal = 14.dp, vertical = 10.dp)) {
                            if (para.text.isEmpty()) {
                                Text(
                                    text = if (index == 0) "Start typing in Native Rust Doc Editor..." else "Empty paragraph...",
                                    color = pageHint,
                                    fontSize = fontSize
                                )
                            }
                            BasicTextField(
                                value = para.text,
                                onValueChange = { updated ->
                                    activeIndex = index
                                    paragraphs = paragraphs.toMutableList().also { list ->
                                        list[index] = list[index].copy(text = updated)
                                    }
                                    refreshStats(paragraphs)
                                },
                                textStyle = TextStyle(
                                    color = pageText,
                                    fontSize = fontSize,
                                    fontWeight = fontWeight,
                                    fontStyle = if (para.italic) FontStyle.Italic else FontStyle.Normal,
                                    lineHeight = (fontSize.value * 1.4f).sp
                                ),
                                cursorBrush = SolidColor(MoltenTokens.PrimaryBlue),
                                modifier = Modifier.fillMaxWidth()
                            )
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
                text = "${stats.words} words • ${stats.chars} chars • ${stats.paragraphs} paras",
                color = MoltenTokens.TextMuted,
                fontSize = 11.5.sp
            )
            Text(
                text = statusText,
                color = Color(0xFF93C5FD),
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }
}
