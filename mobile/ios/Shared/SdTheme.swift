import SwiftUI
import UIKit

/// SuperDownloader warm editorial design tokens — matched 1:1 with desktop `src/index.css`
/// and Android `ui/Theme.kt`, dynamically adapting between Light and Dark appearances.
enum SdColors {
    static let background = dynamic(light: 0xFAF9F5, dark: 0x1C1A18)
    static let card = dynamic(light: 0xFFFFFF, dark: 0x25221F)
    static let foreground = dynamic(light: 0x1F1D1A, dark: 0xF2EFE9)
    static let muted = dynamic(light: 0xF2EFE7, dark: 0x2B2723)
    static let mutedForeground = dynamic(light: 0x6B655D, dark: 0xA69F95)
    static let secondary = dynamic(light: 0xEFECE3, dark: 0x2F2B27)
    static let border = dynamic(light: 0xE5E0D5, dark: 0x3A3530)

    static let primary = dynamic(light: 0xC45A36, dark: 0xDF7D5B)
    static let primaryForeground = dynamic(light: 0xFAF8F4, dark: 0x1A1512)
    static let primarySoft = dynamic(light: 0xFAECE7, dark: 0x3A251E)

    static let success = dynamic(light: 0x2F7A52, dark: 0x52A878)
    static let successSoft = dynamic(light: 0xE9F5EE, dark: 0x1B3326)

    static let destructive = dynamic(light: 0xB83B2A, dark: 0xD45847)
    static let destructiveSoft = dynamic(light: 0xFCECE9, dark: 0x3B201D)

    static let warning = dynamic(light: 0xB66B16, dark: 0xE09B3E)
    static let warningSoft = dynamic(light: 0xFDF5E6, dark: 0x362814)

    static let uiBackground = dynamicUIColor(light: 0xFAF9F5, dark: 0x1C1A18)

    static func hex(_ value: UInt32, alpha: CGFloat = 1.0) -> Color {
        Color(uiColor: uiHex(value, alpha: alpha))
    }

    private static func dynamic(light: UInt32, dark: UInt32) -> Color {
        Color(uiColor: dynamicUIColor(light: light, dark: dark))
    }

    private static func dynamicUIColor(light: UInt32, dark: UInt32) -> UIColor {
        UIColor { traits in
            traits.userInterfaceStyle == .dark ? uiHex(dark) : uiHex(light)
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
    static let cardRadius: CGFloat = 20
    static let heroCardRadius: CGFloat = 22
    static let taskCardRadius: CGFloat = 18
    static let controlRadius: CGFloat = 14
    static let insetRadius: CGFloat = 12
    static let screenPadding: CGFloat = 16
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
