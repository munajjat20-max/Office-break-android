package com.storytold.officebreak.nativeui.ui

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material.icons.filled.Terminal
import androidx.compose.material.icons.filled.Backspace
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.PictureAsPdf
import androidx.compose.material.icons.filled.Redo
import androidx.compose.material.icons.filled.Save
import androidx.compose.material.icons.filled.Send
import androidx.compose.material.icons.filled.SubdirectoryArrowLeft
import androidx.compose.material.icons.filled.Undo
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.rust.NativeRustBridge
import com.storytold.officebreak.nativeui.rust.WordSnapshot
import com.storytold.officebreak.nativeui.services.NativeFileService
import com.storytold.officebreak.nativeui.services.NativePlatformServices
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File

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
    val platformServices = remember(context) { NativePlatformServices(context) }

    var snapshot by remember {
        mutableStateOf(WordSnapshot(true, "wordcraft-0.18.1", 0.0, 1, 0, 0, false, false, ""))
    }
    var currentPage by remember { mutableIntStateOf(0) }
    var pageBitmap by remember { mutableStateOf<ImageBitmap?>(null) }
    var composeText by remember { mutableStateOf("") }
    var statusText by remember { mutableStateOf("Loading WordCraft 0.18.1...") }
    var isLoading by remember { mutableStateOf(true) }
    var isSaving by remember { mutableStateOf(false) }
    var showPalette by remember { mutableStateOf(false) }
    val allCommands = remember { NativeRustBridge.wcListCommands() }

    fun localDocFile(): File {
        val dir = File(context.filesDir, "native_docs").apply { mkdirs() }
        return File(dir, "${document.id}.docx")
    }

    suspend fun renderCurrentPage(pageIdx: Int): Double {
        val t0 = System.nanoTime()
        val png = withContext(Dispatchers.IO) {
            NativeRustBridge.wcRenderPagePng(pageIdx, 1.6f, darkTheme)
        }
        val bmp = withContext(Dispatchers.Default) {
            if (png.isNotEmpty()) {
                BitmapFactory.decodeByteArray(png, 0, png.size)?.asImageBitmap()
            } else null
        }
        pageBitmap = bmp
        return (System.nanoTime() - t0) / 1_000_000.0
    }

    fun runWordCommand(cmd: String, params: JSONObject = JSONObject(), label: String = cmd) {
        scope.launch {
            val res = withContext(Dispatchers.IO) {
                NativeRustBridge.wcExecute(cmd, params)
            }
            snapshot = res
            val clampedPage = currentPage.coerceIn(0, (res.pageCount - 1).coerceAtLeast(0))
            currentPage = clampedPage
            val renderMs = renderCurrentPage(clampedPage)
            statusText = if (res.ok) {
                String.format("%s • render %.1f ms", label, renderMs)
            } else {
                res.error ?: "$label failed"
            }
        }
    }

    LaunchedEffect(document.id, darkTheme) {
        isLoading = true
        val bytes = withContext(Dispatchers.IO) {
            val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
            if (safUri != null) {
                fileService.readBytes(safUri).getOrElse { ByteArray(0) }
            } else {
                val f = localDocFile()
                if (f.exists()) f.readBytes() else ByteArray(0)
            }
        }
        val opened = withContext(Dispatchers.IO) {
            NativeRustBridge.wcOpen(document.name, bytes)
        }
        snapshot = opened
        currentPage = 0
        val renderMs = renderCurrentPage(0)
        statusText = if (opened.ok) {
            String.format("Opened %.1f ms • vello %.1f ms", opened.parseMs, renderMs)
        } else {
            opened.error ?: "Opened new document"
        }
        isLoading = false
    }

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
                    color = Color(0x333B82F6),
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, MoltenTokens.PrimaryBlue)
                ) {
                    Text(
                        text = "WORDCRAFT 0.18.1",
                        color = Color(0xFF93C5FD),
                        fontSize = 9.5.sp,
                        fontWeight = FontWeight.Bold,
                        maxLines = 1,
                        softWrap = false,
                        modifier = Modifier.padding(horizontal = 7.dp, vertical = 1.dp)
                    )
                }
            }
            IconButton(
                enabled = !isLoading,
                onClick = {
                    scope.launch {
                        val pdfName = document.name.substringBeforeLast('.') + ".pdf"
                        val pdfBytes = withContext(Dispatchers.IO) {
                            NativeRustBridge.wcSave(pdfName)
                        }
                        if (pdfBytes.isNotEmpty()) {
                            platformServices.shareBytes(pdfName, "application/pdf", pdfBytes)
                            statusText = String.format("Exported %.1f KB PDF", pdfBytes.size / 1024.0)
                        } else {
                            statusText = "PDF export returned 0 bytes"
                        }
                    }
                }
            ) {
                Icon(Icons.Default.PictureAsPdf, contentDescription = "Export PDF", tint = Color(0xFFF87171))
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
                            NativeRustBridge.wcSave(document.name)
                        }
                        if (bytes.isEmpty()) {
                            statusText = "Save failed: WordCraft returned 0 bytes"
                        } else {
                            val saveResult = withContext(Dispatchers.IO) {
                                val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
                                if (safUri != null) {
                                    fileService.writeBytesAtomic(safUri, bytes)
                                } else {
                                    runCatching { localDocFile().writeBytes(bytes) }
                                }
                            }
                            val elapsedMs = (System.nanoTime() - t0) / 1_000_000.0
                            statusText = if (saveResult.isSuccess) {
                                String.format("Saved %.1f KB DOCX in %.1f ms", bytes.size / 1024.0, elapsedMs)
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

        // WordCraft Command Toolbar (422-command engine!)
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 10.dp, vertical = 6.dp),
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
                onClick = { runWordCommand("edit.undo", JSONObject(), "Undo") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Undo, contentDescription = "Undo", modifier = Modifier.size(15.dp))
            }
            OutlinedButton(
                enabled = snapshot.canRedo,
                onClick = { runWordCommand("edit.redo", JSONObject(), "Redo") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Redo, contentDescription = "Redo", modifier = Modifier.size(15.dp))
            }
            OutlinedButton(
                onClick = { runWordCommand("format.bold", JSONObject(), "Bold") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("B", fontWeight = FontWeight.ExtraBold) }
            OutlinedButton(
                onClick = { runWordCommand("format.italic", JSONObject(), "Italic") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("I", fontStyle = FontStyle.Italic, fontWeight = FontWeight.Bold) }
            OutlinedButton(
                onClick = { runWordCommand("format.underline", JSONObject(), "Underline") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("U", fontWeight = FontWeight.Bold) }
            OutlinedButton(
                onClick = { runWordCommand("style.apply", JSONObject().put("name", "Heading 1"), "H1") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("H1", fontWeight = FontWeight.Bold) }
            OutlinedButton(
                onClick = { runWordCommand("style.apply", JSONObject().put("name", "Heading 2"), "H2") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("H2", fontWeight = FontWeight.Bold) }
            OutlinedButton(
                onClick = { runWordCommand("style.apply", JSONObject().put("name", "Normal"), "Body") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("Body", fontSize = 12.sp) }
            OutlinedButton(
                onClick = { runWordCommand("list.bullet", JSONObject(), "Bullet List") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("• List", fontSize = 12.sp) }
            OutlinedButton(
                onClick = { runWordCommand("insert.table", JSONObject().put("rows", 3).put("cols", 3), "Table 3×3") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("Table", fontSize = 12.sp) }
        }

        // Real WYSIWYG vello_cpu Page Viewport
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(Color(0xFF060A14))
        ) {
            if (isLoading) {
                CircularProgressIndicator(
                    color = MoltenTokens.PrimaryBlue,
                    modifier = Modifier.align(Alignment.Center)
                )
            } else {
                Column(
                    modifier = Modifier
                        .fillMaxSize()
                        .verticalScroll(rememberScrollState())
                        .padding(12.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(10.dp)
                ) {
                    val bmp = pageBitmap
                    if (bmp != null) {
                        Surface(
                            shape = RoundedCornerShape(8.dp),
                            border = BorderStroke(1.dp, MoltenTokens.Border),
                            shadowElevation = 6.dp
                        ) {
                            Image(
                                bitmap = bmp,
                                contentDescription = "WordCraft Rendered Page ${currentPage + 1}",
                                contentScale = ContentScale.FillWidth,
                                modifier = Modifier.fillMaxWidth()
                            )
                        }
                    } else {
                        Text(
                            text = snapshot.plainText.ifBlank { "Empty document — type below to insert text." },
                            color = MoltenTokens.TextPrimary,
                            modifier = Modifier.padding(16.dp)
                        )
                    }

                    if (snapshot.pageCount > 1) {
                        Row(
                            horizontalArrangement = Arrangement.spacedBy(12.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            OutlinedButton(
                                enabled = currentPage > 0,
                                onClick = {
                                    scope.launch {
                                        currentPage = (currentPage - 1).coerceAtLeast(0)
                                        val ms = renderCurrentPage(currentPage)
                                        statusText = String.format("Page %d • %.1f ms", currentPage + 1, ms)
                                    }
                                }
                            ) { Text("Prev") }
                            Text("Page ${currentPage + 1} / ${snapshot.pageCount}", color = MoltenTokens.TextMuted, fontSize = 12.5.sp)
                            OutlinedButton(
                                enabled = currentPage < snapshot.pageCount - 1,
                                onClick = {
                                    scope.launch {
                                        currentPage = (currentPage + 1).coerceAtMost(snapshot.pageCount - 1)
                                        val ms = renderCurrentPage(currentPage)
                                        statusText = String.format("Page %d • %.1f ms", currentPage + 1, ms)
                                    }
                                }
                            ) { Text("Next") }
                        }
                    }
                }
            }
        }

        // Native Android Gboard Input Composer Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            OutlinedTextField(
                value = composeText,
                onValueChange = { composeText = it },
                placeholder = { Text("Type text to insert...", fontSize = 12.5.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            IconButton(
                onClick = { runWordCommand("text.newParagraph", JSONObject(), "New Paragraph") }
            ) {
                Icon(Icons.Default.SubdirectoryArrowLeft, contentDescription = "New Paragraph", tint = MoltenTokens.TextPrimary)
            }
            IconButton(
                onClick = { runWordCommand("text.backspace", JSONObject(), "Backspace") }
            ) {
                Icon(Icons.Default.Backspace, contentDescription = "Backspace", tint = MoltenTokens.TextMuted)
            }
            Button(
                enabled = composeText.isNotEmpty(),
                onClick = {
                    val toInsert = composeText
                    composeText = ""
                    runWordCommand("text.insert", JSONObject().put("text", toInsert), "Inserted")
                },
                shape = RoundedCornerShape(8.dp),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.PrimaryBlue)
            ) {
                Icon(Icons.Default.Send, contentDescription = "Insert", modifier = Modifier.size(16.dp))
            }
        }

        // Bottom Telemetry Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.Surface)
                .padding(horizontal = 14.dp, vertical = 6.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text(
                text = "Pg ${currentPage + 1}/${snapshot.pageCount} • ${snapshot.wordCount} words",
                color = MoltenTokens.TextMuted,
                fontSize = 11.sp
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

    if (showPalette) {
        CommandPaletteDialog(
            title = "WordCraft Commands",
            accentColor = MoltenTokens.PrimaryBlue,
            commands = allCommands,
            onDismiss = { showPalette = false },
            onRunCommand = { id, params, label -> runWordCommand(id, params, label) }
        )
    }
}
