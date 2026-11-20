package com.storytold.officebreak.nativeui.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.storytold.officebreak.nativeui.model.AppModule
import com.storytold.officebreak.nativeui.model.AppSettingsState
import com.storytold.officebreak.nativeui.model.AppThemeMode
import com.storytold.officebreak.nativeui.theme.MoltenTokens

@Composable
fun SettingsScreen(
    settings: AppSettingsState,
    onBack: () -> Unit,
    onAutoSaveChange: (Boolean) -> Unit,
    onReduceGlassChange: (Boolean) -> Unit,
    onAppThemeChange: (AppModule, AppThemeMode) -> Unit
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MoltenTokens.BgObsidian)
            .statusBarsPadding()
            .navigationBarsPadding()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            IconButton(onClick = onBack) {
                Icon(Icons.Default.ArrowBack, contentDescription = "Back", tint = MoltenTokens.TextPrimary)
            }
            Text("Settings", color = MoltenTokens.TextPrimary, fontSize = 20.sp, fontWeight = FontWeight.Bold)
        }

        SettingSwitchRow(
            title = "AutoSave Projects",
            subtitle = "Automatically save state every 3 seconds of inactivity and on minimizing.",
            checked = settings.autoSave,
            onCheckedChange = onAutoSaveChange
        )

        SettingSwitchRow(
            title = "Reduce Glass Effects (T0 Solid)",
            subtitle = "Disables Molten Silica blur for opaque solid surfaces and lower GPU load.",
            checked = settings.reduceGlassEffects,
            onCheckedChange = onReduceGlassChange
        )

        AppThemeRow("Doc Break Theme", "Word editor appearance (Light or Dark).", settings.docTheme) {
            onAppThemeChange(AppModule.DOC_BREAK, it)
        }
        AppThemeRow("Slide Break Theme", "Presentation editor appearance (Light or Dark).", settings.slideTheme) {
            onAppThemeChange(AppModule.SLIDE_BREAK, it)
        }
        AppThemeRow("Eclipse Break Theme", "Spreadsheet editor appearance (Light or Dark).", settings.eclipseTheme) {
            onAppThemeChange(AppModule.ECLIPSE_BREAK, it)
        }

        HorizontalDivider(color = MoltenTokens.Border)
        Text("Active Office Suite Modules — Office Break v2.6.6", color = MoltenTokens.TextPrimary, fontWeight = FontWeight.Bold, fontSize = 13.5.sp)
        Text(
            "• Doc Break v2.6.6 (Native Rust OOXML + WordCraft Fallback)\n" +
                "• Eclipse Break v2.6.6 (Native Rust XLSX + GridCraft Fallback)\n" +
                "• Slide Break v2.6.6 (Native Rust PPTX + DeckCraft Fallback)",
            color = MoltenTokens.TextMuted,
            fontSize = 12.5.sp
        )
    }
}

@Composable
private fun SettingSwitchRow(title: String, subtitle: String, checked: Boolean, onCheckedChange: (Boolean) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title, color = MoltenTokens.TextPrimary, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
            Text(subtitle, color = MoltenTokens.TextMuted, fontSize = 12.sp)
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
private fun AppThemeRow(title: String, subtitle: String, selected: AppThemeMode, onSelect: (AppThemeMode) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween
    ) {
        Column(modifier = Modifier.weight(1f).padding(end = 12.dp)) {
            Text(title, color = MoltenTokens.TextPrimary, fontWeight = FontWeight.SemiBold, fontSize = 14.sp)
            Text(subtitle, color = MoltenTokens.TextMuted, fontSize = 12.sp)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            AppThemeMode.values().forEach { mode ->
                FilterChip(
                    selected = selected == mode,
                    onClick = { onSelect(mode) },
                    label = { Text(mode.label) }
                )
            }
        }
    }
}
