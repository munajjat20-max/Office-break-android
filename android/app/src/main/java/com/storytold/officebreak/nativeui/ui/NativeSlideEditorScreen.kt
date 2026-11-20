package com.storytold.officebreak.nativeui.ui

import android.graphics.BitmapFactory
import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material.icons.filled.Terminal
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.PictureAsPdf
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Redo
import androidx.compose.material.icons.filled.Save
import androidx.compose.material.icons.filled.Send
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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.rust.DeckSnapshot
import com.storytold.officebreak.nativeui.rust.NativeRustBridge
import com.storytold.officebreak.nativeui.services.NativeFileService
import com.storytold.officebreak.nativeui.services.NativePlatformServices
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File

@Composable
fun NativeSlideEditorScreen(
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
        mutableStateOf(DeckSnapshot(true, "deckcraft-0.18.1", 0.0, 1, 0))
    }
    var currentSlide by remember { mutableIntStateOf(0) }
    var slideBitmap by remember { mutableStateOf<ImageBitmap?>(null) }
    var presenting by remember { mutableStateOf(false) }
    var textInput by remember { mutableStateOf("") }
    var statusText by remember { mutableStateOf("Loading DeckCraft 0.18.1...") }
    var isLoading by remember { mutableStateOf(true) }
    var isSaving by remember { mutableStateOf(false) }
    var showPalette by remember { mutableStateOf(false) }
    val allCommands = remember { NativeRustBridge.dcListCommands() }

    fun localDeckFile(): File {
        val dir = File(context.filesDir, "native_decks").apply { mkdirs() }
        return File(dir, "${document.id}.pptx")
    }

    suspend fun renderSlideAt(idx: Int, widthPx: Float = 1280f): Double {
        val t0 = System.nanoTime()
        val png = withContext(Dispatchers.IO) {
            NativeRustBridge.dcRenderSlidePng(idx, widthPx)
        }
        val bmp = withContext(Dispatchers.Default) {
            if (png.isNotEmpty()) {
                BitmapFactory.decodeByteArray(png, 0, png.size)?.asImageBitmap()
            } else null
        }
        slideBitmap = bmp
        return (System.nanoTime() - t0) / 1_000_000.0
    }

    fun runDeckCommand(cmd: String, params: JSONObject = JSONObject(), label: String = cmd) {
        scope.launch {
            val res = withContext(Dispatchers.IO) {
                NativeRustBridge.dcExecute(cmd, params)
            }
            snapshot = res
            val targetIdx = res.activeSlide.coerceIn(0, (res.slideCount - 1).coerceAtLeast(0))
            currentSlide = targetIdx
            val renderMs = renderSlideAt(targetIdx)
            statusText = if (res.ok) {
                String.format("%s • vello %.1f ms", label, renderMs)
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
                val f = localDeckFile()
                if (f.exists()) f.readBytes() else ByteArray(0)
            }
        }
        val opened = withContext(Dispatchers.IO) {
            NativeRustBridge.dcOpen(document.name, bytes)
        }
        snapshot = opened
        currentSlide = opened.activeSlide.coerceIn(0, (opened.slideCount - 1).coerceAtLeast(0))
        val renderMs = renderSlideAt(currentSlide)
        statusText = if (opened.ok) {
            String.format("Opened %d slides in %.1f ms • vello %.1f ms", opened.slideCount, opened.parseMs, renderMs)
        } else {
            opened.error ?: "Opened new deck"
        }
        isLoading = false
    }

    if (presenting) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black)
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(16.dp)
        ) {
            val bmp = slideBitmap
            if (bmp != null) {
                Image(
                    bitmap = bmp,
                    contentDescription = "Slide ${currentSlide + 1}",
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxSize().align(Alignment.Center)
                )
            }
            Row(
                modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedButton(
                    enabled = currentSlide > 0,
                    onClick = {
                        scope.launch {
                            currentSlide = (currentSlide - 1).coerceAtLeast(0)
                            renderSlideAt(currentSlide, 1600f)
                        }
                    }
                ) { Text("Prev") }
                Text("Slide ${currentSlide + 1} / ${snapshot.slideCount}", color = Color(0xFF94A3B8), fontSize = 13.sp)
                OutlinedButton(
                    enabled = currentSlide < snapshot.slideCount - 1,
                    onClick = {
                        scope.launch {
                            currentSlide = (currentSlide + 1).coerceAtMost(snapshot.slideCount - 1)
                            renderSlideAt(currentSlide, 1600f)
                        }
                    }
                ) { Text("Next") }
            }
            IconButton(
                onClick = { presenting = false },
                modifier = Modifier.align(Alignment.TopEnd)
            ) {
                Icon(Icons.Default.Close, contentDescription = "Exit Present", tint = Color.White)
            }
        }
        return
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
                    color = Color(0x33F97316),
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, MoltenTokens.SlideOrange)
                ) {
                    Text(
                        text = "DECKCRAFT 0.18.1",
                        color = Color(0xFFFDBA74),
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
                            NativeRustBridge.dcSave(pdfName)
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
            IconButton(onClick = { presenting = true }) {
                Icon(Icons.Default.PlayArrow, contentDescription = "Present", tint = MoltenTokens.SlideOrange)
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
                            NativeRustBridge.dcSave(document.name)
                        }
                        if (bytes.isEmpty()) {
                            statusText = "Save failed: DeckCraft returned 0 bytes"
                        } else {
                            val saveResult = withContext(Dispatchers.IO) {
                                val safUri = document.uri?.takeIf { it.isNotBlank() }?.let { Uri.parse(it) }
                                if (safUri != null) {
                                    fileService.writeBytesAtomic(safUri, bytes)
                                } else {
                                    runCatching { localDeckFile().writeBytes(bytes) }
                                }
                            }
                            val elapsedMs = (System.nanoTime() - t0) / 1_000_000.0
                            statusText = if (saveResult.isSuccess) {
                                String.format("Saved %.1f KB PPTX in %.1f ms", bytes.size / 1024.0, elapsedMs)
                            } else {
                                "Save error: ${saveResult.exceptionOrNull()?.message ?: "unknown"}"
                            }
                        }
                        isSaving = false
                    }
                },
                shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                contentPadding = PaddingValues(horizontal = 12.dp, vertical = 6.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.SlideOrange)
            ) {
                Icon(Icons.Default.Save, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(4.dp))
                Text(if (isSaving) "..." else "Save", fontSize = 12.5.sp, fontWeight = FontWeight.Bold)
            }
        }

        // DeckCraft Command Toolbar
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
                onClick = { runDeckCommand("edit.undo", JSONObject(), "Undo") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Icon(Icons.Default.Undo, contentDescription = "Undo", modifier = Modifier.size(15.dp)) }
            OutlinedButton(
                onClick = { runDeckCommand("edit.redo", JSONObject(), "Redo") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Icon(Icons.Default.Redo, contentDescription = "Redo", modifier = Modifier.size(15.dp)) }
            OutlinedButton(
                onClick = { runDeckCommand("slide.new", JSONObject(), "New Slide") },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) {
                Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(15.dp))
                Text("Slide", fontSize = 12.sp)
            }
            OutlinedButton(
                onClick = { runDeckCommand("slide.duplicate", JSONObject(), "Duplicated") },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Icon(Icons.Default.ContentCopy, contentDescription = "Duplicate", modifier = Modifier.size(15.dp)) }
            if (snapshot.slideCount > 1) {
                OutlinedButton(
                    onClick = { runDeckCommand("slide.delete", JSONObject(), "Deleted Slide") },
                    contentPadding = PaddingValues(horizontal = 8.dp, vertical = 4.dp),
                    shape = RoundedCornerShape(6.dp)
                ) { Icon(Icons.Default.Delete, contentDescription = "Delete Slide", modifier = Modifier.size(15.dp)) }
            }
            OutlinedButton(
                onClick = {
                    runDeckCommand(
                        "shape.insert",
                        JSONObject().put("kind", "textBox").put("text", textInput.ifBlank { "New Text Box" }),
                        "Added Text Box"
                    )
                },
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 4.dp),
                shape = RoundedCornerShape(6.dp)
            ) { Text("+ Text Box", fontSize = 12.sp) }
        }

        // Slide Switcher Strip
        LazyRow(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .padding(horizontal = 10.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            items(snapshot.slideCount) { idx ->
                val selected = idx == currentSlide
                Surface(
                    modifier = Modifier
                        .width(74.dp)
                        .height(40.dp)
                        .clickable {
                            runDeckCommand("slide.select", JSONObject().put("index", idx), "Slide ${idx + 1}")
                        },
                    shape = RoundedCornerShape(6.dp),
                    color = if (selected) Color(0x33F97316) else MoltenTokens.Surface,
                    border = BorderStroke(if (selected) 2.dp else 1.dp, if (selected) MoltenTokens.SlideOrange else MoltenTokens.Border)
                ) {
                    Box(contentAlignment = Alignment.Center) {
                        Text(
                            text = "Slide ${idx + 1}",
                            color = if (selected) Color(0xFFFDBA74) else MoltenTokens.TextMuted,
                            fontSize = 11.5.sp,
                            fontWeight = FontWeight.Bold
                        )
                    }
                }
            }
        }

        // Real WYSIWYG vello_cpu 16:9 Slide Viewport
        Box(
            modifier = Modifier
                .weight(1f)
                .fillMaxWidth()
                .background(Color(0xFF060A14))
                .padding(12.dp),
            contentAlignment = Alignment.Center
        ) {
            if (isLoading) {
                CircularProgressIndicator(color = MoltenTokens.SlideOrange)
            } else {
                val bmp = slideBitmap
                if (bmp != null) {
                    Surface(
                        shape = RoundedCornerShape(8.dp),
                        border = BorderStroke(1.5.dp, MoltenTokens.SlideOrange),
                        shadowElevation = 6.dp
                    ) {
                        Image(
                            bitmap = bmp,
                            contentDescription = "DeckCraft Rendered Slide ${currentSlide + 1}",
                            contentScale = ContentScale.Fit,
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                } else {
                    Text("Slide ${currentSlide + 1}", color = MoltenTokens.TextMuted)
                }
            }
        }

        // Native Android Gboard Text Box Insert Bar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .padding(horizontal = 8.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp)
        ) {
            OutlinedTextField(
                value = textInput,
                onValueChange = { textInput = it },
                placeholder = { Text("Type text to insert on slide...", fontSize = 12.5.sp) },
                singleLine = true,
                modifier = Modifier.weight(1f)
            )
            Button(
                enabled = textInput.isNotEmpty(),
                onClick = {
                    val toAdd = textInput
                    textInput = ""
                    runDeckCommand("text.insert", JSONObject().put("text", toAdd), "Inserted Text")
                },
                shape = RoundedCornerShape(8.dp),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 8.dp),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.SlideOrange)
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
                text = "Slide ${currentSlide + 1} / ${snapshot.slideCount}",
                color = MoltenTokens.TextMuted,
                fontSize = 11.sp
            )
            Text(
                text = statusText,
                color = Color(0xFFFDBA74),
                fontSize = 11.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis
            )
        }
    }

    if (showPalette) {
        CommandPaletteDialog(
            title = "DeckCraft Commands",
            accentColor = MoltenTokens.SlideOrange,
            commands = allCommands,
            onDismiss = { showPalette = false },
            onRunCommand = { id, params, label -> runDeckCommand(id, params, label) }
        )
    }
}
