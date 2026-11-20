package com.storytold.officebreak.nativeui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object MoltenTokens {
    val BgObsidian = Color(0xFF070A12)
    val SidebarBg = Color(0xFF080C14)
    val Surface = Color(0xFF0F1523)
    val SurfaceGlass = Color(0x940F172A)
    val SurfaceHover = Color(0xFF182033)
    val Border = Color(0x26FFFFFF)
    val BorderStrong = Color(0x40FFFFFF)
    val TextPrimary = Color(0xFFF8FAFC)
    val TextMuted = Color(0xFF94A3B8)
    val PrimaryBlue = Color(0xFF3B82F6)
    val DocBlue = Color(0xFF2563EB)
    val EclipseGreen = Color(0xFF10B981)
    val SlideOrange = Color(0xFFF97316)
    val DangerRed = Color(0xFFEF4444)
    val RadiusCard = 9.dp
    val RadiusModal = 14.dp
}

private val MoltenDarkScheme = darkColorScheme(
    primary = MoltenTokens.PrimaryBlue,
    onPrimary = Color.White,
    background = MoltenTokens.BgObsidian,
    onBackground = MoltenTokens.TextPrimary,
    surface = MoltenTokens.Surface,
    onSurface = MoltenTokens.TextPrimary,
    surfaceVariant = MoltenTokens.SurfaceHover,
    onSurfaceVariant = MoltenTokens.TextMuted,
    outline = MoltenTokens.Border,
    error = MoltenTokens.DangerRed
)

@Composable
fun OfficeBreakMoltenTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = MoltenDarkScheme,
        content = content
    )
}
