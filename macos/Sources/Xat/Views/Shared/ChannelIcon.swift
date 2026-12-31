import SwiftUI

/// The initial of a channel on its colour.
struct ChannelIcon: View {
    let name: String
    /// 0xRRGGBB.
    let color: UInt32
    let size: CGFloat

    var body: some View {
        Text(name.prefix(1))
            .font(.system(size: size * 0.5, weight: .bold, design: .rounded))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Color(rgb: color), in: .rect(cornerRadius: size * 0.28))
            .accessibilityHidden(true)
    }
}
