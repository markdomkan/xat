import SwiftUI

/// ✕: closes or removes what it is on.
struct DismissButton: View {
    let title: String
    let action: () -> Void

    var body: some View {
        Button(title, systemImage: "xmark.circle.fill", action: action)
            .labelStyle(.iconOnly)
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
    }
}

/// An icon on a round piece of glass.
struct GlassCircleButton: View {
    let systemImage: String
    let help: String
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: systemImage).frame(width: 34, height: 34)
        }
        .buttonStyle(.plain)
        .glassEffect(.regular.interactive(), in: .circle)
        .help(help)
    }
}
