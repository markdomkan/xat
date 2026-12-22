import SwiftUI

/// Fades the messages out under the toolbar, with no visible end.
///
/// It replaces the system effect, which ends in a separator line that no public API removes (macOS 27.3).
/// It has no blur, so it needs nothing special for Reduce Transparency.
struct ToolbarFade: View {
    /// How far the fade goes on below the toolbar.
    private let tail: CGFloat = 20

    var body: some View {
        GeometryReader { proxy in
            let toolbar = proxy.safeAreaInsets.top
            Rectangle()
                .fill(.background)
                .mask { LinearGradient(stops: Self.stops, startPoint: .top, endPoint: .bottom) }
                .frame(height: toolbar + tail)
                .offset(y: -toolbar)
        }
        .allowsHitTesting(false)
        .accessibilityHidden(true)
    }

    /// Solid at the top, then eased at both ends: a linear gradient shows where it stops.
    private static let stops: [Gradient.Stop] = (0...12).map { step in
        let x = Double(step) / 12
        return .init(color: .black.opacity(1 - x * x * (3 - 2 * x)), location: 0.3 + 0.7 * x)
    }
}
