import SwiftUI
import XatCore

/// The initial of a channel on its colour.
struct ChannelIcon: View {
    let account: AccountItem
    let size: CGFloat

    var body: some View {
        Text(account.name.prefix(1))
            .font(.system(size: size * 0.5, weight: .bold, design: .rounded))
            .foregroundStyle(.white)
            .frame(width: size, height: size)
            .background(Color(rgb: account.color), in: .rect(cornerRadius: size * 0.28))
            .accessibilityHidden(true)
    }
}
