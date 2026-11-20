package com.storytold.officebreak.nativeui.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.Search
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.outlined.StarBorder
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.*
import com.storytold.officebreak.nativeui.theme.MoltenTokens
import com.storytold.officebreak.nativeui.viewmodel.HomeUiState

@Composable
fun HomeScreen(
    state: HomeUiState,
    onSelectSection: (NavSection) -> Unit,
    onSelectTag: (String) -> Unit,
    onSearchChange: (String) -> Unit,
    onCycleSort: () -> Unit,
    onImportClick: () -> Unit,
    onCreateDocument: (AppModule, String) -> Unit,
    onOpenDocument: (DocumentRecord) -> Unit,
    onTogglePin: (String) -> Unit,
    onRequestDelete: (DocumentRecord) -> Unit,
    onCancelDelete: () -> Unit,
    onConfirmDelete: () -> Unit,
    onOpenSettings: () -> Unit
) {
    var showCreateDialog by remember { mutableStateOf(false) }
    var showSearchBar by remember { mutableStateOf(false) }

    val bgBrush = if (state.settings.reduceGlassEffects) {
        Brush.verticalGradient(listOf(MoltenTokens.BgObsidian, MoltenTokens.BgObsidian))
    } else {
        Brush.linearGradient(
            listOf(Color(0xFF040710), Color(0xFF080D1A), Color(0xFF050812))
        )
    }

    Row(
        modifier = Modifier
            .fillMaxSize()
            .background(bgBrush)
    ) {
        // Left Navigation Sidebar
        Column(
            modifier = Modifier
                .width(256.dp)
                .fillMaxHeight()
                .background(if (state.settings.reduceGlassEffects) MoltenTokens.SidebarBg else Color(0x99080C16))
                .padding(12.dp)
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    Text("Office Break", color = MoltenTokens.TextPrimary, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                    Surface(
                        color = Color(0x382563EB),
                        shape = RoundedCornerShape(999.dp),
                        border = BorderStroke(1.dp, Color(0x733B82F6))
                    ) {
                        Text(
                            "v2.6.6",
                            color = Color(0xFF93C5FD),
                            fontSize = 10.sp,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.padding(horizontal = 6.dp, vertical = 1.dp)
                        )
                    }
                }
                IconButton(onClick = onOpenSettings) {
                    Icon(Icons.Default.Settings, contentDescription = "Settings", tint = MoltenTokens.TextMuted)
                }
            }

            Spacer(Modifier.height(8.dp))

            Button(
                onClick = { showCreateDialog = true },
                modifier = Modifier.fillMaxWidth(),
                shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.PrimaryBlue)
            ) {
                Icon(Icons.Default.Add, contentDescription = null, modifier = Modifier.size(16.dp))
                Spacer(Modifier.width(6.dp))
                Text("Create", fontWeight = FontWeight.Bold)
            }

            Spacer(Modifier.height(12.dp))

            NavSection.values().forEach { sec ->
                val selected = state.activeTag == null && state.section == sec
                Surface(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 2.dp)
                        .clickable { onSelectSection(sec) },
                    shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                    color = if (selected) Color(0x333B82F6) else Color.Transparent,
                    border = if (selected) BorderStroke(1.dp, Color(0x8860A5FA)) else null
                ) {
                    Text(
                        sec.label,
                        color = if (selected) Color.White else MoltenTokens.TextMuted,
                        fontSize = 13.sp,
                        fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                        modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp)
                    )
                }
            }

            Spacer(Modifier.height(12.dp))
            Text("TAGS", color = MoltenTokens.TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold)
            Spacer(Modifier.height(4.dp))
            DefaultTemplates.tags.forEach { tag ->
                val active = state.activeTag == tag
                Text(
                    "• $tag",
                    color = if (active) Color(0xFF60A5FA) else MoltenTokens.TextMuted,
                    fontSize = 12.5.sp,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { onSelectTag(tag) }
                        .padding(horizontal = 8.dp, vertical = 5.dp)
                )
            }
        }

        // Main Workspace
        Column(modifier = Modifier.weight(1f).fillMaxHeight()) {
            // Topbar
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(if (state.settings.reduceGlassEffects) MoltenTokens.Surface else Color(0x940A0F1C))
                    .padding(horizontal = 16.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween
            ) {
                Text(
                    state.activeTag?.let { "Tag: $it" } ?: state.section.label,
                    color = MoltenTokens.TextPrimary,
                    fontSize = 18.sp,
                    fontWeight = FontWeight.ExtraBold
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedButton(onClick = { showSearchBar = !showSearchBar }, shape = RoundedCornerShape(MoltenTokens.RadiusCard)) {
                        Icon(Icons.Default.Search, contentDescription = "Search", modifier = Modifier.size(16.dp))
                    }
                    OutlinedButton(onClick = onImportClick, shape = RoundedCornerShape(MoltenTokens.RadiusCard)) {
                        Icon(Icons.Default.FolderOpen, contentDescription = null, modifier = Modifier.size(16.dp))
                        Spacer(Modifier.width(6.dp))
                        Text("Import")
                    }
                    OutlinedButton(onClick = onCycleSort, shape = RoundedCornerShape(MoltenTokens.RadiusCard)) {
                        Text(state.sort.label)
                    }
                }
            }

            if (showSearchBar) {
                OutlinedTextField(
                    value = state.searchQuery,
                    onValueChange = onSearchChange,
                    placeholder = { Text("Search by name or tag...") },
                    singleLine = true,
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(horizontal = 16.dp, vertical = 8.dp)
                )
            }

            // Template Gallery
            Text(
                "Start a New Document / Templates",
                color = MoltenTokens.TextPrimary,
                fontSize = 12.5.sp,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(start = 16.dp, top = 12.dp, bottom = 6.dp)
            )
            LazyRow(
                contentPadding = PaddingValues(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp)
            ) {
                items(DefaultTemplates.all, key = { it.id }) { tpl ->
                    Surface(
                        modifier = Modifier
                            .width(164.dp)
                            .clickable { onCreateDocument(tpl.module, tpl.title) },
                        shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                        color = if (state.settings.reduceGlassEffects) MoltenTokens.Surface else MoltenTokens.SurfaceGlass,
                        border = BorderStroke(1.dp, MoltenTokens.Border)
                    ) {
                        Column(modifier = Modifier.padding(10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Text(tpl.module.badge, color = moduleColor(tpl.module), fontWeight = FontWeight.ExtraBold, fontSize = 12.sp)
                            Text(tpl.title, color = MoltenTokens.TextPrimary, fontWeight = FontWeight.Bold, fontSize = 12.5.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(tpl.subtitle, color = MoltenTokens.TextMuted, fontSize = 11.sp, maxLines = 2, overflow = TextOverflow.Ellipsis)
                        }
                    }
                }
            }

            Spacer(Modifier.height(12.dp))

            // Document Feed
            if (state.documents.isEmpty()) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Text("No documents yet. Tap Create or Import to begin.", color = MoltenTokens.TextMuted)
                }
            } else {
                LazyColumn(
                    contentPadding = PaddingValues(horizontal = 16.dp, vertical = 6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)
                ) {
                    items(state.documents, key = { it.id }) { doc ->
                        Surface(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onOpenDocument(doc) },
                            shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                            color = if (state.settings.reduceGlassEffects) MoltenTokens.Surface else Color(0x660F172A),
                            border = BorderStroke(1.dp, if (doc.pinned) Color(0x66F59E0B) else MoltenTokens.Border)
                        ) {
                            Row(
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp),
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                Text(
                                    doc.module.badge,
                                    color = moduleColor(doc.module),
                                    fontWeight = FontWeight.ExtraBold,
                                    modifier = Modifier.width(26.dp)
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(doc.name, color = MoltenTokens.TextPrimary, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text("${doc.tag} • ${formatBytes(doc.sizeBytes)}", color = MoltenTokens.TextMuted, fontSize = 11.5.sp)
                                }
                                IconButton(onClick = { onTogglePin(doc.id) }) {
                                    Icon(
                                        if (doc.pinned) Icons.Filled.Star else Icons.Outlined.StarBorder,
                                        contentDescription = "Pin",
                                        tint = if (doc.pinned) Color(0xFFF59E0B) else MoltenTokens.TextMuted
                                    )
                                }
                                IconButton(onClick = { onRequestDelete(doc) }) {
                                    Icon(Icons.Default.Delete, contentDescription = "Delete", tint = MoltenTokens.TextMuted)
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showCreateDialog) {
        AlertDialog(
            onDismissRequest = { showCreateDialog = false },
            title = { Text("Create New") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    AppModule.values().forEach { mod ->
                        Button(
                            onClick = {
                                showCreateDialog = false
                                onCreateDocument(mod, "Untitled")
                            },
                            modifier = Modifier.fillMaxWidth()
                        ) {
                            Text("New ${mod.label} (${mod.defaultExtension})")
                        }
                    }
                }
            },
            confirmButton = { TextButton(onClick = { showCreateDialog = false }) { Text("Cancel") } }
        )
    }

    state.pendingDelete?.let { target ->
        AlertDialog(
            onDismissRequest = onCancelDelete,
            title = { Text("DELETE FILE?") },
            text = { Text("Delete \"${target.name}\" (${formatBytes(target.sizeBytes)})? This cannot be undone.") },
            confirmButton = {
                Button(
                    onClick = onConfirmDelete,
                    colors = ButtonDefaults.buttonColors(containerColor = MoltenTokens.DangerRed)
                ) { Text("OK") }
            },
            dismissButton = { TextButton(onClick = onCancelDelete) { Text("Cancel") } }
        )
    }
}

private fun moduleColor(module: AppModule): Color = when (module) {
    AppModule.DOC_BREAK -> MoltenTokens.DocBlue
    AppModule.ECLIPSE_BREAK -> MoltenTokens.EclipseGreen
    AppModule.SLIDE_BREAK -> MoltenTokens.SlideOrange
}

private fun formatBytes(bytes: Long): String = when {
    bytes <= 0L -> "0 B"
    bytes < 1024L -> "$bytes B"
    bytes < 1024L * 1024L -> String.format("%.1f KB", bytes / 1024.0)
    else -> String.format("%.2f MB", bytes / (1024.0 * 1024.0))
}
