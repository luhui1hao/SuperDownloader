import SwiftUI
import UIKit

/// SuperDownloader refined warm-paper editorial design tokens.
/// Single-elevation surfaces, warm ink typography, and restrained terracotta accent.
enum SdColors {
    static let background = dynamic(light: 0xFAF8F4, dark: 0x161412)
    static let card = dynamic(light: 0xFFFFFF, dark: 0x211E1B)
    static let foreground = dynamic(light: 0x1E1B18, dark: 0xF3EFE8)
    static let muted = dynamic(light: 0xF3F0E8, dark: 0x2B2723)
    static let mutedForeground = dynamic(light: 0x736C64, dark: 0x9E968C)
    static let secondary = dynamic(light: 0xECE8DE, dark: 0x312D28)
    static let border = dynamic(light: 0xE8E3D9, dark: 0x332F2A)
    static let hairline = dynamic(light: 0x1E1B18, lightAlpha: 0.07, dark: 0xFFFFFF, darkAlpha: 0.08)

    static let primary = dynamic(light: 0xC45A36, dark: 0xDF7D5B)
    static let primaryForeground = dynamic(light: 0xFAF8F4, dark: 0x1A1512)
    static let primarySoft = dynamic(light: 0xF8ECE7, dark: 0x35231C)

    static let success = dynamic(light: 0x2D7A50, dark: 0x52A878)
    static let successSoft = dynamic(light: 0xEBF5EF, dark: 0x1A3124)

    static let destructive = dynamic(light: 0xB83B2A, dark: 0xD96150)
    static let destructiveSoft = dynamic(light: 0xFBECE9, dark: 0x3A201D)

    static let warning = dynamic(light: 0xB56A14, dark: 0xE09B3E)
    static let warningSoft = dynamic(light: 0xFCF4E4, dark: 0x352714)

    static let uiBackground = dynamicUIColor(light: 0xFAF8F4, dark: 0x161412)
    static let uiCard = dynamicUIColor(light: 0xFFFFFF, dark: 0x211E1B)
    static let uiForeground = dynamicUIColor(light: 0x1E1B18, dark: 0xF3EFE8)
    static let uiMutedForeground = dynamicUIColor(light: 0x736C64, dark: 0x9E968C)
    static let uiPrimary = dynamicUIColor(light: 0xC45A36, dark: 0xDF7D5B)

    static func hex(_ value: UInt32, alpha: CGFloat = 1.0) -> Color {
        Color(uiColor: uiHex(value, alpha: alpha))
    }

    private static func dynamic(
        light: UInt32,
        lightAlpha: CGFloat = 1.0,
        dark: UInt32,
        darkAlpha: CGFloat = 1.0
    ) -> Color {
        Color(uiColor: dynamicUIColor(light: light, lightAlpha: lightAlpha, dark: dark, darkAlpha: darkAlpha))
    }

    private static func dynamicUIColor(
        light: UInt32,
        lightAlpha: CGFloat = 1.0,
        dark: UInt32,
        darkAlpha: CGFloat = 1.0
    ) -> UIColor {
        UIColor { traits in
            traits.userInterfaceStyle == .dark
                ? uiHex(dark, alpha: darkAlpha)
                : uiHex(light, alpha: lightAlpha)
        }
    }

    private static func uiHex(_ value: UInt32, alpha: CGFloat = 1.0) -> UIColor {
        let r = CGFloat((value >> 16) & 0xFF) / 255.0
        let g = CGFloat((value >> 8) & 0xFF) / 255.0
        let b = CGFloat(value & 0xFF) / 255.0
        return UIColor(red: r, green: g, blue: b, alpha: alpha)
    }
}

enum SdMetrics {
    static let cardRadius: CGFloat = 16
    static let heroCardRadius: CGFloat = 18
    static let taskCardRadius: CGFloat = 14
    static let controlRadius: CGFloat = 12
    static let insetRadius: CGFloat = 10
    static let screenPadding: CGFloat = 18
}

/// Applies clean single-elevation editorial card styling:
/// soft warm shadow in Light Mode, crisp whisper hairline in Dark Mode (never both heavy).
struct SdSurfaceModifier: ViewModifier {
    @Environment(\.colorScheme) private var colorScheme
    var radius: CGFloat = SdMetrics.cardRadius
    var elevated: Bool = true

    func body(content: Content) -> some View {
        content
            .background(
                SdColors.card,
                in: RoundedRectangle(cornerRadius: radius, style: .continuous)
            )
            .overlay {
                if colorScheme == .dark {
                    RoundedRectangle(cornerRadius: radius, style: .continuous)
                        .strokeBorder(SdColors.hairline, lineWidth: 0.6)
                } else if !elevated {
                    RoundedRectangle(cornerRadius: radius, style: .continuous)
                        .strokeBorder(SdColors.hairline, lineWidth: 0.5)
                }
            }
            .shadow(
                color: (colorScheme == .light && elevated)
                    ? Color(red: 0.12, green: 0.11, blue: 0.09).opacity(0.055)
                    : .clear,
                radius: 12,
                x: 0,
                y: 3
            )
    }
}

extension View {
    func sdSurface(radius: CGFloat = SdMetrics.cardRadius, elevated: Bool = true) -> some View {
        modifier(SdSurfaceModifier(radius: radius, elevated: elevated))
    }
}

enum SdKeyboard {
    static func dismiss() {
        #if os(iOS)
        UIApplication.shared.sendAction(
            #selector(UIResponder.resignFirstResponder),
            to: nil,
            from: nil,
            for: nil
        )
        #endif
    }
}

enum SdHaptics {
    static func light() {
        #if os(iOS)
        let generator = UIImpactFeedbackGenerator(style: .light)
        generator.impactOccurred()
        #endif
    }

    static func selection() {
        #if os(iOS)
        let generator = UISelectionFeedbackGenerator()
        generator.selectionChanged()
        #endif
    }
}
