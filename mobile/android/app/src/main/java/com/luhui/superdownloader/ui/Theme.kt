package com.luhui.superdownloader.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

/**
 * SuperDownloader refined warm-paper editorial design tokens — matched 1:1 with iOS `SdTheme.swift`.
 */
data class SdColors(
    val background: Color,
    val card: Color,
    val foreground: Color,
    val muted: Color,
    val mutedForeground: Color,
    val secondary: Color,
    val border: Color,
    val hairline: Color,
    val primary: Color,
    val primaryForeground: Color,
    val primarySoft: Color,
    val success: Color,
    val successSoft: Color,
    val destructive: Color,
    val destructiveSoft: Color,
    val warning: Color,
    val warningSoft: Color,
)

val LightSdColors = SdColors(
    background = Color(0xFFFAF8F4),
    card = Color(0xFFFFFFFF),
    foreground = Color(0xFF1E1B18),
    muted = Color(0xFFF3F0E8),
    mutedForeground = Color(0xFF736C64),
    secondary = Color(0xFFECE8DE),
    border = Color(0xFFE8E3D9),
    hairline = Color(0x121E1B18),
    primary = Color(0xFFC45A36),
    primaryForeground = Color(0xFFFAF8F4),
    primarySoft = Color(0xFFF8ECE7),
    success = Color(0xFF2D7A50),
    successSoft = Color(0xFFEBF5EF),
    destructive = Color(0xFFB83B2A),
    destructiveSoft = Color(0xFFFBECE9),
    warning = Color(0xFFB56A14),
    warningSoft = Color(0xFFFCF4E4),
)

val DarkSdColors = SdColors(
    background = Color(0xFF161412),
    card = Color(0xFF211E1B),
    foreground = Color(0xFFF3EFE8),
    muted = Color(0xFF2B2723),
    mutedForeground = Color(0xFF9E968C),
    secondary = Color(0xFF312D28),
    border = Color(0xFF332F2A),
    hairline = Color(0x14FFFFFF),
    primary = Color(0xFFDF7D5B),
    primaryForeground = Color(0xFF1A1512),
    primarySoft = Color(0xFF35231C),
    success = Color(0xFF52A878),
    successSoft = Color(0xFF1A3124),
    destructive = Color(0xFFD96150),
    destructiveSoft = Color(0xFF3A201D),
    warning = Color(0xFFE09B3E),
    warningSoft = Color(0xFF352714),
)

val LocalSdColors = staticCompositionLocalOf { LightSdColors }

object SdTheme {
    val colors: SdColors
        @Composable get() = LocalSdColors.current
}

private val SdTypography = Typography(
    headlineMedium = TextStyle(
        fontSize = 26.sp,
        lineHeight = 32.sp,
        fontWeight = FontWeight.Bold,
        letterSpacing = (-0.5).sp,
    ),
    headlineSmall = TextStyle(
        fontSize = 20.sp,
        lineHeight = 26.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.3).sp,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = (-0.15).sp,
    ),
    titleSmall = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Normal,
    ),
    bodySmall = TextStyle(
        fontSize = 12.sp,
        lineHeight = 17.sp,
        fontWeight = FontWeight.Normal,
    ),
    labelMedium = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
    ),
    labelSmall = TextStyle(
        fontSize = 11.sp,
        lineHeight = 14.sp,
        fontWeight = FontWeight.Medium,
    ),
)

@Composable
fun SuperDownloaderTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit,
) {
    val palette = if (darkTheme) DarkSdColors else LightSdColors
    val m3Scheme = if (darkTheme) {
        darkColorScheme(
            primary = palette.primary,
            onPrimary = palette.primaryForeground,
            secondaryContainer = palette.primarySoft,
            onSecondaryContainer = palette.primary,
            background = palette.background,
            onBackground = palette.foreground,
            surface = palette.card,
            onSurface = palette.foreground,
            surfaceVariant = palette.muted,
            onSurfaceVariant = palette.mutedForeground,
            outline = palette.border,
            outlineVariant = palette.hairline,
            error = palette.destructive,
        )
    } else {
        lightColorScheme(
            primary = palette.primary,
            onPrimary = palette.primaryForeground,
            secondaryContainer = palette.primarySoft,
            onSecondaryContainer = palette.primary,
            background = palette.background,
            onBackground = palette.foreground,
            surface = palette.card,
            onSurface = palette.foreground,
            surfaceVariant = palette.muted,
            onSurfaceVariant = palette.mutedForeground,
            outline = palette.border,
            outlineVariant = palette.hairline,
            error = palette.destructive,
        )
    }

    CompositionLocalProvider(LocalSdColors provides palette) {
        MaterialTheme(
            colorScheme = m3Scheme,
            typography = SdTypography,
            content = content,
        )
    }
}
