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
 * SuperDownloader warm editorial design tokens — matched 1:1 with desktop `src/index.css`.
 */
data class SdColors(
    val background: Color,
    val card: Color,
    val foreground: Color,
    val muted: Color,
    val mutedForeground: Color,
    val secondary: Color,
    val border: Color,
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
    background = Color(0xFFFAF9F5),
    card = Color(0xFFFFFFFF),
    foreground = Color(0xFF1F1D1A),
    muted = Color(0xFFF2EFE7),
    mutedForeground = Color(0xFF6B655D),
    secondary = Color(0xFFEFECE3),
    border = Color(0xFFE5E0D5),
    primary = Color(0xFFC45A36),
    primaryForeground = Color(0xFFFAF8F4),
    primarySoft = Color(0xFFFAECE7),
    success = Color(0xFF2F7A52),
    successSoft = Color(0xFFE9F5EE),
    destructive = Color(0xFFB83B2A),
    destructiveSoft = Color(0xFFFCECE9),
    warning = Color(0xFFB66B16),
    warningSoft = Color(0xFFFDF5E6),
)

val DarkSdColors = SdColors(
    background = Color(0xFF1C1A18),
    card = Color(0xFF25221F),
    foreground = Color(0xFFF2EFE9),
    muted = Color(0xFF2B2723),
    mutedForeground = Color(0xFFA69F95),
    secondary = Color(0xFF2F2B27),
    border = Color(0xFF3A3530),
    primary = Color(0xFFDF7D5B),
    primaryForeground = Color(0xFF1A1512),
    primarySoft = Color(0xFF3A251E),
    success = Color(0xFF52A878),
    successSoft = Color(0xFF1B3326),
    destructive = Color(0xFFD45847),
    destructiveSoft = Color(0xFF3B201D),
    warning = Color(0xFFE09B3E),
    warningSoft = Color(0xFF362814),
)

val LocalSdColors = staticCompositionLocalOf { LightSdColors }

object SdTheme {
    val colors: SdColors
        @Composable get() = LocalSdColors.current
}

private val SdTypography = Typography(
    headlineSmall = TextStyle(
        fontSize = 21.sp,
        lineHeight = 28.sp,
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
        lineHeight = 16.sp,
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
            background = palette.background,
            onBackground = palette.foreground,
            surface = palette.card,
            onSurface = palette.foreground,
            surfaceVariant = palette.muted,
            onSurfaceVariant = palette.mutedForeground,
            outline = palette.border,
            error = palette.destructive,
        )
    } else {
        lightColorScheme(
            primary = palette.primary,
            onPrimary = palette.primaryForeground,
            background = palette.background,
            onBackground = palette.foreground,
            surface = palette.card,
            onSurface = palette.foreground,
            surfaceVariant = palette.muted,
            onSurfaceVariant = palette.mutedForeground,
            outline = palette.border,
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
