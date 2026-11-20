package com.storytold.officebreak.nativeui.ui

import android.net.Uri
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Language
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Save
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.DocumentRecord
import com.storytold.officebreak.nativeui.rust.NativeDeckModel
import com.storytold.officebreak.nativeui.rust.NativeRustBridge
import com.storytold.officebreak.nativeui.rust.NativeSlide
import com.storytold.officebreak.nativeui.services.NativeFileService
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.util.UUID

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
    val engineInfo = remember { NativeRustBridge.getEngineInfo() }

    var slides by remember { mutableStateOf(listOf(NativeSlide("s_1", "Slide 1", "• First point\n• Second point"))) }
    var activeIndex by remember { mutableIntStateOf(0) }
    var presenting by remember { mutableStateOf(false) }
    var statusText by remember { mutableStateOf("Loading PPTX via Rust JNI...") }
    var isLoading by remember { mutableStateOf(true) }
    var isSaving by remember { mutableStateOf(false) }

    fun localDeckFile(): File {
        val dir = File(context.filesDir, "native_decks").apply { mkdirs() }
        return File(dir, "${document.id}.pptx")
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
        val parsed = withContext(Dispatchers.IO) {
            NativeRustBridge.parsePptx(bytes, document.name)
        }
        slides = parsed.deck.slides
        activeIndex = 0
        statusText = if (parsed.ok) {
            String.format("Rust parsed PPTX (%d slides) in %.2f ms", parsed.slideCount, parsed.parseMs)
        } else {
            parsed.error ?: "Opened new deck"
        }
        isLoading = false
    }

    val slideCardBg = if (darkTheme) Color(0xFF101726) else Color(0xFFFFFFFF)
    val slideText = if (darkTheme) Color(0xFFF8FAFC) else Color(0xFF0F172A)
    val slideHint = if (darkTheme) Color(0xFF64748B) else Color(0xFF94A3B8)
    val activeSlide = slides.getOrNull(activeIndex) ?: slides.first()

    if (presenting) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black)
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(24.dp)
        ) {
            Column(
                modifier = Modifier.align(Alignment.Center).fillMaxWidth(),
                verticalArrangement = Arrangement.spacedBy(16.dp)
            ) {
                Text(
                    text = activeSlide.title,
                    color = Color.White,
                    fontSize = 28.sp,
                    fontWeight = FontWeight.ExtraBold
                )
                Text(
                    text = activeSlide.body,
                    color = Color(0xFFE2E8F0),
                    fontSize = 18.sp,
                    lineHeight = 28.sp
                )
            }
            Row(
                modifier = Modifier.align(Alignment.BottomCenter).fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically
            ) {
                OutlinedButton(
                    enabled = activeIndex > 0,
                    onClick = { activeIndex = (activeIndex - 1).coerceAtLeast(0) }
                ) { Text("Prev") }
                Text("Slide ${activeIndex + 1} / ${slides.size}", color = Color(0xFF94A3B8), fontSize = 13.sp)
                OutlinedButton(
                    enabled = activeIndex < slides.lastIndex,
                    onClick = { activeIndex = (activeIndex + 1).coerceAtMost(slides.lastIndex) }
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
                    color = if (engineInfo.loaded) Color(0x33F97316) else Color(0x33F59E0B),
                    shape = RoundedCornerShape(999.dp),
                    border = BorderStroke(1.dp, MoltenTokens.SlideOrange)
                ) {
                    Text(
                        text = if (engineInfo.loaded) "RUST PPTX • ${engineInfo.arch}" else "FALLBACK",
                        maxLines = 1,
                        softWrap = false,
                        color = Color(0xFFFDBA74),
                        fontSize = 9.5.sp,
                        fontWeight = FontWeight.Bold,
                        modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                    )
                }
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
                            NativeRustBridge.buildPptx(NativeDeckModel(document.name, slides))
                        }
                        if (bytes.isEmpty()) {
                            statusText = "Save failed: Rust returned 0 bytes"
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
                                String.format("Saved %.1f KB PPTX in %.2f ms", bytes.size / 1024.0, elapsedMs)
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

        // Slide Thumbnail Strip
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(MoltenTokens.SidebarBg)
                .padding(horizontal = 10.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp)
        ) {
            LazyRow(
                modifier = Modifier.weight(1f),
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                itemsIndexed(slides, key = { _, s -> s.id }) { idx, slide ->
                    val selected = idx == activeIndex
                    Surface(
                        modifier = Modifier
                            .width(108.dp)
                            .height(62.dp)
                            .clickable { activeIndex = idx },
                        shape = RoundedCornerShape(8.dp),
                        color = if (selected) Color(0x33F97316) else MoltenTokens.Surface,
                        border = BorderStroke(if (selected) 2.dp else 1.dp, if (selected) MoltenTokens.SlideOrange else MoltenTokens.Border)
                    ) {
                        Column(modifier = Modifier.padding(6.dp), verticalArrangement = Arrangement.SpaceBetween) {
                            Text("#${idx + 1}", color = MoltenTokens.SlideOrange, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                            Text(
                                text = slide.title.ifBlank { "Untitled" },
                                color = MoltenTokens.TextPrimary,
                                fontSize = 11.sp,
                                maxLines = 2,
                                overflow = TextOverflow.Ellipsis
                            )
                        }
                    }
                }
            }
            OutlinedButton(
                onClick = {
                    val newSlide = NativeSlide(
                        id = "s_${UUID.randomUUID().toString().take(8)}",
                        title = "Slide ${slides.size + 1}",
                        body = "• "
                    )
                    slides = slides + newSlide
                    activeIndex = slides.lastIndex
                },
                shape = RoundedCornerShape(8.dp),
                contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
            ) {
                Icon(Icons.Default.Add, contentDescription = "Add Slide", modifier = Modifier.size(16.dp))
                Text("Slide", fontSize = 12.sp)
            }
            if (slides.size > 1) {
                IconButton(
                    onClick = {
                        slides = slides.filterIndexed { i, _ -> i != activeIndex }
                        activeIndex = activeIndex.coerceIn(0, slides.lastIndex)
                    }
                ) {
                    Icon(Icons.Default.Delete, contentDescription = "Delete Slide", tint = MoltenTokens.TextMuted)
                }
            }
        }

        // Active Slide Editor Canvas (Native Gboard Enter creates new bullet lines!)
        if (isLoading) {
            Box(modifier = Modifier.weight(1f).fillMaxWidth(), contentAlignment = Alignment.Center) {
                CircularProgressIndicator(color = MoltenTokens.SlideOrange)
            }
        } else {
            Column(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .verticalScroll(rememberScrollState())
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp)
            ) {
                Surface(
                    modifier = Modifier.fillMaxWidth(),
                    shape = RoundedCornerShape(12.dp),
                    color = slideCardBg,
                    border = BorderStroke(1.5.dp, MoltenTokens.SlideOrange)
                ) {
                    Column(
                        modifier = Modifier.padding(18.dp),
                        verticalArrangement = Arrangement.spacedBy(14.dp)
                    ) {
                        Text("SLIDE ${activeIndex + 1} TITLE", color = MoltenTokens.SlideOrange, fontSize = 10.5.sp, fontWeight = FontWeight.Bold)
                        Box {
                            if (activeSlide.title.isEmpty()) {
                                Text("Tap to add slide title...", color = slideHint, fontSize = 22.sp, fontWeight = FontWeight.Bold)
                            }
                            BasicTextField(
                                value = activeSlide.title,
                                onValueChange = { updated ->
                                    slides = slides.mapIndexed { i, s -> if (i == activeIndex) s.copy(title = updated) else s }
                                },
                                textStyle = TextStyle(color = slideText, fontSize = 22.sp, fontWeight = FontWeight.Bold),
                                cursorBrush = SolidColor(MoltenTokens.SlideOrange),
                                modifier = Modifier.fillMaxWidth()
                            )
                        }

                        HorizontalDivider(color = MoltenTokens.Border)

                        Text("BULLET POINTS (PRESS ENTER FOR NEW POINT)", color = MoltenTokens.TextMuted, fontSize = 10.5.sp, fontWeight = FontWeight.Bold)
                        Box(modifier = Modifier.heightIn(min = 200.dp)) {
                            if (activeSlide.body.isEmpty()) {
                                Text("• Type your points here and press Enter for a new line...", color = slideHint, fontSize = 15.5.sp)
                            }
                            BasicTextField(
                                value = activeSlide.body,
                                onValueChange = { updated ->
                                    slides = slides.mapIndexed { i, s -> if (i == activeIndex) s.copy(body = updated) else s }
                                },
                                textStyle = TextStyle(color = slideText, fontSize = 15.5.sp, lineHeight = 24.sp),
                                cursorBrush = SolidColor(MoltenTokens.SlideOrange),
                                modifier = Modifier.fillMaxWidth().heightIn(min = 200.dp)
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
                text = "Slide ${activeIndex + 1} of ${slides.size}",
                color = MoltenTokens.TextMuted,
                fontSize = 11.5.sp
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
}
