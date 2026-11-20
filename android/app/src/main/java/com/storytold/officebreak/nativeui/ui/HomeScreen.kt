package com.storytold.officebreak.nativeui.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.FolderOpen
import androidx.compose.material.icons.filled.Label
import androidx.compose.material.icons.filled.Menu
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
import kotlinx.coroutines.launch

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
    onRenameDocument: (String, String) -> Unit,
    onSetTag: (String, String) -> Unit,
    onTogglePin: (String) -> Unit,
    onRequestDelete: (DocumentRecord) -> Unit,
    onCancelDelete: () -> Unit,
    onConfirmDelete: () -> Unit,
    onOpenSettings: () -> Unit
) {
    var showCreateDialog by remember { mutableStateOf(false) }
    var showSearchBar by remember { mutableStateOf(false) }
    var renameTarget by remember { mutableStateOf<DocumentRecord?>(null) }
    var renameDraft by remember { mutableStateOf("") }
    var tagTarget by remember { mutableStateOf<DocumentRecord?>(null) }

    val drawerState = rememberDrawerState(initialValue = DrawerValue.Closed)
    val scope = rememberCoroutineScope()

    val bgBrush = if (state.settings.reduceGlassEffects) {
        Brush.verticalGradient(listOf(MoltenTokens.BgObsidian, MoltenTokens.BgObsidian))
    } else {
        Brush.linearGradient(
            listOf(Color(0xFF040710), Color(0xFF080D1A), Color(0xFF050812))
        )
    }

    BoxWithConstraints(
        modifier = Modifier
            .fillMaxSize()
            .background(bgBrush)
            .statusBarsPadding()
            .navigationBarsPadding()
    ) {
        val isCompact = maxWidth < 680.dp

        if (isCompact) {
            ModalNavigationDrawer(
                drawerState = drawerState,
                drawerContent = {
                    ModalDrawerSheet(
                        drawerContainerColor = MoltenTokens.SidebarBg,
                        modifier = Modifier.width(272.dp)
                    ) {
                        SidebarContent(
                            state = state,
                            onCreateClick = {
                                scope.launch { drawerState.close() }
                                showCreateDialog = true
                            },
                            onSelectSection = { sec ->
                                onSelectSection(sec)
                                scope.launch { drawerState.close() }
                            },
                            onSelectTag = { tag ->
                                onSelectTag(tag)
                                scope.launch { drawerState.close() }
                            },
                            onOpenSettings = {
                                scope.launch { drawerState.close() }
                                onOpenSettings()
                            }
                        )
                    }
                }
            ) {
                Box(modifier = Modifier.fillMaxSize()) {
                    MainWorkspaceContent(
                        state = state,
                        isCompact = true,
                        showSearchBar = showSearchBar,
                        onToggleSearch = { showSearchBar = !showSearchBar },
                        onOpenMenu = { scope.launch { drawerState.open() } },
                        onSearchChange = onSearchChange,
                        onImportClick = onImportClick,
                        onCycleSort = onCycleSort,
                        onCreateDocument = onCreateDocument,
                        onOpenDocument = onOpenDocument,
                        onRenameClick = { doc ->
                            renameTarget = doc
                            renameDraft = doc.name
                        },
                        onTagClick = { doc -> tagTarget = doc },
                        onTogglePin = onTogglePin,
                        onRequestDelete = onRequestDelete
                    )

                    FloatingActionButton(
                        onClick = { showCreateDialog = true },
                        containerColor = MoltenTokens.PrimaryBlue,
                        contentColor = Color.White,
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .padding(18.dp)
                    ) {
                        Icon(Icons.Default.Add, contentDescription = "Create New")
                    }
                }
            }
        } else {
            Row(modifier = Modifier.fillMaxSize()) {
                Column(
                    modifier = Modifier
                        .width(256.dp)
                        .fillMaxHeight()
                        .background(if (state.settings.reduceGlassEffects) MoltenTokens.SidebarBg else Color(0x99080C16))
                ) {
                    SidebarContent(
                        state = state,
                        onCreateClick = { showCreateDialog = true },
                        onSelectSection = onSelectSection,
                        onSelectTag = onSelectTag,
                        onOpenSettings = onOpenSettings
                    )
                }

                Box(modifier = Modifier.weight(1f).fillMaxHeight()) {
                    MainWorkspaceContent(
                        state = state,
                        isCompact = false,
                        showSearchBar = showSearchBar,
                        onToggleSearch = { showSearchBar = !showSearchBar },
                        onOpenMenu = {},
                        onSearchChange = onSearchChange,
                        onImportClick = onImportClick,
                        onCycleSort = onCycleSort,
                        onCreateDocument = onCreateDocument,
                        onOpenDocument = onOpenDocument,
                        onRenameClick = { doc ->
                            renameTarget = doc
                            renameDraft = doc.name
                        },
                        onTagClick = { doc -> tagTarget = doc },
                        onTogglePin = onTogglePin,
                        onRequestDelete = onRequestDelete
                    )
                }
            }
        }
    }

    if (showCreateDialog) {
        AlertDialog(
            onDismissRequest = { showCreateDialog = false },
            title = { Text("Create New (Native Rust)") },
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

    renameTarget?.let { doc ->
        AlertDialog(
            onDismissRequest = { renameTarget = null },
            title = { Text("Rename Document") },
            text = {
                OutlinedTextField(
                    value = renameDraft,
                    onValueChange = { renameDraft = it },
                    singleLine = true,
                    label = { Text("File name") },
                    modifier = Modifier.fillMaxWidth()
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        if (renameDraft.isNotBlank()) {
                            onRenameDocument(doc.id, renameDraft)
                        }
                        renameTarget = null
                    }
                ) { Text("Save") }
            },
            dismissButton = { TextButton(onClick = { renameTarget = null }) { Text("Cancel") } }
        )
    }

    tagTarget?.let { doc ->
        AlertDialog(
            onDismissRequest = { tagTarget = null },
            title = { Text("Select Tag") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    DefaultTemplates.tags.forEach { tag ->
                        FilterChip(
                            selected = doc.tag.equals(tag, ignoreCase = true),
                            onClick = {
                                onSetTag(doc.id, tag)
                                tagTarget = null
                            },
                            label = { Text(tag) },
                            modifier = Modifier.fillMaxWidth()
                        )
                    }
                }
            },
            confirmButton = { TextButton(onClick = { tagTarget = null }) { Text("Close") } }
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

@Composable
private fun SidebarContent(
    state: HomeUiState,
    onCreateClick: () -> Unit,
    onSelectSection: (NavSection) -> Unit,
    onSelectTag: (String) -> Unit,
    onOpenSettings: () -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(14.dp)
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween
        ) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Text("Office Break", color = MoltenTokens.TextPrimary, fontWeight = FontWeight.Bold, fontSize = 15.5.sp)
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
            onClick = onCreateClick,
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
                    fontSize = 13.5.sp,
                    fontWeight = if (selected) FontWeight.SemiBold else FontWeight.Normal,
                    modifier = Modifier.padding(horizontal = 10.dp, vertical = 9.dp)
                )
            }
        }

        Spacer(Modifier.height(14.dp))
        Text("TAGS", color = MoltenTokens.TextMuted, fontSize = 11.sp, fontWeight = FontWeight.Bold)
        Spacer(Modifier.height(4.dp))
        DefaultTemplates.tags.forEach { tag ->
            val active = state.activeTag == tag
            Text(
                "• $tag",
                color = if (active) Color(0xFF60A5FA) else MoltenTokens.TextMuted,
                fontSize = 13.sp,
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onSelectTag(tag) }
                    .padding(horizontal = 8.dp, vertical = 6.dp)
            )
        }
    }
}

@Composable
private fun MainWorkspaceContent(
    state: HomeUiState,
    isCompact: Boolean,
    showSearchBar: Boolean,
    onToggleSearch: () -> Unit,
    onOpenMenu: () -> Unit,
    onSearchChange: (String) -> Unit,
    onImportClick: () -> Unit,
    onCycleSort: () -> Unit,
    onCreateDocument: (AppModule, String) -> Unit,
    onOpenDocument: (DocumentRecord) -> Unit,
    onRenameClick: (DocumentRecord) -> Unit,
    onTagClick: (DocumentRecord) -> Unit,
    onTogglePin: (String) -> Unit,
    onRequestDelete: (DocumentRecord) -> Unit
) {
    Column(modifier = Modifier.fillMaxSize()) {
        // Topbar
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .background(if (state.settings.reduceGlassEffects) MoltenTokens.Surface else Color(0x940A0F1C))
                .padding(horizontal = if (isCompact) 8.dp else 16.dp, vertical = 8.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            if (isCompact) {
                IconButton(onClick = onOpenMenu) {
                    Icon(Icons.Default.Menu, contentDescription = "Menu", tint = MoltenTokens.TextPrimary)
                }
            }
            Text(
                text = state.activeTag?.let { "Tag: $it" } ?: state.section.label,
                color = MoltenTokens.TextPrimary,
                fontSize = if (isCompact) 16.sp else 18.sp,
                fontWeight = FontWeight.ExtraBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.weight(1f).padding(end = 6.dp)
            )
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                OutlinedButton(
                    onClick = onToggleSearch,
                    shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                ) {
                    Icon(Icons.Default.Search, contentDescription = "Search", modifier = Modifier.size(16.dp))
                }
                OutlinedButton(
                    onClick = onImportClick,
                    shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                ) {
                    Icon(Icons.Default.FolderOpen, contentDescription = null, modifier = Modifier.size(16.dp))
                    if (!isCompact) {
                        Spacer(Modifier.width(6.dp))
                        Text("Import")
                    }
                }
                OutlinedButton(
                    onClick = onCycleSort,
                    shape = RoundedCornerShape(MoltenTokens.RadiusCard),
                    contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp)
                ) {
                    Text(if (isCompact) state.sort.label.take(6) else state.sort.label, fontSize = 12.sp)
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
                    .padding(horizontal = 14.dp, vertical = 8.dp)
            )
        }

        // Template Gallery
        Text(
            "Start a New Document / Templates",
            color = MoltenTokens.TextPrimary,
            fontSize = 12.5.sp,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.padding(start = 14.dp, top = 10.dp, bottom = 6.dp)
        )
        LazyRow(
            contentPadding = PaddingValues(horizontal = 14.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp)
        ) {
            items(DefaultTemplates.all, key = { it.id }) { tpl ->
                Surface(
                    modifier = Modifier
                        .width(156.dp)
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

        Spacer(Modifier.height(10.dp))

        // Document Feed
        if (state.documents.isEmpty()) {
            Box(modifier = Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
                Text("No documents yet. Tap + or Import to begin.", color = MoltenTokens.TextMuted)
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(start = 14.dp, end = 14.dp, top = 4.dp, bottom = 84.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)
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
                        Column(modifier = Modifier.padding(horizontal = 12.dp, vertical = 10.dp)) {
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                Text(
                                    doc.module.badge,
                                    color = moduleColor(doc.module),
                                    fontWeight = FontWeight.ExtraBold,
                                    modifier = Modifier.width(24.dp)
                                )
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(doc.name, color = MoltenTokens.TextPrimary, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    Text("${doc.tag} • ${formatBytes(doc.sizeBytes)}", color = MoltenTokens.TextMuted, fontSize = 11.5.sp)
                                }
                            }
                            Row(
                                modifier = Modifier.fillMaxWidth().padding(top = 4.dp),
                                horizontalArrangement = Arrangement.End,
                                verticalAlignment = Alignment.CenterVertically
                            ) {
                                IconButton(onClick = { onTogglePin(doc.id) }, modifier = Modifier.size(36.dp)) {
                                    Icon(
                                        if (doc.pinned) Icons.Filled.Star else Icons.Outlined.StarBorder,
                                        contentDescription = "Pin",
                                        tint = if (doc.pinned) Color(0xFFF59E0B) else MoltenTokens.TextMuted,
                                        modifier = Modifier.size(18.dp)
                                    )
                                }
                                IconButton(onClick = { onTagClick(doc) }, modifier = Modifier.size(36.dp)) {
                                    Icon(Icons.Default.Label, contentDescription = "Tag", tint = MoltenTokens.TextMuted, modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { onRenameClick(doc) }, modifier = Modifier.size(36.dp)) {
                                    Icon(Icons.Default.Edit, contentDescription = "Rename", tint = MoltenTokens.TextMuted, modifier = Modifier.size(18.dp))
                                }
                                IconButton(onClick = { onRequestDelete(doc) }, modifier = Modifier.size(36.dp)) {
                                    Icon(Icons.Default.Delete, contentDescription = "Delete", tint = MoltenTokens.TextMuted, modifier = Modifier.size(18.dp))
                                }
                            }
                        }
                    }
                }
            }
        }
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
